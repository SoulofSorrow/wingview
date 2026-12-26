//! The window for the own pages, together with a stand-in for WingPad that carries out the changes.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use common::pad::{PASSPHRASE, WingPad};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Ui, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use wingview::{
    editor::{Editor, window},
    hud::install_style,
    pages::{decode, encode},
    tablet::Tablet,
};

/// The pages of the stand-in, and whether the player is editing on it.
type Shelf = Arc<Mutex<(String, bool)>>;

/// Shows nothing but the window.
struct Room {
    editor: Editor,
    tablet: Tablet,
}

impl eframe::App for Room {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        window(ui.ctx(), self.tablet.pages().is_some(), |ui| self.editor.show(ui, &self.tablet));
    }
}

struct Desk {
    harness: Harness<'static, Room>,
    shelf: Shelf,
}

impl Desk {
    fn open(pages: &str) -> Self {
        Self::sized(pages, [1280.0, 720.0])
    }

    fn sized(pages: &str, size: [f32; 2]) -> Self {
        let tablet = Tablet::open(0, PASSPHRASE).expect("a free port");
        tablet.edit_pages(true);
        let shelf: Shelf = Arc::new(Mutex::new((pages.to_owned(), false)));
        let mut pad = WingPad::new(&tablet);
        let theirs = Arc::clone(&shelf);
        std::thread::spawn(move || {
            pad.introduce(PASSPHRASE);
            while let Some(order) = pad.next_order() {
                let mut shelf = theirs.lock().expect("the shelf");
                if let Some((before, after)) = order.strip_prefix("WRITE ").and_then(|lists| lists.split_once(' '))
                    && !shelf.1
                    && before == shelf.0
                {
                    after.clone_into(&mut shelf.0);
                }
                pad.answer(if shelf.1 { "busy" } else { "free" }, &shelf.0);
            }
        });
        let harness =
            Harness::builder().with_size(size).with_step_dt(0.02).with_max_steps(50).build_eframe(move |cc| {
                install_style(&cc.egui_ctx);
                Room { editor: Editor::default(), tablet }
            });
        let mut desk = Self { harness, shelf };
        desk.wait_until(|desk| desk.has("Aktion suchen"));
        desk
    }

    fn has(&self, label: &str) -> bool {
        self.harness.query_by_label(label).is_some()
    }

    fn wait_until(&mut self, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !done(self) {
            assert!(Instant::now() < end, "waited in vain, the tablet has {:?}", self.shelf);
            std::thread::sleep(Duration::from_millis(10));
            self.harness.step();
        }
    }

    /// Waits until the tablet has these pages.
    fn expect(&mut self, pages: &str) {
        self.wait_until(|desk| desk.shelf.lock().expect("the shelf").0 == pages);
        self.harness.run_steps(3);
    }

    fn place(&self, label: &str) -> Pos2 {
        self.harness.get_by_label(label).rect().center()
    }

    fn pointer(&mut self, pos: Pos2, pressed: bool) {
        self.harness.event(Event::PointerMoved(pos));
        self.harness.step();
        self.harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.harness.step();
    }

    fn click(&mut self, label: &str) {
        let place = self.place(label);
        self.pointer(place, true);
        self.pointer(place, false);
        self.harness.run_steps(3);
    }

    fn type_into(&mut self, label: &str, text: &str) {
        let field =
            |harness: &Harness<'static, Room>| harness.get_by_role_and_label(Role::TextInput, label).rect().center();
        let place = field(&self.harness);
        self.pointer(place, true);
        self.pointer(place, false);
        self.harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.harness.step();
        self.harness.event(Event::Text(text.to_owned()));
        self.harness.run_steps(3);
    }
}

#[test]
fn a_page_is_added_named_and_filled() {
    let mut desk = Desk::open("own::v_lights");
    desk.click("+ Neue Seite");
    // The name is marked, so that typing replaces it.
    desk.harness.event(Event::Text("Handel".to_owned()));
    desk.harness.step();
    desk.type_into("Aktion suchen", "fahrwerk");
    assert!(!desk.has("Schleudersitz"));
    desk.click("Fahrwerk");
    desk.wait_until(|desk| desk.shelf.lock().expect("the shelf").0.contains("v_toggle_landing_system"));
    let pages = decode(&desk.shelf.lock().expect("the shelf").0).expect("valid pages");
    assert_eq!(pages.len(), 2);
    assert_eq!((pages[0].title(), pages[1].title()), ("Eigene", "Handel"));
    assert_eq!(pages[1].actions, ["v_toggle_landing_system"]);
}

#[test]
fn buttons_are_dragged_moved_and_removed() {
    let mut desk = Desk::open("own::v_eject,v_vtol_toggle,mobiglas");
    let (from, to) = (desk.place("Schleudersitz"), desk.place("mobiGlas"));
    desk.pointer(from, true);
    for step in 1..=10_u8 {
        desk.harness.event(Event::PointerMoved(from + (to - from) * f32::from(step) / 10.0));
        desk.harness.step();
    }
    desk.pointer(to, false);
    desk.expect("own::v_vtol_toggle,mobiglas,v_eject");
    desk.click("Schleudersitz");
    desk.click("Nach vorn");
    desk.expect("own::v_vtol_toggle,v_eject,mobiglas");
    desk.click("Nach hinten");
    desk.expect("own::v_vtol_toggle,mobiglas,v_eject");
    desk.click("Entfernen");
    desk.expect("own::v_vtol_toggle,mobiglas");
}

#[test]
fn a_page_is_renamed_and_deleted_after_a_question() {
    let mut desk = Desk::open("own::;a1:41:v_lights");
    desk.click("A");
    desk.type_into("Name", "Rettung");
    // Turning the page ends the typing.
    desk.click("Eigene");
    desk.expect(&format!("own::;a1:{}:v_lights", "52657474756e67"));
    desk.click("Rettung");
    desk.click("Seite löschen");
    assert_eq!(decode(&desk.shelf.lock().expect("the shelf").0).expect("valid pages").len(), 2);
    desk.click("Wirklich löschen?");
    desk.expect("own::");
    desk.click("Seite löschen");
    desk.click("Wirklich löschen?");
    desk.expect(&encode(&[]));
    desk.wait_until(|desk| desk.has("Du hast noch keine eigene Seite. Lege links eine an."));
}

#[test]
fn nothing_is_changed_while_the_player_edits_on_the_tablet() {
    let mut desk = Desk::open("own::v_lights");
    desk.shelf.lock().expect("the shelf").1 = true;
    desk.wait_until(|desk| {
        desk.has("Du bearbeitest gerade auf dem Tablet. Tippe dort auf „Fertig“, dann geht es hier weiter.")
    });
    desk.click("+ Neue Seite");
    desk.harness.run_steps(5);
    desk.shelf.lock().expect("the shelf").1 = false;
    desk.wait_until(|desk| desk.has("Jede Änderung ist sofort auf dem Tablet."));
    desk.expect("own::v_lights");
}

#[test]
fn a_change_on_the_tablet_wins_and_is_reported() {
    let mut desk = Desk::open("own::v_lights");
    "own::v_eject".clone_into(&mut desk.shelf.lock().expect("the shelf").0);
    desk.click("+ Neue Seite");
    desk.wait_until(|desk| {
        desk.has("Auf dem Tablet hatte sich etwas geändert. Deine letzte Änderung wurde nicht übernommen.")
    });
    desk.expect("own::v_eject");
}

#[test]
fn the_window_fits_into_small_ones() {
    for size in [[480.0, 270.0], [800.0, 600.0], [1280.0, 720.0], [1920.0, 1080.0], [1080.0, 1920.0]] {
        let desk = Desk::sized("own::v_lights", size);
        let close = desk.harness.query_all_by_label("Eigene Seiten bearbeiten").next().expect("the window").rect();
        assert!(close.left() >= 0.0 && close.top() >= 0.0, "{size:?}: {close:?}");
        if size[0] >= 1280.0 {
            let close = desk.harness.get_by_label("Schließen").rect();
            assert!(close.bottom() < size[1] - 50.0, "{size:?}: {close:?}");
        }
    }
}
