//! The window as the player uses it: settings, menu, keys and the way to the game.

mod common;

use std::{
    cell::RefCell,
    collections::HashMap,
    io::{BufRead, BufReader},
    net::TcpStream,
    rc::Rc,
    time::{Duration, Instant},
};

use common::Screen;
use eframe::{
    App as _,
    egui::{Event, Key, Modifiers, PointerButton, Pos2, ViewportCommand, ViewportId, WindowLevel, accesskit::Role},
};
use egui_kittest::{Harness, kittest::Queryable};
use sc_telemetry_mock::{MockServer, sample_frames};
use sc_telemetry_proto::v1::{VehicleFrame, VehicleState};
use tokio::runtime::Runtime;
use wingview::{alerts::Alert, app::App, sound::Output, tablet::PORT};

const SETTINGS: &str = "Verbindung zum Spiel";
const REJECTED: &str = "Das Spiel hat die Passphrase abgelehnt. Kopiere sie im Spiel neu.";
const MIDDLE: Pos2 = Pos2::new(640.0, 360.0);

/// What the program keeps between two starts.
#[derive(Default)]
struct Memory(HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

/// Writes down what would be played, so that the tests stay silent.
#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<(String, Alert)>>>);

impl Output for Recorder {
    fn devices(&self) -> Vec<String> {
        vec!["Lautsprecher".to_owned(), "Kopfhörer".to_owned()]
    }
    fn play(&self, device: &str, alert: Alert) {
        self.0.borrow_mut().push((device.to_owned(), alert));
    }
}

struct Window(Harness<'static, App>);

impl Window {
    fn open(demo_at: Option<f64>) -> Self {
        Self::with_sound(demo_at, Recorder::default())
    }

    fn with_sound(demo_at: Option<f64>, output: Recorder) -> Self {
        // Short steps, so that two clicks count as a double click. Many, since the connection asks for
        // frames at any time, and more often on a slow computer.
        let builder = Harness::builder().with_size([1280.0, 720.0]).with_step_dt(0.02).with_max_steps(50);
        Self(builder.build_eframe(move |cc| App::new(cc, demo_at, Box::new(output))))
    }

    /// Runs one frame and returns what the program asks of the window.
    fn step(&mut self) -> Vec<ViewportCommand> {
        self.0.step();
        self.0.output().viewport_output[&ViewportId::ROOT].commands.clone()
    }

    /// Lets the program handle these events one after the other.
    fn send(&mut self, events: impl IntoIterator<Item = Event>) -> Vec<ViewportCommand> {
        let mut commands = Vec::new();
        for event in events {
            self.0.event(event);
            commands.extend(self.step());
        }
        commands
    }

    fn press(&mut self, key: Key) -> Vec<ViewportCommand> {
        let event =
            |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        self.send([event(true), event(false)])
    }

    fn click(&mut self, pos: Pos2, button: PointerButton) -> Vec<ViewportCommand> {
        let event = |pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        self.send([Event::PointerMoved(pos), event(true), event(false)])
    }

    fn click_on(&mut self, label: &str) -> Vec<ViewportCommand> {
        self.0.run();
        let pos = self.0.get_by_label(label).rect().center();
        let commands = self.click(pos, PointerButton::Primary);
        self.0.run();
        commands
    }

    fn choose(&mut self, entry: &str) -> Vec<ViewportCommand> {
        // The corner is free even while the settings are open.
        self.click(Pos2::new(20.0, 200.0), PointerButton::Secondary);
        self.click_on(entry)
    }

    fn enter(&mut self, role: Role, text: &str) {
        self.0.run();
        self.0.get_by_role(role).focus();
        self.0.run();
        self.0.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.0.get_by_role(role).type_text(text);
        self.0.run();
    }

    fn has(&self, label: &str) -> bool {
        self.0.query_by_label(label).is_some()
    }

    fn shows(&self, text: &str) -> bool {
        Screen::new(&self.0.output().shapes).shows(text)
    }

    fn set_fullscreen(&mut self, on: bool) {
        let window = self.0.input_mut().viewports.get_mut(&ViewportId::ROOT).expect("the window");
        window.fullscreen = Some(on);
    }

    fn wait_until(&mut self, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !done(self) {
            assert!(Instant::now() < end, "waited in vain");
            std::thread::sleep(Duration::from_millis(10));
            self.step();
        }
    }
}

fn game() -> (Runtime, MockServer) {
    let runtime = Runtime::new().expect("a runtime for the mock server");
    let frames = sample_frames(3).into_iter().map(|mut frame| {
        let state = Some(VehicleState { name: "Testschiff".to_owned(), ..Default::default() });
        frame.vehicle = Some(VehicleFrame { state });
        frame
    });
    let mock = runtime.block_on(MockServer::builder().frames(frames).passphrase("right").start());
    (runtime, mock)
}

#[test]
fn the_first_start_asks_for_the_passphrase() {
    let window = Window::open(None);
    assert!(window.has(SETTINGS));
    assert!(window.shows("OFFLINE"));
}

#[test]
fn a_missing_passphrase_is_reported_and_the_window_stays() {
    let mut window = Window::open(None);
    window.click_on("Speichern und verbinden");
    assert!(window.has(SETTINGS) && window.has("Die Passphrase fehlt."));
}

#[test]
fn a_public_address_is_refused() {
    let mut window = Window::open(None);
    window.enter(Role::PasswordInput, "right");
    window.enter(Role::TextInput, "8.8.8.8");
    window.click_on("Speichern und verbinden");
    assert!(window.has("Nur Adressen im eigenen Netz sind erlaubt, weil das Spiel unverschlüsselt sendet."));
}

#[test]
fn a_rejected_passphrase_can_be_corrected_with_enter() {
    let (_runtime, mock) = game();
    let mut window = Window::open(None);
    window.enter(Role::TextInput, &mock.addr().to_string());
    window.enter(Role::PasswordInput, "wrong");
    window.click_on("Speichern und verbinden");
    window.wait_until(|window| window.has(REJECTED));

    window.enter(Role::PasswordInput, "right");
    window.press(Key::Enter);
    assert!(!window.has(SETTINGS));
    window.wait_until(|window| window.shows("Testschiff"));
    assert!(window.shows("VERBUNDEN"));
    assert!(mock.counters().trigger_calls.is_empty());
}

#[test]
fn a_rejection_does_not_reopen_closed_settings() {
    let (_runtime, mock) = game();
    let mut window = Window::open(None);
    window.enter(Role::TextInput, &mock.addr().to_string());
    window.enter(Role::PasswordInput, "wrong");
    window.click_on("Speichern und verbinden");
    window.wait_until(|window| window.has(REJECTED));
    window.click_on("Schließen");
    window.0.run_steps(5);
    assert!(!window.has(SETTINGS));
    assert!(window.shows("DAS SPIEL HAT DIE PASSPHRASE ABGELEHNT"));
}

#[test]
fn f2_opens_the_settings_and_escape_drops_the_changes() {
    let mut window = Window::open(Some(0.0));
    assert!(!window.has(SETTINGS));
    window.press(Key::F2);
    window.enter(Role::TextInput, "10.0.0.1");
    window.press(Key::Escape);
    assert!(!window.has(SETTINGS));
    window.press(Key::F2);
    window.0.run();
    assert_eq!(window.0.get_by_role(Role::TextInput).value().as_deref(), Some("127.0.0.1:2942"));
}

#[test]
fn the_demo_starts_from_the_settings_and_ends_in_the_menu() {
    let mut window = Window::open(None);
    window.click_on("Demo ansehen");
    assert!(!window.has(SETTINGS));
    assert!(window.shows("Demo Pathfinder") && window.shows("DEMO"));
    window.choose("Demo beenden");
    // Without a passphrase there is nothing to return to.
    assert!(window.has(SETTINGS));
    assert!(!window.shows("DEMO"));
    window.choose("Demo starten");
    assert!(!window.has(SETTINGS));
    assert!(window.shows("DEMO"));
}

#[test]
fn the_demo_starts_at_the_given_second() {
    // The last part of the demo is on foot.
    assert!(Window::open(Some(100.0)).shows("Zu Fuß"));
}

#[test]
fn f11_and_a_double_click_switch_the_full_screen() {
    for fullscreen in [false, true] {
        let mut window = Window::open(Some(0.0));
        window.set_fullscreen(fullscreen);
        let expected = ViewportCommand::Fullscreen(!fullscreen);
        assert_eq!(window.press(Key::F11), std::slice::from_ref(&expected));
        assert_eq!(window.click(MIDDLE, PointerButton::Primary), []);
        assert_eq!(window.click(MIDDLE, PointerButton::Primary), std::slice::from_ref(&expected));
        let entry = if fullscreen { "Vollbild verlassen (F11)" } else { "Vollbild (F11)" };
        assert_eq!(window.choose(entry), [expected]);
    }
}

#[test]
fn escape_closes_the_settings_first_and_then_the_full_screen() {
    let mut window = Window::open(Some(0.0));
    window.set_fullscreen(true);
    window.press(Key::F2);
    assert_eq!(window.press(Key::Escape), []);
    assert!(!window.has(SETTINGS));
    assert_eq!(window.press(Key::Escape), [ViewportCommand::Fullscreen(false)]);
    window.set_fullscreen(false);
    assert_eq!(window.press(Key::Escape), []);
}

#[test]
fn the_menu_opens_the_settings_and_closes_the_program() {
    let mut window = Window::open(Some(0.0));
    window.choose("Einstellungen (F2)");
    assert!(window.has(SETTINGS));
    assert_eq!(window.choose("Beenden"), [ViewportCommand::Close]);
}

#[test]
fn staying_on_top_is_switched_in_the_menu_and_kept() {
    let mut window = Window::open(Some(0.0));
    let level = ViewportCommand::WindowLevel;
    assert_eq!(window.choose("Immer im Vordergrund"), [level(WindowLevel::AlwaysOnTop)]);
    let mut memory = Memory::default();
    window.0.state_mut().save(&mut memory);

    let memory: &'static Memory = Box::leak(Box::new(memory));
    let mut window = Window(Harness::builder().with_size([1280.0, 720.0]).build_eframe(move |cc| {
        cc.storage = Some(memory);
        App::new(cc, Some(0.0), Box::new(Recorder::default()))
    }));
    assert_eq!(window.choose("Nicht mehr im Vordergrund halten"), [level(WindowLevel::Normal)]);
}

#[test]
fn the_player_distributes_the_panels_and_opens_the_door() {
    let (_runtime, mock) = game();
    let mut window = Window::open(None);
    window.enter(Role::TextInput, &mock.addr().to_string());
    window.choose("Anzeigen verteilen");
    window.click_on("Mit WingPad auf dem Tablet teilen");
    assert!(window.has("Trage zuerst in den Einstellungen (F2) die Passphrase ein."));
    assert!(TcpStream::connect(("127.0.0.1", PORT)).is_err());

    window.press(Key::F2);
    window.enter(Role::TextInput, &mock.addr().to_string());
    window.enter(Role::PasswordInput, "right");
    window.click_on("Speichern und verbinden");
    window.wait_until(|window| window.shows("Testschiff"));
    let stream = TcpStream::connect(("127.0.0.1", PORT)).expect("an open door");
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).expect("a greeting");
    assert!(line.starts_with("WINGVIEW 1 "));

    window.choose("Anzeigen verteilen");
    assert!(window.has("Kein Tablet verbunden. Solange zeigt der PC alles."));
    window.0.run();
    let first = window.0.get_all_by_label("Tablet").next().expect("a choice").rect().center();
    window.click(first, PointerButton::Primary);
    let mut memory = Memory::default();
    window.0.state_mut().save(&mut memory);
    assert_eq!(memory.0["on_tablet"], "FLIGHT");

    window.click_on("Mit WingPad auf dem Tablet teilen");
    assert!(TcpStream::connect(("127.0.0.1", PORT)).is_err());
    window.press(Key::Escape);
    assert!(!window.has("Anzeigen verteilen"));
}

#[test]
fn the_player_chooses_where_alerts_are_played() {
    let sounds = Recorder::default();
    // The shields of the demo are low at this second.
    let mut window = Window::with_sound(Some(53.0), sounds.clone());
    window.step();
    assert_eq!(sounds.0.take(), [(String::new(), Alert::ShieldsLow)]);

    window.choose("Tonausgabe");
    window.click_on("Kopfhörer");
    window.click_on("Probeton");
    assert_eq!(sounds.0.take(), [("Kopfhörer".to_owned(), Alert::ShieldsLow)]);
    window.press(Key::Escape);
    assert!(!window.has("Probeton"));

    let mut memory = Memory::default();
    window.0.state_mut().save(&mut memory);
    assert_eq!(memory.0["sound_device"], "Kopfhörer");
}

#[test]
fn a_disconnected_device_is_reported() {
    let memory: &'static mut Memory = Box::leak(Box::default());
    eframe::Storage::set_string(memory, "sound_device", "Headset".to_owned());
    let memory: &'static Memory = memory;
    let mut window = Window(
        Harness::builder().with_size([1280.0, 720.0]).with_step_dt(0.02).with_max_steps(50).build_eframe(move |cc| {
            cc.storage = Some(memory);
            App::new(cc, Some(0.0), Box::new(Recorder::default()))
        }),
    );
    window.choose("Tonausgabe");
    assert!(window.has("Headset ist nicht angeschlossen. Solange bleibt WingView stumm."));
}

#[test]
fn switched_off_alerts_stay_silent() {
    let memory: &'static mut Memory = Box::leak(Box::default());
    eframe::Storage::set_string(memory, "alert_sound", "false".to_owned());
    let memory: &'static Memory = memory;
    let sounds = Recorder::default();
    let output = sounds.clone();
    let mut window = Window(Harness::builder().with_size([1280.0, 720.0]).build_eframe(move |cc| {
        cc.storage = Some(memory);
        App::new(cc, Some(53.0), Box::new(output))
    }));
    window.step();
    assert!(sounds.0.borrow().is_empty());
}

#[test]
fn own_pages_have_their_own_window() {
    let mut window = Window::open(Some(0.0));
    window.choose("Eigene Seiten bearbeiten");
    assert!(window.has("Eigene Seiten bearbeiten"));
    window.click_on("Mit WingPad auf dem Tablet teilen");
    assert!(window.has("Trage zuerst in den Einstellungen (F2) die Passphrase ein."));
    window.press(Key::Escape);
    assert!(!window.has("Eigene Seiten bearbeiten"));
}

/// Opens the demo with these stored settings and answers the question for a new version with `ask`.
fn with_updates(stored: &[(&str, &str)], ask: fn() -> Option<String>) -> Window {
    let mut memory = Memory::default();
    for (key, value) in stored {
        memory.0.insert((*key).to_owned(), (*value).to_owned());
    }
    let memory: &'static Memory = Box::leak(Box::new(memory));
    let mut window = Window(
        Harness::builder().with_size([1280.0, 720.0]).with_step_dt(0.02).with_max_steps(50).build_eframe(move |cc| {
            cc.storage = Some(memory);
            let mut app = App::new(cc, Some(0.0), Box::new(Recorder::default()));
            app.look_for_updates(ask);
            app
        }),
    );
    // The answer comes from another thread.
    let end = Instant::now() + Duration::from_millis(300);
    while Instant::now() < end {
        window.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    window
}

fn saved(window: &mut Window) -> HashMap<String, String> {
    let mut memory = Memory::default();
    window.0.state_mut().save(&mut memory);
    memory.0
}

fn seconds_ago(seconds: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    (now - seconds).to_string()
}

const NEWER: fn() -> Option<String> = || Some("https://github.com/x/y/releases/tag/v999.0.0".to_owned());
/// Shows up in the settings if it is asked.
const OTHER: fn() -> Option<String> = || Some("https://github.com/x/y/releases/tag/v888.0.0".to_owned());
const UPDATE_HINT: &str = "Neue Version 999.0.0: Rechtsklick";
const UPDATE_ENTRY: &str = "Version 999.0.0 herunterladen";

#[test]
fn a_new_version_is_announced_and_kept_until_the_next_start() {
    let mut window = with_updates(&[], NEWER);
    assert!(window.shows(UPDATE_HINT));
    let stored = saved(&mut window);
    assert_eq!(stored["update_found"], "999.0.0");

    // The same day, the next start shows it without asking again.
    let stored: Vec<(&str, &str)> = stored.iter().map(|(key, value)| (key.as_str(), value.as_str())).collect();
    let mut window = with_updates(&stored, OTHER);
    assert!(window.shows(UPDATE_HINT));
    window.click(Pos2::new(20.0, 200.0), PointerButton::Secondary);
    window.0.run();
    assert!(window.has(UPDATE_ENTRY));
}

#[test]
fn an_old_version_or_no_release_is_not_announced() {
    for ask in [(|| Some("https://github.com/x/y/releases/tag/v0.0.1".to_owned())) as fn() -> Option<String>, || {
        Some("https://github.com/x/y/releases".to_owned())
    }] {
        let mut window = with_updates(&[], ask);
        assert!(window.shows("Rechtsklick öffnet das Menü"));
        assert_ne!(saved(&mut window)["update_asked"], "0");
    }
}

#[test]
fn it_asks_again_after_a_day_or_a_failure() {
    let window = with_updates(&[("update_asked", &seconds_ago(90_000))], NEWER);
    assert!(window.shows(UPDATE_HINT));
    // Without a connection, the next start tries again.
    let mut window = with_updates(&[], || None);
    assert_eq!(saved(&mut window)["update_asked"], "0");
}

#[test]
fn the_search_for_updates_can_be_switched_off() {
    let mut window = with_updates(&[], NEWER);
    window.choose("Nicht mehr nach Updates suchen");
    assert!(!window.shows(UPDATE_HINT));
    assert_eq!(saved(&mut window)["update_check"], "false");

    let mut window = with_updates(&[("update_check", "false")], OTHER);
    assert_eq!(saved(&mut window)["update_asked"], "0");
    assert!(window.shows("Rechtsklick öffnet das Menü"));
    window.choose("Nach Updates suchen");
    assert_eq!(saved(&mut window)["update_check"], "true");
}
