//! A small stand-in for WingPad.

use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    time::Duration,
};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use wingview::tablet::Tablet;

const OURS: &str = "f0e0d0c0b0a090807060504030201000";
pub const PASSPHRASE: &str = "words";

pub struct WingPad {
    stream: BufReader<TcpStream>,
    theirs: String,
    answers: u32,
}

impl WingPad {
    pub fn new(tablet: &Tablet) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", tablet.port())).expect("an open port");
        stream.set_read_timeout(Some(Duration::from_secs(8))).expect("a timeout");
        Self { stream: BufReader::new(stream), theirs: String::new(), answers: 0 }
    }

    /// The next line, or an empty text when WingView has closed the connection.
    pub fn receive(&mut self) -> String {
        let mut line = String::new();
        match self.stream.read_line(&mut line) {
            Ok(_) => line.trim_end().to_owned(),
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => String::new(),
            Err(error) => panic!("no line: {error}"),
        }
    }

    pub fn send(&mut self, line: &str) {
        self.stream.get_mut().write_all(format!("{line}\n").as_bytes()).expect("an open connection");
    }

    /// Introduces itself and returns the answer together with the one that proves WingView.
    pub fn introduce(&mut self, passphrase: &str) -> (String, String) {
        let hello = self.receive();
        let theirs = hello.strip_prefix("WINGVIEW 1 ").expect("the greeting").to_owned();
        assert_eq!(theirs.len(), 32);
        self.send(&format!("WINGPAD 1 {OURS} {}", prove(passphrase, "tablet", &theirs)));
        let expected = format!("WELCOME {}", prove(passphrase, "pc", &theirs));
        self.theirs = theirs;
        (self.receive(), expected)
    }

    /// The next signed line, without its signature. Agrees to every list of panels before it.
    pub fn order(&mut self) -> String {
        self.next_order().expect("an open connection")
    }

    /// The same, or nothing when WingView has closed the connection.
    pub fn next_order(&mut self) -> Option<String> {
        loop {
            let line = self.receive();
            if line.is_empty() {
                return None;
            }
            if line.starts_with("PANELS ") {
                self.send("OK PAGES");
                continue;
            }
            let (order, mac) = line.rsplit_once(' ').expect("a signed line");
            self.answers += 1;
            assert_eq!(mac, self.sign("pc", order));
            return Some(order.to_owned());
        }
    }

    pub fn answer(&mut self, state: &str, pages: &str) {
        let line = format!("PAGES {state} {pages}");
        self.send(&format!("{line} {}", self.sign("tablet", &line)));
    }

    pub fn sign(&self, side: &str, line: &str) -> String {
        hmac(PASSPHRASE, &format!("WingView/1 pages {side} {} {OURS} {} {line}", self.theirs, self.answers))
    }
}

fn prove(passphrase: &str, side: &str, theirs: &str) -> String {
    hmac(passphrase, &format!("WingView/1 {side} {theirs} {OURS}"))
}

fn hmac(passphrase: &str, text: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(passphrase.as_bytes()).expect("a key of any length");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}
