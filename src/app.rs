//! The window: start, menu, keys and settings.

use std::{
    sync::mpsc::{Receiver, channel},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use eframe::egui::{self, Align2, Key, RichText, ViewportCommand, WindowLevel};

use crate::{
    alerts::{ActiveAlerts, Alert, AlertWatch},
    demo,
    editor::{self, Editor},
    hud::{self, color},
    layout::{self, Panel},
    link::{Link, Reading, Waiting},
    overview::{self, Scene},
    settings::Settings,
    sound::{Bell, Output},
    tablet::{self, Tablet},
    update,
};

/// The game sends 20 frames a second; blinking needs no more.
const FRAME: Duration = Duration::from_millis(50);
/// Often enough to notice that the values are outdated.
const IDLE: Duration = Duration::from_millis(500);

enum Source {
    /// Nothing is set up.
    None,
    Game(Box<Link>),
    /// The demo and the time it started.
    Demo(Instant),
}

/// The program.
pub struct App {
    settings: Settings,
    source: Source,
    alerts: AlertWatch,
    bell: Bell,
    output: Box<dyn Output>,
    /// The values of this moment and their most urgent alert.
    reading: Result<Reading, Waiting>,
    alert: Option<Alert>,
    started: Instant,
    /// The settings being edited, while their window is open.
    draft: Option<Settings>,
    problem: Option<&'static str>,
    rejected: bool,
    /// Open while the player shares the layout.
    tablet: Option<Tablet>,
    /// Whether the window for distributing the panels is open.
    distributing: bool,
    /// Open while the player edits the own pages of the tablet.
    editor: Option<Editor>,
    /// Why the layout cannot be shared.
    tablet_problem: Option<&'static str>,
    /// The connected sound devices, while the window for the sound output is open.
    devices: Option<Vec<String>>,
    /// Asks for the address of the newest release.
    ask: Option<fn() -> Option<String>>,
    /// Where the answer arrives.
    answer: Option<Receiver<Option<String>>>,
}

impl App {
    /// `demo_at` starts the demo at that second instead of connecting to the game.
    /// Alerts are played through `output`.
    pub fn new(cc: &eframe::CreationContext<'_>, demo_at: Option<f64>, output: Box<dyn Output>) -> Self {
        hud::install_style(&cc.egui_ctx);
        let settings = cc.storage.map(Settings::load).unwrap_or_default();
        set_on_top(&cc.egui_ctx, settings.always_on_top);
        let mut app = Self {
            settings,
            source: Source::None,
            alerts: AlertWatch::default(),
            bell: Bell::default(),
            output,
            reading: Err(Waiting::ForSetup),
            alert: None,
            started: Instant::now(),
            draft: None,
            problem: None,
            rejected: false,
            tablet: None,
            distributing: false,
            editor: None,
            tablet_problem: None,
            devices: None,
            ask: None,
            answer: None,
        };
        app.share();
        if let Some(at) = demo_at {
            let now = Instant::now();
            app.source = Source::Demo(now.checked_sub(Duration::from_secs_f64(at)).unwrap_or(now));
        } else if app.connect(&cc.egui_ctx).is_err() {
            app.draft = Some(app.settings.clone());
        }
        app
    }

    fn connect(&mut self, ctx: &egui::Context) -> Result<(), &'static str> {
        let (address, passphrase) = self.settings.checked()?;
        let after_rejection = std::mem::take(&mut self.rejected);
        // End the old connection first, so that the game never sees two.
        self.source = Source::None;
        let link = Link::open(address, passphrase, after_rejection, ctx.clone())
            .map_err(|_| "Windows hat die Verbindung nicht zugelassen. Starte das Programm neu.")?;
        self.source = Source::Game(Box::new(link));
        Ok(())
    }

    /// Opens or closes the door for the tablet, as the settings say.
    fn share(&mut self) {
        // Close the old one first: it holds the port.
        self.tablet = None;
        self.tablet_problem = None;
        if !self.settings.shared {
            return;
        }
        if self.settings.passphrase.trim().is_empty() {
            self.tablet_problem = Some("Trage zuerst in den Einstellungen (F2) die Passphrase ein.");
            return;
        }
        match Tablet::open(tablet::PORT, &self.settings.passphrase) {
            Ok(tablet) => self.tablet = Some(tablet),
            Err(_) => self.tablet_problem = Some("Port 2943 ist belegt. Läuft WingView schon einmal?"),
        }
    }

    /// Looks for a newer version, unless the player has switched that off or it was done today.
    /// `ask` returns the address of the newest release and may take a while.
    pub fn look_for_updates(&mut self, ask: fn() -> Option<String>) {
        self.ask = Some(ask);
        if !self.settings.updates || !update::is_due(self.settings.update_asked, unix_now()) {
            return;
        }
        let (sender, answer) = channel();
        // Without a thread there is no answer, and the next start tries again.
        let _ = std::thread::Builder::new().name("update".to_owned()).spawn(move || sender.send(ask()));
        self.answer = Some(answer);
    }

    fn take_answer(&mut self) {
        let Some(address) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) else { return };
        self.answer = None;
        if let Some(address) = address {
            self.settings.update_asked = unix_now();
            self.settings.update_found = update::newer(&address).unwrap_or_default();
        }
    }

    /// The newer version to tell the player about.
    fn update(&self) -> Option<&str> {
        let found = self.settings.update_found.as_str();
        (self.settings.updates && update::is_newer(found)).then_some(found)
    }

    fn read(&mut self) -> Result<Reading, Waiting> {
        match &mut self.source {
            Source::None => Err(Waiting::ForSetup),
            Source::Game(link) => link.read(),
            Source::Demo(started) => Ok(demo::reading(started.elapsed().as_secs_f64())),
        }
    }

    fn close_windows(&mut self) {
        self.draft = None;
        self.distributing = false;
        self.devices = None;
        self.editor = None;
    }

    /// Whether one of the windows covers the overview.
    fn is_covered(&self) -> bool {
        self.draft.is_some() || self.distributing || self.devices.is_some() || self.editor.is_some()
    }

    fn open_settings(&mut self) {
        self.close_windows();
        self.problem = None;
        self.draft = Some(self.settings.clone());
    }

    fn toggle_demo(&mut self, ctx: &egui::Context) {
        if matches!(self.source, Source::Demo(_)) {
            if self.connect(ctx).is_err() {
                self.source = Source::None;
                self.open_settings();
            }
        } else {
            self.close_windows();
            self.source = Source::Demo(Instant::now());
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let pressed = |key| ctx.input(|input| input.key_pressed(key));
        if pressed(Key::F11) {
            toggle_fullscreen(ctx);
        }
        if pressed(Key::F2) && self.draft.is_none() {
            self.open_settings();
        } else if pressed(Key::Escape) {
            if self.is_covered() {
                self.close_windows();
            } else if is_fullscreen(ctx) {
                toggle_fullscreen(ctx);
            }
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(270.0);
        let ctx = ui.ctx().clone();
        if let Some(version) = self.update() {
            if ui.button(format!("Version {version} herunterladen")).clicked() {
                update::open_page();
            }
            ui.separator();
        }
        if ui.button("Einstellungen (F2)").clicked() {
            self.open_settings();
        }
        if ui.button("Anzeigen verteilen").clicked() {
            self.close_windows();
            self.distributing = true;
        }
        if ui.button("Eigene Seiten bearbeiten").clicked() {
            self.close_windows();
            self.editor = Some(Editor::default());
        }
        if ui.button("Tonausgabe").clicked() {
            self.close_windows();
            self.devices = Some(self.output.devices());
        }
        let label = if is_fullscreen(&ctx) { "Vollbild verlassen (F11)" } else { "Vollbild (F11)" };
        if ui.button(label).clicked() {
            toggle_fullscreen(&ctx);
        }
        let on_top = self.settings.always_on_top;
        if ui.button(if on_top { "Nicht mehr im Vordergrund halten" } else { "Immer im Vordergrund" }).clicked() {
            self.settings.always_on_top = !on_top;
            set_on_top(&ctx, !on_top);
        }
        let updates = self.settings.updates;
        if ui.button(if updates { "Nicht mehr nach Updates suchen" } else { "Nach Updates suchen" }).clicked() {
            self.settings.updates = !updates;
            self.answer = None;
            if let Some(ask) = self.ask {
                self.look_for_updates(ask);
            }
        }
        let label = if matches!(self.source, Source::Demo(_)) { "Demo beenden" } else { "Demo starten" };
        if ui.button(label).clicked() {
            self.toggle_demo(&ctx);
        }
        ui.separator();
        if ui.button("Beenden").clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.draft.take() else { return };
        let (mut connect, mut demo, mut keep) = (false, false, true);
        egui::Window::new("Verbindung zum Spiel")
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 9.0;
                ui.label("1. Öffne im Spiel Options, Comms, FOIP, VR & Head Tracking und scrolle ganz nach unten.");
                ui.label("2. Stelle Game Telemetry auf Yes. Für Bildrate und Ping auch Game Telemetry Debug Info.");
                ui.label("3. Klicke auf Game Telemetry Passphrase, um sie zu kopieren, und füge sie hier ein.");
                ui.add_space(6.0);
                let name = ui.label(RichText::new("Passphrase").color(color::DIM));
                let field = egui::TextEdit::singleline(&mut draft.passphrase).password(true).desired_width(f32::INFINITY);
                let entered = ui.add(field).labelled_by(name.id).lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                let name = ui.label(RichText::new("Adresse (auf demselben PC unverändert lassen)").color(color::DIM));
                ui.add(egui::TextEdit::singleline(&mut draft.address).desired_width(f32::INFINITY)).labelled_by(name.id);
                if let Some(problem) = self.problem {
                    ui.label(RichText::new(problem).color(color::CAUTION));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    connect = ui.button("Speichern und verbinden").clicked() || entered;
                    demo = ui.button("Demo ansehen").clicked();
                    if ui.button("Schließen").clicked() {
                        keep = false;
                    }
                });
                let text = if cfg!(windows) {
                    "Die Passphrase wird mit deinem Windows-Konto verschlüsselt gespeichert. Die Anzeige liest nur mit, \
                     speichert keine Spieldaten und sendet keine ins Internet. Einmal am Tag fragt sie bei GitHub nach \
                     einer neuen Version. Das kannst du im Menü abschalten."
                } else {
                    "Auf diesem System wird die Passphrase nicht gespeichert."
                };
                ui.label(RichText::new(text).size(14.0).color(color::DIM));
            });
        if demo {
            self.source = Source::Demo(Instant::now());
        } else if connect {
            draft = Settings { address: draft.address, passphrase: draft.passphrase, ..self.settings.clone() };
            match draft.checked() {
                Ok(_) => {
                    self.settings = draft;
                    self.share();
                    self.problem = self.connect(ctx).err();
                    if self.problem.is_some() {
                        self.draft = Some(self.settings.clone());
                    }
                }
                Err(problem) => {
                    self.problem = Some(problem);
                    self.draft = Some(draft);
                }
            }
        } else if keep {
            self.draft = Some(draft);
        }
    }

    fn distribution_window(&mut self, ctx: &egui::Context) {
        if !self.distributing {
            return;
        }
        let (mut close, mut shared) = (false, self.settings.shared);
        egui::Window::new("Anzeigen verteilen")
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 7.0;
                ui.checkbox(&mut shared, "Mit WingPad auf dem Tablet teilen");
                let (text, tone) = match (&self.tablet, self.tablet_problem) {
                    (_, Some(problem)) => (problem, color::CAUTION),
                    (Some(tablet), _) if tablet.is_there() => ("Das Tablet ist verbunden.", color::DATA),
                    (Some(_), _) => ("Kein Tablet verbunden. Solange zeigt der PC alles.", color::DIM),
                    (None, _) => ("Was hier auf Tablet steht, zeigt WingPad statt WingView.", color::DIM),
                };
                ui.label(RichText::new(text).color(tone));
                ui.add_enabled_ui(shared, |ui| {
                    egui::Grid::new("panels").num_columns(3).spacing([18.0, 5.0]).show(ui, |ui| {
                        for panel in Panel::SHARED {
                            let on_tablet = self.settings.on_tablet.contains(&panel);
                            ui.label(panel.label());
                            if ui.radio(!on_tablet, "PC").clicked() {
                                self.settings.on_tablet.retain(|other| *other != panel);
                            }
                            if ui.radio(on_tablet, "Tablet").clicked() && !on_tablet {
                                self.settings.on_tablet.push(panel);
                            }
                            ui.end_row();
                        }
                    });
                });
                let text = "Fragt die Windows-Firewall, erlaube WingView in privaten Netzwerken. Übertragen \
                            werden nur diese Verteilung und deine eigenen Seiten.";
                ui.label(RichText::new(text).size(14.0).color(color::DIM));
                close = ui.button("Schließen").clicked();
            });
        if shared != self.settings.shared {
            self.settings.shared = shared;
            self.share();
        }
        if close {
            self.distributing = false;
        }
    }

    fn sound_window(&mut self, ctx: &egui::Context) {
        let Some(devices) = &self.devices else { return };
        let (mut close, mut test) = (false, false);
        let Settings { sound, sound_device: chosen, .. } = &mut self.settings;
        egui::Window::new("Tonausgabe")
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 7.0;
                ui.checkbox(sound, "Alarmtöne abspielen");
                ui.add_enabled_ui(*sound, |ui| {
                    ui.radio_value(chosen, String::new(), "Standardgerät von Windows");
                    for device in devices {
                        ui.radio_value(chosen, device.clone(), device);
                    }
                    if !chosen.is_empty() && !devices.contains(chosen) {
                        let text = format!("{chosen} ist nicht angeschlossen. Solange bleibt WingView stumm.");
                        ui.label(RichText::new(text).color(color::CAUTION));
                    }
                });
                let text = "Töne gibt es bei Raketen, Treffern, Kampfunfähigkeit, Schilden unter 25 %, Treibstoff unter \
                            15 % und kurz vor dem Ende eines Quantum-Sprungs. Die Lautstärke stellst du im \
                            Lautstärkemixer von Windows ein.";
                ui.label(RichText::new(text).size(14.0).color(color::DIM));
                ui.horizontal(|ui| {
                    test = ui.add_enabled(*sound, egui::Button::new("Probeton")).clicked();
                    close = ui.button("Schließen").clicked();
                });
            });
        if test {
            self.output.play(&self.settings.sound_device, Alert::ShieldsLow);
            self.devices = Some(self.output.devices());
        }
        if close {
            self.devices = None;
        }
    }

    fn editor_window(&mut self, ctx: &egui::Context) {
        if let Some(tablet) = &self.tablet {
            tablet.edit_pages(self.editor.is_some());
        }
        let Some(mut editor) = self.editor.take() else { return };
        let mut shared = self.settings.shared;
        let large = self.tablet.as_ref().is_some_and(|tablet| tablet.pages().is_some());
        let keep = editor::window(ctx, large, |ui| match (&self.tablet, self.tablet_problem) {
            (Some(tablet), _) => editor.show(ui, tablet),
            (None, problem) => {
                ui.checkbox(&mut shared, "Mit WingPad auf dem Tablet teilen");
                let hint =
                    "Die Seiten sind auf dem Tablet gespeichert. Schalte das Teilen ein, um sie hier zu bearbeiten.";
                let (text, tone) = problem.map_or((hint, color::DIM), |problem| (problem, color::CAUTION));
                ui.label(RichText::new(text).color(tone));
            }
        });
        if shared != self.settings.shared {
            self.settings.shared = shared;
            self.share();
        }
        self.editor = keep.then_some(editor);
    }
}

impl eframe::App for App {
    /// Runs even while the window is minimized, so that alerts can be heard then, too.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.take_answer();
        self.reading = self.read();
        let now = self.started.elapsed().as_secs_f64();
        self.alert = self.alerts.update(self.reading.as_ref().ok(), now);
        let audible = if self.settings.sound { self.alerts.active() } else { ActiveAlerts::default() };
        if let Some(alert) = self.bell.update(audible, now) {
            self.output.play(&self.settings.sound_device, alert);
        }
        ctx.request_repaint_after(if self.reading.is_ok() { FRAME } else { IDLE });
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        let reading = std::mem::replace(&mut self.reading, Err(Waiting::ForSetup));
        if matches!(reading, Err(Waiting::Rejected)) && !self.rejected {
            self.rejected = true;
            self.open_settings();
            self.problem = Some("Das Spiel hat die Passphrase abgelehnt. Kopiere sie im Spiel neu.");
        }
        let now = self.started.elapsed().as_secs_f64();
        let demo = matches!(self.source, Source::Demo(_));
        let mut on_tablet: &[Panel] = &[];
        if let Some(tablet) = &self.tablet {
            // Without values from the game the PC shows none of the panels.
            let here = Panel::SHARED.into_iter().filter(|panel| !self.settings.on_tablet.contains(panel));
            tablet.show(if reading.is_ok() && !demo { layout::join(here) } else { String::new() });
            if tablet.is_there() && !demo {
                on_tablet = &self.settings.on_tablet;
            }
        }
        let scene = Scene {
            reading: reading.as_ref().map_err(|waiting| *waiting),
            alert: self.alert,
            on_tablet,
            demo,
            covered: self.is_covered(),
            update: self.update(),
            pulse: ((now * std::f64::consts::TAU * 1.2).sin() * 0.5 + 0.5) as f32,
        };
        let window = ui.max_rect();
        overview::draw(ui.painter(), window, &scene);
        let surface = ui.interact(window, ui.scope_id().with("surface"), egui::Sense::click());
        if surface.double_clicked() {
            toggle_fullscreen(&ctx);
        }
        surface.context_menu(|ui| self.menu(ui));
        self.settings_window(&ctx);
        self.distribution_window(&ctx);
        self.sound_window(&ctx);
        self.editor_window(&ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings.save(storage);
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn is_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|input| input.viewport().fullscreen.unwrap_or(false))
}

fn toggle_fullscreen(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_fullscreen(ctx)));
}

fn set_on_top(ctx: &egui::Context, on_top: bool) {
    let level = if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
}
