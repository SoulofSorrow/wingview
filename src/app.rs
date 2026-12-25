//! The window: start, menu, keys and settings.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Key, RichText, ViewportCommand, WindowLevel};

use crate::{
    alerts::AlertWatch,
    demo,
    hud::{self, color},
    link::{Link, Reading, Waiting},
    overview::{self, Scene},
    settings::Settings,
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
    started: Instant,
    /// The settings being edited, while their window is open.
    draft: Option<Settings>,
    problem: Option<&'static str>,
    rejected: bool,
}

impl App {
    /// `demo_at` starts the demo at that second instead of connecting to the game.
    pub fn new(cc: &eframe::CreationContext<'_>, demo_at: Option<f64>) -> Self {
        hud::install_font(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|style| {
            style.visuals.override_text_color = Some(color::TEXT);
            style.visuals.window_fill = color::PANEL;
            style.visuals.panel_fill = color::BACKGROUND;
            style.visuals.window_stroke = egui::Stroke::new(1.0, color::EDGE);
            style.visuals.selection.bg_fill = color::LIT;
            style.visuals.text_edit_bg_color = Some(color::BACKGROUND);
            let widgets = &mut style.visuals.widgets;
            for (widget, fill, line) in [
                (&mut widgets.inactive, color::RAISED, color::LINE),
                (&mut widgets.hovered, color::LIT, color::DATA),
                (&mut widgets.active, color::LIT, color::DATA),
                (&mut widgets.open, color::PANEL, color::LINE),
            ] {
                widget.bg_fill = fill;
                widget.weak_bg_fill = fill;
                widget.bg_stroke = egui::Stroke::new(1.0, line);
            }
            style.spacing.window_margin = egui::Margin::same(16);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.interaction.selectable_labels = false;
            for font in style.text_styles.values_mut() {
                font.size = 17.0;
            }
        });
        let settings = cc.storage.map(Settings::load).unwrap_or_default();
        set_on_top(&cc.egui_ctx, settings.always_on_top);
        let mut app = Self {
            settings,
            source: Source::None,
            alerts: AlertWatch::default(),
            started: Instant::now(),
            draft: None,
            problem: None,
            rejected: false,
        };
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

    fn read(&mut self) -> Result<Reading, Waiting> {
        match &mut self.source {
            Source::None => Err(Waiting::ForSetup),
            Source::Game(link) => link.read(),
            Source::Demo(started) => Ok(demo::reading(started.elapsed().as_secs_f64())),
        }
    }

    fn open_settings(&mut self) {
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
            self.draft = None;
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
            if self.draft.is_some() {
                self.draft = None;
            } else if is_fullscreen(ctx) {
                toggle_fullscreen(ctx);
            }
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(270.0);
        let ctx = ui.ctx().clone();
        if ui.button("Einstellungen (F2)").clicked() {
            self.open_settings();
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
                     speichert keine Spieldaten und sendet nichts ins Internet."
                } else {
                    "Auf diesem System wird die Passphrase nicht gespeichert."
                };
                ui.label(RichText::new(text).size(14.0).color(color::DIM));
            });
        if demo {
            self.source = Source::Demo(Instant::now());
        } else if connect {
            draft.always_on_top = self.settings.always_on_top;
            match draft.checked() {
                Ok(_) => {
                    self.settings = draft;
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
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.keys(&ctx);
        let reading = self.read();
        if matches!(reading, Err(Waiting::Rejected)) && !self.rejected {
            self.rejected = true;
            self.open_settings();
            self.problem = Some("Das Spiel hat die Passphrase abgelehnt. Kopiere sie im Spiel neu.");
        }
        let now = self.started.elapsed().as_secs_f64();
        let current = reading.as_ref().ok().filter(|reading| !reading.stale && !reading.dead);
        let alert = self.alerts.update(current.map(|reading| &reading.frame), now);
        let scene = Scene {
            reading: reading.as_ref().map_err(|waiting| *waiting),
            alert,
            demo: matches!(self.source, Source::Demo(_)),
            covered: self.draft.is_some(),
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
        ctx.request_repaint_after(if reading.is_ok() { FRAME } else { IDLE });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings.save(storage);
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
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
