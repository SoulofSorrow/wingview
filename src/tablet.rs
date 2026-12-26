//! Tells WingPad on the tablet which panels the PC shows, so that it can leave them out, and edits
//! the own deck pages of the tablet.
//!
//! Only names of panels and the contents of pages are sent: no telemetry, no presses, and never the
//! passphrase. Both sides prove that they know it, and sign everything about pages. The lines are described in `docs/shared-layout.md`.

use std::{
    io::{Error, ErrorKind, Result},
    net::Ipv4Addr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    runtime::Runtime,
    sync::{Semaphore, watch},
    time::{sleep, timeout},
};

use crate::{
    pages::{self, Page},
    settings::{from_hex, is_local, to_hex},
};

/// Where WingPad looks for this program.
pub const PORT: u16 = 2943;

/// The list is repeated this often, so that both sides notice a broken connection.
const REPEAT: Duration = Duration::from_secs(5);
/// Longest wait for a line.
const SILENCE: Duration = Duration::from_secs(12);
/// A tablet that comes back within this time was never away.
const GRACE: Duration = Duration::from_secs(10);
/// Slows down guessing.
const PENALTY: Duration = Duration::from_secs(1);
const LONGEST_LINE: u64 = 512;
/// Longest line about pages.
const LONGEST_PAGES: u64 = 1 << 20;
/// How often the pages are read while the player edits them.
const GLANCE: Duration = Duration::from_secs(1);
const MOST_CONNECTIONS: usize = 4;

/// The open door for the tablet. Dropping it closes the door and all connections.
pub struct Tablet {
    door: Arc<Door>,
    port: u16,
    _runtime: Runtime,
}

/// The own pages of the tablet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    /// The pages, with the changes that are still on their way.
    pub pages: Vec<Page>,
    /// Whether the player is editing on the tablet, which then takes no changes from here.
    pub busy: bool,
    /// Whether the tablet has refused the last change, because its pages were different by then.
    pub refused: bool,
}

/// What the window asks of the connections.
#[derive(Default)]
struct Wish {
    names: String,
    /// Whether the player is editing pages.
    editing: bool,
    /// Pages before and after a change that the tablet has not confirmed yet.
    change: Option<(Vec<Page>, Vec<Page>)>,
}

/// What the connections found out.
#[derive(Default)]
struct Found {
    seen: Option<Instant>,
    /// When a tablet was here that cannot share its pages.
    outdated: Option<Instant>,
    /// Whether a connection edits pages. Only one may: each tablet has its own.
    taken: bool,
    shelf: Option<Shelf>,
}

/// Shared by the window and the connections.
struct Door {
    key: Vec<u8>,
    wish: watch::Sender<Wish>,
    found: Mutex<Found>,
}

impl Door {
    fn found(&self) -> MutexGuard<'_, Found> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Tablet {
    /// Listens on `port`; 0 picks a free one. Fails if another program uses the port.
    pub fn open(port: u16, passphrase: &str) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
        let listener = runtime.block_on(TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)))?;
        let port = listener.local_addr()?.port();
        let key = passphrase.trim().as_bytes().to_vec();
        let door = Arc::new(Door { key, wish: watch::Sender::default(), found: Mutex::default() });
        runtime.spawn(serve(listener, Arc::clone(&door)));
        Ok(Self { door, port, _runtime: runtime })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Sets the names of the panels that the PC shows, separated by commas.
    pub fn show(&self, names: String) {
        self.door.wish.send_if_modified(|wish| {
            let changed = wish.names != names;
            wish.names = names;
            changed
        });
    }

    /// Reads the pages of the tablet again and again while `on`.
    pub fn edit_pages(&self, on: bool) {
        self.door.wish.send_if_modified(|wish| std::mem::replace(&mut wish.editing, on) != on);
    }

    /// The own pages of the tablet, while it is connected and [`Tablet::edit_pages`] is on.
    pub fn pages(&self) -> Option<Shelf> {
        let mut shelf = self.door.found().shelf.clone()?;
        if let Some((_, after)) = &self.door.wish.borrow().change {
            shelf.pages.clone_from(after);
        }
        Some(shelf)
    }

    /// Changes the pages from `before`, as last returned by [`Tablet::pages`], to `after`.
    pub fn change_pages(&self, before: Vec<Page>, after: Vec<Page>) {
        if before == after {
            return;
        }
        if let Some(shelf) = &mut self.door.found().shelf {
            shelf.refused = false;
        }
        self.door.wish.send_modify(|wish| {
            // Goes together with a change that is still waiting.
            let first = wish.change.take().filter(|(_, waiting)| *waiting == before).map_or(before, |(first, _)| first);
            wish.change = Some((first, after));
        });
    }

    /// Whether a tablet is connected whose WingPad cannot share its pages.
    pub fn is_outdated(&self) -> bool {
        is_recent(self.door.found().outdated)
    }

    /// Whether a tablet is connected, or was a moment ago.
    pub fn is_there(&self) -> bool {
        is_recent(self.door.found().seen)
    }
}

fn is_recent(seen: Option<Instant>) -> bool {
    seen.is_some_and(|seen| seen.elapsed() < REPEAT + GRACE)
}

async fn serve(listener: TcpListener, door: Arc<Door>) {
    let places = Arc::new(Semaphore::new(MOST_CONNECTIONS));
    loop {
        let Ok((stream, peer)) = listener.accept().await else {
            // Out of resources for the moment; without a pause this would spin.
            sleep(PENALTY).await;
            continue;
        };
        let Ok(place) = Arc::clone(&places).try_acquire_owned() else { continue };
        if !is_local(peer.ip()) {
            continue;
        }
        let door = Arc::clone(&door);
        tokio::spawn(async move {
            // Every error ends the connection, and the tablet tries again by itself.
            let _ = talk(stream, &door).await;
            drop(place);
        });
    }
}

async fn talk(stream: TcpStream, door: &Door) -> Result<()> {
    let key = door.key.as_slice();
    let mut stream = BufReader::new(stream);
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(Error::other)?;
    let ours = to_hex(&random);
    send(&mut stream, &format!("WINGVIEW 1 {ours}")).await?;

    let line = receive(&mut stream, LONGEST_LINE).await?;
    let mut parts = line.split(' ');
    let (Some("WINGPAD"), Some("1"), Some(theirs), Some(proof), None) =
        (parts.next(), parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ErrorKind::InvalidData.into());
    };
    let proof = from_hex(proof).unwrap_or_default();
    if theirs.len() != 32 || from_hex(theirs).is_none() {
        return Err(ErrorKind::InvalidData.into());
    }
    if prove(key, "tablet", &ours, theirs)?.verify_slice(&proof).is_err() {
        sleep(PENALTY).await;
        return send(&mut stream, "DENIED").await;
    }
    let proof = to_hex(&prove(key, "pc", &ours, theirs)?.finalize().into_bytes());
    send(&mut stream, &format!("WELCOME {proof}")).await?;

    let mut signer = Signer { key, ours: &ours, theirs, count: 0 };
    let mut desk = None;
    let mut wish = door.wish.subscribe();
    loop {
        // "PAGES" is no panel. It offers to edit pages, and older versions of WingPad ignore it.
        let (panels, editing) = {
            let wish = wish.borrow_and_update();
            (format!("PANELS {}{}PAGES", wish.names, if wish.names.is_empty() { "" } else { "," }), wish.editing)
        };
        send(&mut stream, &panels).await?;
        let able = match receive(&mut stream, LONGEST_LINE).await?.as_str() {
            "OK PAGES" => true,
            "OK" => false,
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        {
            let mut found = door.found();
            found.seen = Some(Instant::now());
            if !able {
                found.outdated = found.seen;
            }
        }
        if !editing {
            desk = None;
        } else if able && desk.is_none() {
            desk = Desk::take(door);
        }
        if desk.is_some() {
            exchange(&mut stream, &mut signer, door).await?;
        }
        if let Ok(Err(closed)) = timeout(if editing { GLANCE } else { REPEAT }, wish.changed()).await {
            return Err(Error::other(closed));
        }
    }
}

/// The right to edit pages, held by one connection at a time.
struct Desk<'a>(&'a Door);

impl<'a> Desk<'a> {
    fn take(door: &'a Door) -> Option<Self> {
        let taken = std::mem::replace(&mut door.found().taken, true);
        (!taken).then(|| Self(door))
    }
}

impl Drop for Desk<'_> {
    fn drop(&mut self) {
        // Another tablet must not get a change that was meant for this one.
        self.0.wish.send_if_modified(|wish| {
            wish.change = None;
            false
        });
        let mut found = self.0.found();
        found.taken = false;
        found.shelf = None;
    }
}

/// Sends the waiting change, if any, and reads the pages.
async fn exchange(stream: &mut BufReader<TcpStream>, signer: &mut Signer<'_>, door: &Door) -> Result<()> {
    let change = door.wish.borrow().change.clone();
    let order = match &change {
        Some((before, after)) => format!("WRITE {} {}", pages::encode(before), pages::encode(after)),
        None => "READ".to_owned(),
    };
    send(stream, &signer.sign(&order)?).await?;
    let answer = receive(stream, LONGEST_PAGES).await?;
    let mut parts = signer.open(&answer)?.split(' ');
    let (Some("PAGES"), Some(state @ ("free" | "busy")), Some(list), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(ErrorKind::InvalidData.into());
    };
    let pages = pages::decode(list).ok_or(ErrorKind::InvalidData)?;

    let refused = change.as_ref().is_some_and(|(_, after)| *after != pages);
    {
        let mut found = door.found();
        let before = found.shelf.take().is_some_and(|shelf| shelf.refused);
        found.shelf = Some(Shelf { pages, busy: state == "busy", refused: refused || before });
    }
    if let Some((_, done)) = change {
        door.wish.send_if_modified(|wish| {
            // What the player has changed since then builds on what the tablet has now.
            let newest = wish.change.take().map(|(_, newest)| newest);
            wish.change = newest.filter(|newest| !refused && *newest != done).map(|newest| (done, newest));
            wish.change.is_some()
        });
    }
    Ok(())
}

/// Signs the lines about pages, so that nobody in the network can change or repeat them.
struct Signer<'a> {
    key: &'a [u8],
    ours: &'a str,
    theirs: &'a str,
    /// Orders so far. Each has one answer, which gets the same number.
    count: u64,
}

impl Signer<'_> {
    fn mac(&self, side: &str, line: &str) -> Result<Hmac<Sha256>> {
        authenticate(self.key, &format!("pages {side} {} {} {} {line}", self.ours, self.theirs, self.count))
    }

    fn sign(&mut self, order: &str) -> Result<String> {
        self.count += 1;
        Ok(format!("{order} {}", to_hex(&self.mac("pc", order)?.finalize().into_bytes())))
    }

    /// The answer to the last order without its signature.
    fn open<'l>(&self, signed: &'l str) -> Result<&'l str> {
        let (line, mac) = signed.rsplit_once(' ').ok_or(ErrorKind::InvalidData)?;
        let mac = from_hex(mac).unwrap_or_default();
        self.mac("tablet", line)?.verify_slice(&mac).map_err(Error::other)?;
        Ok(line)
    }
}

fn prove(key: &[u8], side: &str, ours: &str, theirs: &str) -> Result<Hmac<Sha256>> {
    authenticate(key, &format!("{side} {ours} {theirs}"))
}

fn authenticate(key: &[u8], text: &str) -> Result<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(Error::other)?;
    mac.update(b"WingView/1 ");
    mac.update(text.as_bytes());
    Ok(mac)
}

async fn send(stream: &mut BufReader<TcpStream>, line: &str) -> Result<()> {
    timeout(SILENCE, stream.write_all(format!("{line}\n").as_bytes())).await?
}

async fn receive(stream: &mut BufReader<TcpStream>, most: u64) -> Result<String> {
    let mut line = String::new();
    timeout(SILENCE, stream.take(most).read_line(&mut line)).await??;
    // Without an end the line is too long or the other side has gone.
    line.strip_suffix('\n').map(str::to_owned).ok_or_else(|| ErrorKind::UnexpectedEof.into())
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::*;

    #[test]
    fn the_proofs_match_the_description() {
        let (ours, theirs) = ("000102030405060708090a0b0c0d0e0f", "f0e0d0c0b0a090807060504030201000");
        let proof = |side| {
            let mac = prove(b"correct horse", side, ours, theirs).expect("a key of any length");
            to_hex(&mac.finalize().into_bytes())
        };
        let text = include_str!("../docs/shared-layout.md");
        assert!(text.contains(&format!("tablet proof `{}`", proof("tablet"))));
        assert!(text.contains(&format!("pc proof `{}`", proof("pc"))));

        let mut signer = Signer { key: b"correct horse", ours, theirs, count: 0 };
        assert!(text.contains(&format!("- `{}`", signer.sign("READ").expect("a signature"))));
        let answer = text.lines().find_map(|line| line.strip_prefix("- `PAGES free ")).expect("an answer");
        let answer = format!("PAGES free {}", answer.trim_end_matches('`'));
        assert_eq!(signer.open(&answer).expect("a valid signature"), "PAGES free own::v_lights,v_eject;a1:4dc3bc6c6c:");
        signer.count += 1;
        assert!(signer.open(&answer).is_err(), "repeated");
    }

    #[test]
    fn only_the_own_network_is_local() {
        let local = |text: &str| is_local(text.parse::<IpAddr>().expect("an address"));
        assert!(local("192.168.1.5") && local("127.0.0.1"));
        assert!(!local("8.8.8.8"));
    }
}
