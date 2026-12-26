//! The connection to the tablet, with a small stand-in for WingPad.

mod common;

use std::{
    net::TcpStream,
    time::{Duration, Instant},
};

use common::pad::{PASSPHRASE, WingPad};
use wingview::{
    pages::{Page, decode, encode},
    tablet::Tablet,
};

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
    assert_eq!(pad.receive(), "PANELS FLIGHT,SHIP,PAGES");
    assert!(!tablet.is_there());
    pad.send("OK");
    wait(|| tablet.is_there());
    tablet.show(String::new());
    assert_eq!(pad.receive(), "PANELS PAGES");
}

#[test]
fn the_list_is_repeated_without_a_change() {
    let tablet = Tablet::open(0, "words").expect("a free port");
    tablet.show("SHIP".to_owned());
    let mut pad = WingPad::new(&tablet);
    pad.introduce("words");
    for _ in 0..2 {
        assert_eq!(pad.receive(), "PANELS SHIP,PAGES");
        pad.send("OK");
    }
}

fn pages(text: &str) -> Vec<Page> {
    decode(text).expect("valid pages")
}

/// A tablet whose pages are being edited, and what it has just been asked.
fn editing(tablet: &Tablet) -> WingPad {
    tablet.edit_pages(true);
    let mut pad = WingPad::new(tablet);
    pad.introduce(PASSPHRASE);
    assert_eq!(pad.order(), "READ");
    pad
}

#[test]
fn pages_are_read_and_changed() {
    let tablet = Tablet::open(0, PASSPHRASE).expect("a free port");
    assert_eq!(tablet.pages(), None);
    let mut pad = editing(&tablet);
    pad.answer("free", "own::v_lights");
    wait(|| tablet.pages().is_some());
    assert_eq!(tablet.pages().expect("pages").pages, pages("own::v_lights"));

    // Two quick changes: the second one builds on the first.
    tablet.change_pages(pages("own::v_lights"), pages("own::"));
    assert_eq!(tablet.pages().expect("pages").pages, pages("own::"), "shown at once");
    assert_eq!(pad.order(), "WRITE own::v_lights own::");
    tablet.change_pages(pages("own::"), pages("own::v_eject"));
    pad.answer("free", "own::");
    assert_eq!(pad.order(), "WRITE own:: own::v_eject");
    pad.answer("free", "own::v_eject");
    assert_eq!(pad.order(), "READ");
    pad.answer("busy", "own::v_eject");
    wait(|| tablet.pages().is_some_and(|shelf| shelf.busy && !shelf.refused));

    // The tablet has changed in the meantime.
    tablet.change_pages(pages("own::v_eject"), pages("-"));
    assert_eq!(pad.order(), "WRITE own::v_eject -");
    pad.answer("free", "own::mobiglas");
    wait(|| tablet.pages().is_some_and(|shelf| shelf.refused));
    assert_eq!(tablet.pages().expect("pages").pages, pages("own::mobiglas"));
    assert_eq!(pad.order(), "READ");
    pad.answer("free", "own::mobiglas");

    drop(pad);
    wait(|| tablet.pages().is_none());
}

#[test]
fn pages_without_a_valid_signature_are_not_believed() {
    let tablet = Tablet::open(0, PASSPHRASE).expect("a free port");
    for line in ["PAGES free own::", &format!("PAGES free own:: {}", "0".repeat(64)), "PANELS -", "OK"] {
        let mut pad = editing(&tablet);
        pad.send(line);
        assert_eq!(pad.receive(), "", "{line}");
        assert_eq!(tablet.pages(), None);
    }
    let mut pad = editing(&tablet);
    pad.answer("free", "own::x,x");
    assert_eq!(pad.receive(), "", "invalid pages");
}

#[test]
fn many_pages_fit_into_one_line() {
    let tablet = Tablet::open(0, PASSPHRASE).expect("a free port");
    let actions: Vec<String> = (0..60).map(|number| format!("v_action_{number}")).collect();
    let page = |number| Page { id: format!("p{number}"), name: "Seite".to_owned(), actions: actions.clone() };
    let many: Vec<Page> = (0..100).map(page).collect();
    editing(&tablet).answer("free", &encode(&many));
    wait(|| tablet.pages().is_some_and(|shelf| shelf.pages == many));
}

#[test]
fn an_older_wingpad_shares_the_panels_only() {
    let tablet = Tablet::open(0, PASSPHRASE).expect("a free port");
    tablet.edit_pages(true);
    let mut pad = WingPad::new(&tablet);
    pad.introduce(PASSPHRASE);
    for _ in 0..2 {
        assert_eq!(pad.receive(), "PANELS PAGES");
        pad.send("OK");
    }
    wait(|| tablet.is_outdated());
    assert!(tablet.is_there());
    assert_eq!(tablet.pages(), None);
}

#[test]
fn only_one_tablet_is_edited() {
    let tablet = Tablet::open(0, PASSPHRASE).expect("a free port");
    let mut first = editing(&tablet);
    first.answer("free", "own::v_lights");
    wait(|| tablet.pages().is_some());
    let mut second = WingPad::new(&tablet);
    second.introduce(PASSPHRASE);
    tablet.change_pages(pages("own::v_lights"), pages("-"));
    for _ in 0..3 {
        assert_eq!(second.receive(), "PANELS PAGES");
        second.send("OK PAGES");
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
