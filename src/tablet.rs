//! Tells WingPad on the tablet which panels the PC shows, so that it can leave them out.
//!
//! Only the names of panels are sent: no telemetry, no actions, and never the passphrase. Both
//! sides prove that they know it. The lines are described in `docs/shared-layout.md`.

use std::{
    io::{Error, ErrorKind, Result},
    net::Ipv4Addr,
    sync::{Arc, Mutex, PoisonError},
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

use crate::settings::{from_hex, is_local, to_hex};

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
const MOST_CONNECTIONS: usize = 4;

/// The open door for the tablet. Dropping it closes the door and all connections.
pub struct Tablet {
    names: watch::Sender<String>,
    seen: Arc<Mutex<Option<Instant>>>,
    port: u16,
    _runtime: Runtime,
}

impl Tablet {
    /// Listens on `port`; 0 picks a free one. Fails if another program uses the port.
    pub fn open(port: u16, passphrase: &str) -> Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
        let listener = runtime.block_on(TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)))?;
        let port = listener.local_addr()?.port();
        let names = watch::Sender::new(String::new());
        let seen = Arc::new(Mutex::new(None));
        let key = passphrase.trim().as_bytes().into();
        runtime.spawn(serve(listener, key, names.subscribe(), Arc::clone(&seen)));
        Ok(Self { names, seen, port, _runtime: runtime })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Sets the names of the panels that the PC shows, separated by commas.
    pub fn show(&self, names: String) {
        self.names.send_if_modified(|current| {
            let changed = *current != names;
            *current = names;
            changed
        });
    }

    /// Whether a tablet is connected, or was a moment ago.
    pub fn is_there(&self) -> bool {
        let seen = *self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.is_some_and(|seen| seen.elapsed() < REPEAT + GRACE)
    }
}

async fn serve(
    listener: TcpListener,
    key: Arc<[u8]>,
    names: watch::Receiver<String>,
    seen: Arc<Mutex<Option<Instant>>>,
) {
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
        let (key, names, seen) = (Arc::clone(&key), names.clone(), Arc::clone(&seen));
        tokio::spawn(async move {
            // Every error ends the connection, and the tablet tries again by itself.
            let _ = talk(stream, &key, names, &seen).await;
            drop(place);
        });
    }
}

async fn talk(
    stream: TcpStream,
    key: &[u8],
    mut names: watch::Receiver<String>,
    seen: &Mutex<Option<Instant>>,
) -> Result<()> {
    let mut stream = BufReader::new(stream);
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(Error::other)?;
    let ours = to_hex(&random);
    send(&mut stream, &format!("WINGVIEW 1 {ours}")).await?;

    let line = receive(&mut stream).await?;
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

    loop {
        let now = names.borrow_and_update().clone();
        send(&mut stream, &format!("PANELS {}", if now.is_empty() { "-" } else { &now })).await?;
        if receive(&mut stream).await? != "OK" {
            return Err(ErrorKind::InvalidData.into());
        }
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        if let Ok(Err(closed)) = timeout(REPEAT, names.changed()).await {
            return Err(Error::other(closed));
        }
    }
}

fn prove(key: &[u8], side: &str, ours: &str, theirs: &str) -> Result<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(Error::other)?;
    mac.update(format!("WingView/1 {side} {ours} {theirs}").as_bytes());
    Ok(mac)
}

async fn send(stream: &mut BufReader<TcpStream>, line: &str) -> Result<()> {
    timeout(SILENCE, stream.write_all(format!("{line}\n").as_bytes())).await?
}

async fn receive(stream: &mut BufReader<TcpStream>) -> Result<String> {
    let mut line = String::new();
    timeout(SILENCE, stream.take(LONGEST_LINE).read_line(&mut line)).await??;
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
    }

    #[test]
    fn only_the_own_network_is_local() {
        let local = |text: &str| is_local(text.parse::<IpAddr>().expect("an address"));
        assert!(local("192.168.1.5") && local("127.0.0.1"));
        assert!(!local("8.8.8.8"));
    }
}
