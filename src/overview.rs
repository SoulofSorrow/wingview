//! Puts the panels together: ship and player at a glance.

use eframe::egui::{Align2, Color32, Painter, Rect, pos2, vec2};
use sc_telemetry_proto::v1::{ActorFrame, GameState};

use crate::{
    alerts::Alert,
    format::clock,
    hud::{Hud, Weight, color},
    link::{Reading, Waiting},
    panels,
};

/// The design is made for this size and scaled to the window.
const LONG: f32 = 1920.0;
const SHORT: f32 = 1080.0;
const SMALLEST: f32 = 64.0;
const MARGIN: f32 = 20.0;
const GAP: f32 = 14.0;
const HEADER: f32 = 70.0;
const FOOTER: f32 = 44.0;
/// On foot there is less to show, so it is shown larger.
const ON_FOOT_ZOOM: f32 = 1.45;

/// Everything the overview depends on.
pub struct Scene<'a> {
    /// The values, or why there are none.
    pub reading: Result<&'a Reading, Waiting>,
    /// The most urgent alert.
    pub alert: Option<Alert>,
    /// Whether the values are invented.
    pub demo: bool,
    /// Whether a window covers the middle, where a message would stand.
    pub covered: bool,
    /// Swings between 0 and 1 for everything that blinks.
    pub pulse: f32,
}

/// Draws the whole window.
pub fn draw(painter: &Painter, window: Rect, scene: &Scene) {
    // A minimized window has no size worth drawing for.
    if window.width() < SMALLEST || window.height() < SMALLEST {
        return;
    }
    let hud = Hud::new(painter, window, LONG, SHORT);
    hud.backdrop();
    let content =
        Rect::from_min_max(pos2(MARGIN, HEADER + GAP), pos2(hud.area.right() - MARGIN, hud.area.bottom() - FOOTER));
    header(&hud, scene);
    let reading = match scene.reading {
        Ok(reading) => reading,
        Err(_) if scene.covered => return,
        Err(waiting) => {
            let (title, text) = explain(waiting);
            return message(&hud, title, text);
        }
    };
    let frame = &reading.frame;
    let debug = frame.game.as_ref().and_then(|game| game.debug.as_ref());
    let line =
        Rect::from_min_max(pos2(MARGIN + 4.0, content.bottom()), pos2(content.right() - 270.0, hud.area.bottom()));
    panels::tech(&hud, line, debug);
    let hint = pos2(content.right() - 4.0, line.center().y);
    hud.text(hint, Align2::RIGHT_CENTER, "Rechtsklick öffnet das Menü", 16.0, Weight::Normal, color::EDGE);

    let ship = frame.vehicle.as_ref().and_then(|vehicle| vehicle.state.as_ref());
    if ship.is_none() && frame.actor.is_none() {
        let (title, text) = match frame.game.as_ref().map(|game| game.state()) {
            Some(GameState::Loading) => ("Das Spiel lädt", "Gleich erscheinen hier Schiff und Spieler."),
            _ => ("Verbunden", "Sobald du im Universum bist, erscheinen hier Schiff und Spieler."),
        };
        return message(&hud, title, text);
    }

    let nobody = ActorFrame::default();
    let actor = frame.actor.as_ref().unwrap_or(&nobody);
    let contract = reading.contract.as_deref();
    let now = frame.header.map(|header| header.game_time_unix_ms).filter(|time| *time > 0);
    if let Some(ship) = ship {
        let [flight, status, systems, player] = quarters(content, hud.is_lying());
        let [top, bottom] = stack(flight, [0.655, 0.345]);
        panels::flight(&hud, top, ship);
        panels::assists(&hud, bottom, ship);
        let [top, middle, bottom] = stack(status, [0.54, 0.22, 0.24]);
        panels::ship(&hud, top, ship);
        panels::warnings(&hud, middle, ship, scene.pulse);
        panels::power(&hud, bottom, ship);
        let [top, middle, bottom] =
            stack(systems, if hud.is_lying() { [0.28, 0.42, 0.3] } else { [0.265, 0.475, 0.26] });
        panels::quantum(&hud, top, ship);
        panels::weapons(&hud, middle, frame.weapons.as_ref());
        panels::contract(&hud, bottom, contract, now);
        let [top, middle, bottom] = stack(player, [0.59, 0.265, 0.145]);
        panels::vitals(&hud, top, actor);
        panels::location(&hud, middle, actor);
        panels::account(&hud, bottom, actor);
    } else {
        // On foot the player gets the whole surface.
        let lying = hud.is_lying();
        let hud = hud.zoomed(ON_FOOT_ZOOM);
        let content = content / ON_FOOT_ZOOM;
        let [left, right] = halves(content, lying);
        panels::vitals(&hud, left, actor);
        let [location, account, task] = stack(right, [0.31, 0.2, 0.49]);
        panels::location(&hud, location, actor);
        panels::account(&hud, account, actor);
        panels::contract(&hud, task, contract, now);
    }

    if reading.stale {
        hud.fill(hud.area, color::BACKGROUND.gamma_multiply(0.55));
        banner(&hud, "Werte veraltet: Das Spiel sendet nichts Neues", color::CAUTION, 1.0);
    } else if reading.dead {
        hud.fill(hud.area, color::DANGER.gamma_multiply(0.14));
        banner(&hud, "Du bist gestorben", color::DANGER, 1.0);
    } else if let Some(alert) = scene.alert {
        let tone = if alert.is_danger() { color::DANGER } else { color::DATA };
        banner(&hud, alert.label(), tone, 0.4 + 0.6 * scene.pulse);
    }
}

fn header(hud: &Hud, scene: &Scene) {
    let middle = HEADER / 2.0;
    hud.fill(Rect::from_min_size(hud.area.min, vec2(hud.area.width(), HEADER)), color::PANEL.gamma_multiply(0.8));
    hud.line(pos2(0.0, HEADER), pos2(hud.area.right(), HEADER), 2.0, color::DATA.gamma_multiply(0.7));
    let left = MARGIN + 4.0;
    let frame = scene.reading.as_ref().ok().map(|reading| &reading.frame);
    let ship = frame.and_then(|frame| frame.vehicle.as_ref()?.state.as_ref());
    let name = match ship {
        Some(ship) if ship.name.is_empty() => &ship.class_name,
        Some(ship) => &ship.name,
        None => "WingView",
    };
    let width = hud.text(pos2(left, middle), Align2::LEFT_CENTER, name, 34.0, Weight::Bold, color::TEXT);
    let maker = ship.map_or("Inoffizielle Anzeige für Star Citizen", |ship| ship.manufacturer.as_str());
    let at = pos2(left + width + 18.0, middle + 4.0);
    let space = hud.area.width() - at.x - 420.0;
    if space > 60.0 {
        hud.fitted(at, Align2::LEFT_CENTER, maker, 20.0, Weight::Normal, color::DIM, space);
    }

    let (status, tone) = match scene.reading {
        _ if scene.demo => ("Demo", color::CAUTION),
        Ok(reading) if reading.stale => ("Veraltet", color::CAUTION),
        Ok(_) | Err(Waiting::ForData) => ("Verbunden", color::DATA),
        Err(_) => ("Offline", color::DIM),
    };
    let mut x = hud.area.right() - MARGIN - 4.0;
    let universe = frame.and_then(|frame| frame.game.as_ref()?.debug.as_ref()).map(|debug| debug.universe_time_unix_ms);
    if let Some(time) = universe.filter(|time| *time > 0) {
        x -= hud.text(pos2(x, middle), Align2::RIGHT_CENTER, &clock(time), 30.0, Weight::Medium, color::TEXT) + 10.0;
        x -=
            hud.text(pos2(x, middle + 3.0), Align2::RIGHT_CENTER, "SPIELZEIT", 15.0, Weight::Medium, color::DIM) + 34.0;
    }
    x -= hud.text(pos2(x, middle), Align2::RIGHT_CENTER, &status.to_uppercase(), 20.0, Weight::Medium, tone) + 14.0;
    hud.polygon(&[pos2(x, middle - 7.0), pos2(x + 7.0, middle), pos2(x, middle + 7.0), pos2(x - 7.0, middle)], tone);
}

/// Four columns side by side, or two by two on an upright screen.
fn quarters(area: Rect, lying: bool) -> [Rect; 4] {
    if lying {
        let [first, second, third, fourth] = row(area, [0.245, 0.27, 0.24, 0.245]);
        return [first, second, third, fourth];
    }
    let [top, bottom] = stack(area, [0.5, 0.5]);
    let [first, second] = row(top, [0.5, 0.5]);
    let [third, fourth] = row(bottom, [0.5, 0.5]);
    [first, second, third, fourth]
}

fn halves(area: Rect, lying: bool) -> [Rect; 2] {
    if lying { row(area, [0.5, 0.5]) } else { stack(area, [0.45, 0.55]) }
}

fn stack<const N: usize>(area: Rect, shares: [f32; N]) -> [Rect; N] {
    let space = area.height() - GAP * (N - 1) as f32;
    let mut top = area.top();
    shares.map(|share| {
        let rect = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), space * share));
        top = rect.bottom() + GAP;
        rect
    })
}

fn row<const N: usize>(area: Rect, shares: [f32; N]) -> [Rect; N] {
    let space = area.width() - GAP * (N - 1) as f32;
    let mut left = area.left();
    shares.map(|share| {
        let rect = Rect::from_min_size(pos2(left, area.top()), vec2(space * share, area.height()));
        left = rect.right() + GAP;
        rect
    })
}

fn explain(waiting: Waiting) -> (&'static str, &'static str) {
    match waiting {
        Waiting::ForSetup => (
            "Noch nicht eingerichtet",
            "Drücke F2 und trage die Passphrase aus dem Spiel ein. Oder sieh dir über das Menü zuerst die Demo an.",
        ),
        Waiting::ForGame => (
            "Warte auf das Spiel",
            "Starte Star Citizen. Ist es schon offen, stelle unter Options, Comms, FOIP, VR & Head Tracking die \
             Einstellung Game Telemetry auf Yes. Die Anzeige verbindet sich dann von selbst.",
        ),
        Waiting::ForPassphrase => (
            "Das Spiel hat noch keine Passphrase",
            "Schalte im Spiel Game Telemetry aus und wieder ein. Das Spiel erzeugt dann eine Passphrase.",
        ),
        Waiting::Rejected => (
            "Das Spiel hat die Passphrase abgelehnt",
            "Klicke im Spiel auf Game Telemetry Passphrase, um sie zu kopieren, und füge sie hier mit F2 ein.",
        ),
        Waiting::ForData => ("Verbunden", "Warte auf die ersten Werte."),
        Waiting::Trouble => (
            "Unerwartete Antwort",
            "Unter dieser Adresse antwortet etwas anderes als das Spiel, oder eine Spielversion, die diese Anzeige \
             noch nicht kennt.",
        ),
    }
}

fn message(hud: &Hud, title: &str, text: &str) {
    let width = 820.0;
    let center = hud.area.center();
    let area = Rect::from_center_size(center, vec2(width, 230.0));
    let inner = hud.panel(area, title);
    hud.paragraph(inner.left_top() + vec2(0.0, 6.0), text, 23.0, color::TEXT, inner.width(), 4);
    let hint = pos2(inner.left(), inner.bottom() - 8.0);
    let text = "F2 Einstellungen    F11 Vollbild    Rechtsklick Menü";
    hud.text(hint, Align2::LEFT_CENTER, text, 18.0, Weight::Normal, color::DIM);
}

/// A glowing frame around the screen and the reason in the header.
fn banner(hud: &Hud, text: &str, tone: Color32, strength: f32) {
    const EDGE: f32 = 8.0;
    let glow = tone.gamma_multiply(strength);
    let area = hud.area;
    hud.fill(Rect::from_min_size(area.min, vec2(area.width(), EDGE)), glow);
    hud.fill(Rect::from_min_size(area.min, vec2(EDGE, area.height())), glow);
    hud.fill(Rect::from_min_max(pos2(area.left(), area.bottom() - EDGE), area.max), glow);
    hud.fill(Rect::from_min_max(pos2(area.right() - EDGE, area.top()), area.max), glow);
    let size = vec2(area.width().min(1_160.0) * 0.5, HEADER - 12.0);
    let field = Rect::from_center_size(pos2(area.center().x, HEADER / 2.0 + 6.0), size);
    let fill = color::BACKGROUND.lerp_to_gamma(tone, 0.35);
    hud.cut_rect(field, 14.0, fill, fill, tone);
    let text = text.to_uppercase();
    let center = field.center();
    hud.fitted(center, Align2::CENTER_CENTER, &text, 28.0, Weight::Bold, color::TEXT, size.x - 40.0);
}
