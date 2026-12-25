//! The connection to the tablet, with a small stand-in for WingPad.

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    time::{Duration, Instant},
};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use wingview::tablet::Tablet;

const OURS: &str = "f0e0d0c0b0a090807060504030201000";

struct WingPad(BufReader<TcpStream>);

impl WingPad {
    fn new(tablet: &Tablet) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", tablet.port())).expect("an open port");
        stream.set_read_timeout(Some(Duration::from_secs(8))).expect("a timeout");
        Self(BufReader::new(stream))
    }

    /// The next line, or an empty text when WingView has closed the connection.
    fn receive(&mut self) -> String {
        let mut line = String::new();
        match self.0.read_line(&mut line) {
            Ok(_) => line.trim_end().to_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => String::new(),
            Err(error) => panic!("no line: {error}"),
        }
    }

    fn send(&mut self, line: &str) {
        self.0.get_mut().write_all(format!("{line}\n").as_bytes()).expect("an open connection");
    }

    /// Introduces itself and returns the answer together with the one that proves WingView.
    fn introduce(&mut self, passphrase: &str) -> (String, String) {
        let hello = self.receive();
        let theirs = hello.strip_prefix("WINGVIEW 1 ").expect("the greeting").to_owned();
        assert_eq!(theirs.len(), 32);
        self.send(&format!("WINGPAD 1 {OURS} {}", prove(passphrase, "tablet", &theirs)));
        (self.receive(), format!("WELCOME {}", prove(passphrase, "pc", &theirs)))
    }
}

fn prove(passphrase: &str, side: &str, theirs: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(passphrase.as_bytes()).expect("a key of any length");
    mac.update(format!("WingView/1 {side} {theirs} {OURS}").as_bytes());
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

fn wait(done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(3);
    while !done() {
        assert!(Instant::now() < end, "waited in vain");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_tablet_gets_the_panels_and_every_change() {
    let tablet = Tablet::open(0, " words ").expect("a free port");
    tablet.show("FLIGHT,SHIP".to_owned());
    let mut pad = WingPad::new(&tablet);
    let (answer, expected) = pad.introduce("words");
    assert_eq!(answer, expected);
    assert_eq!(pad.receive(), "PANELS FLIGHT,SHIP");
    assert!(!tablet.is_there());
    pad.send("OK");
    wait(|| tablet.is_there());
    tablet.show(String::new());
    assert_eq!(pad.receive(), "PANELS -");
}

#[test]
fn the_list_is_repeated_without_a_change() {
    let tablet = Tablet::open(0, "words").expect("a free port");
    tablet.show("SHIP".to_owned());
    let mut pad = WingPad::new(&tablet);
    pad.introduce("words");
    for _ in 0..2 {
        assert_eq!(pad.receive(), "PANELS SHIP");
        pad.send("OK");
    }
}

#[test]
fn a_wrong_passphrase_is_denied() {
    let tablet = Tablet::open(0, "words").expect("a free port");
    let mut pad = WingPad::new(&tablet);
    assert_eq!(pad.introduce("other").0, "DENIED");
    assert_eq!(pad.receive(), "");
    assert!(!tablet.is_there());
}

#[test]
fn anything_unexpected_ends_the_connection() {
    let tablet = Tablet::open(0, "words").expect("a free port");
    let long = "X".repeat(600);
    for line in ["", "GET / HTTP/1.1", "WINGPAD 2 a b", "WINGPAD 1 short 00", &long] {
        let mut pad = WingPad::new(&tablet);
        pad.receive();
        pad.send(line);
        assert_eq!(pad.receive(), "", "{line}");
    }
    // The door is still open for the real one.
    let (answer, expected) = WingPad::new(&tablet).introduce("words");
    assert_eq!(answer, expected);
}

#[test]
fn closing_frees_the_port() {
    let tablet = Tablet::open(0, "words").expect("a free port");
    let port = tablet.port();
    assert!(Tablet::open(port, "words").is_err());
    drop(tablet);
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
    assert!(Tablet::open(port, "words").is_ok());
}
