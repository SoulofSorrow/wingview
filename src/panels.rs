//! The panels of the overview. Each one draws a part of a frame into the space it is given.

use eframe::egui::{Align2, Color32, Rect, pos2, vec2};
use sc_telemetry_proto::v1::{
    ActorCrewRole, ActorFrame, ActorLocomotionState, ActorOperatorMode, Availability, ContractDetails, GameDebugInfo,
    Gauge, QuantumTravelState, VehicleAnnunciator, VehicleComponentDeploymentState, VehicleMasterMode, VehicleState,
    WeaponsFrame,
    countermeasures::CountermeasureType,
    vehicle_annunciator::AnnunciatorState,
    vehicle_door_state::{DoorLockState, DoorOpenState},
};

use crate::{
    alerts::{is_major, is_warning},
    format::{NO_DATA, altitude, decimal, distance, duration, percent, ratio, share, whole},
    hud::{Hud, Weight, color, level_color},
};

/// Heading, speed, height and the mechanical state.
pub fn flight(hud: &Hud, rect: Rect, ship: &VehicleState) {
    let area = hud.panel(rect, "Flug");
    let Some(flight) = &ship.flight else {
        return note(hud, area, "Dieses Fahrzeug liefert keine Flugdaten.");
    };
    let read = flight.instruments.unwrap_or_default();
    let state = flight.state.unwrap_or_default();
    let mut top = area.top();

    let heading = if read.heading.is_finite() { read.heading.rem_euclid(360.0) } else { 0.0 };
    hud.number(pos2(area.left(), top + 22.0), &format!("{:03.0}°", heading.round() % 360.0), 38.0, color::TEXT);
    if let Some(mode) = ship.master_mode {
        let label = match mode.mode() {
            VehicleMasterMode::Navigation => "NAV",
            VehicleMasterMode::Scm => "SCM",
            VehicleMasterMode::Stealth => "TARNUNG",
            VehicleMasterMode::Unspecified => NO_DATA,
        };
        let tone = if mode.spooled { color::DATA } else { color::CAUTION };
        let at = pos2(area.right(), top + 22.0);
        hud.text(at, Align2::RIGHT_CENTER, label, 30.0, Weight::Bold, tone);
    }
    top += 58.0;
    compass(hud, Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), 52.0)), heading);
    top += 72.0;

    // The big number takes what the rest leaves over.
    let rest = 62.0 * 2.0 + 14.0 + 34.0 + 50.0 + 52.0;
    let space = (area.bottom() - top - rest - 26.0).clamp(80.0, 170.0);
    hud.label(pos2(area.left(), top + 9.0), "Tempo", area.width());
    let size = (space - 8.0).min(118.0);
    let middle = top + 20.0 + space / 2.0;
    let end = hud.number(pos2(area.left() - 4.0, middle), &decimal(read.speed.into(), 0), size, color::TEXT);
    hud.text(
        pos2(area.left() + end + 8.0, middle + size * 0.22),
        Align2::LEFT_CENTER,
        "m/s",
        26.0,
        Weight::Normal,
        color::DIM,
    );
    top += space + 26.0;

    let half = area.width() / 2.0;
    let height = |meters: Option<f32>| {
        meters.and_then(altitude).map_or((NO_DATA.to_owned(), ""), |meters| distance(meters.into()))
    };
    let (value, unit) = height(read.altitude);
    hud.reading(pos2(area.left(), top), "Höhe", &value, unit, color::TEXT, half - 8.0);
    let (value, unit) = height(Some(read.radar_altitude));
    hud.reading(pos2(area.left() + half, top), "Über Grund", &value, unit, color::TEXT, half - 8.0);
    top += 72.0;
    let climb = decimal(read.vertical_speed_indicator.into(), 0);
    hud.reading(pos2(area.left(), top), "Steigen", &climb, "m/s", color::TEXT, half - 8.0);
    let g = read.g_meter;
    let current = g.map_or(f32::NAN, |g| g.current);
    let tone = if current.abs() >= 6.0 { color::CAUTION } else { color::TEXT };
    let most = g.map_or_else(|| "G".to_owned(), |g| format!("G  max. {}", decimal(g.max.into(), 1)));
    hud.reading(pos2(area.left() + half, top), "G-Kraft", &decimal(current.into(), 1), &most, tone, half - 8.0);
    top += 72.0;

    let density = format!("{} kg/m³", decimal(read.atmospheric_density.into(), 2));
    hud.pair(area, top + 10.0, "Atmosphäre", &density, color::TEXT);
    top += 32.0;
    let boost = read.boost.unwrap_or_default();
    let tone = if boost.critical { color::DANGER } else { level_color(boost.reserves) };
    let label = if boost.engaged { "Boost aktiv" } else { "Boost" };
    hud.gauge(area, top, label, Some(ratio(boost.reserves)), tone);

    let chips = Rect::from_min_max(pos2(area.left(), area.bottom() - 38.0), area.max);
    let parts = [
        ("Gelandet", Some(as_state(state.is_landed))),
        ("Fahrwerk", state.gear.map(|_| state.gear())),
        ("VTOL", state.vtol.map(|_| state.vtol())),
        ("Licht", Some(as_state(ship.lights_enabled))),
    ];
    for (cell, (label, state)) in grid(chips, parts.len(), 4, 8.0).zip(parts) {
        let moving = matches!(
            state,
            Some(VehicleComponentDeploymentState::Deploying | VehicleComponentDeploymentState::Retracting)
        );
        let on = moving || state == Some(VehicleComponentDeploymentState::Deployed);
        hud.indicator(cell, label, on, state.is_some(), if moving { color::CAUTION } else { color::DATA });
    }
}

fn as_state(on: bool) -> VehicleComponentDeploymentState {
    if on { VehicleComponentDeploymentState::Deployed } else { VehicleComponentDeploymentState::Retracted }
}

fn compass(hud: &Hud, rect: Rect, heading: f32) {
    const SPAN: f32 = 90.0;
    let first = ((heading - SPAN / 2.0) / 5.0).ceil() as i32;
    let last = ((heading + SPAN / 2.0) / 5.0).floor() as i32;
    for mark in first..=last {
        let degrees = mark * 5;
        let offset = (degrees as f32 - heading) / SPAN;
        let x = rect.center().x + offset * rect.width();
        // Marks fade towards the ends, where they appear and vanish.
        let strength = (1.0 - (offset.abs() * 2.0).powi(3)).clamp(0.0, 1.0);
        let long = degrees % 10 == 0;
        let (length, tone) = if long { (17.0, color::DIM) } else { (9.0, color::EDGE) };
        hud.line(pos2(x, rect.bottom() - length), pos2(x, rect.bottom()), 2.0, tone.gamma_multiply(strength));
        if degrees % 30 == 0 {
            let name = match degrees.rem_euclid(360) {
                0 => "N".to_owned(),
                90 => "E".to_owned(),
                180 => "S".to_owned(),
                270 => "W".to_owned(),
                other => format!("{other:03}"),
            };
            let tone = color::DIM.gamma_multiply(strength);
            hud.text(pos2(x, rect.top() + 12.0), Align2::CENTER_CENTER, &name, 18.0, Weight::Medium, tone);
        }
    }
    let (x, y) = (rect.center().x, rect.bottom());
    hud.polygon(&[pos2(x, y - 14.0), pos2(x + 9.0, y + 3.0), pos2(x - 9.0, y + 3.0)], color::DATA);
}

/// Which flight assists work.
pub fn assists(hud: &Hud, rect: Rect, ship: &VehicleState) {
    let area = hud.panel(rect, "Flugassistenz");
    let Some(set) = ship.flight.as_ref().and_then(|flight| flight.settings) else {
        return note(hud, area, "Keine Daten.");
    };
    let night = Some(Availability { enabled: true, active: set.flight_light_amplification });
    let rows = [
        ("Gekoppelt", set.ifcs_coupled),
        ("ESP", set.ifcs_esp),
        ("G-Safe", set.ifcs_g_safe),
        ("Tempomat", set.ifcs_cruise_mode),
        ("Tempolimit", set.ifcs_speed_limiter),
        ("Stabilität", set.ifcs_stability),
        ("Schwerkraft", set.ifcs_gravity_compensation),
        ("Wind", set.ifcs_wind_compensation),
        ("Näherung", set.ifcs_proximity_assist),
        ("Lagehaltung", set.ifcs_command_behaviour),
        ("IFCS-Kern", set.ifcs_core),
        ("Nachtsicht", night),
    ];
    for (cell, (label, state)) in grid(area, rows.len(), 2, 6.0).zip(rows) {
        let state = state.unwrap_or_default();
        hud.indicator(cell, label, state.active, state.enabled, color::DATA);
    }
}

/// Shields, hull, fuel and doors.
pub fn ship(hud: &Hud, rect: Rect, ship: &VehicleState) {
    let area = hud.panel(rect, "Schiff");
    let fuels = 2.0 * 50.0 + 34.0;
    let ring = (area.height() - fuels - 14.0).min(area.width() * 0.56).max(120.0);
    let center = pos2(area.left() + ring / 2.0, area.top() + ring / 2.0);
    shield_ring(hud, center, ring / 2.0 - 10.0, ship);

    let side = Rect::from_min_max(pos2(area.left() + ring + 26.0, area.top()), area.right_bottom());
    let level = ship.shields.as_ref().map(|shields| ratio(shields.level));
    let (value, unit) = level.map_or((NO_DATA.to_owned(), ""), |level| (decimal(f64::from(level) * 100.0, 0), "%"));
    let tone = level.map_or(color::DIM, |level| warned(level_color(level)));
    let gap = ((ring - 62.0 * 2.0 - 13.0) / 3.0).max(4.0);
    hud.reading(side.left_top() + vec2(0.0, gap), "Schilde", &value, unit, tone, side.width());
    let hull = ship.health.map(ratio);
    let (value, unit) = hull.map_or((NO_DATA.to_owned(), ""), |hull| (decimal(f64::from(hull) * 100.0, 0), "%"));
    let tone = hull.map_or(color::DIM, |hull| warned(hull_color(hull)));
    let top = side.top() + gap * 2.0 + 62.0;
    hud.reading(pos2(side.left(), top), "Hülle", &value, unit, tone, side.width());
    let bar = Rect::from_min_size(pos2(side.left(), top + 66.0), vec2(side.width(), 13.0));
    hud.segments(bar, hull.unwrap_or(0.0), hull.map_or(color::LINE, hull_color));

    let mut top = area.bottom() - fuels;
    let read = ship.flight.as_ref().and_then(|flight| flight.instruments);
    for (label, level) in [
        ("Wasserstoff", read.map(|read| ratio(read.hydrogen_fuel))),
        ("Quantum-Treibstoff", read.and_then(|read| read.quantum_fuel).map(ratio)),
    ] {
        hud.gauge(area, top, label, level, level.map_or(color::DATA, level_color));
        top += 50.0;
    }
    let doors = ship.doors.map(|doors| {
        let open = match doors.open_state() {
            DoorOpenState::Opened => "offen",
            DoorOpenState::Closed => "geschlossen",
            DoorOpenState::Unspecified => NO_DATA,
        };
        let lock = match doors.lock_state() {
            DoorLockState::Locked => ", verriegelt",
            DoorLockState::Unlocked => ", entriegelt",
            DoorLockState::Unspecified => "",
        };
        (format!("{open}{lock}"), doors.open_state() == DoorOpenState::Opened)
    });
    let (text, open) = doors.unwrap_or((NO_DATA.to_owned(), false));
    hud.pair(area, area.bottom() - 12.0, "Türen", &text, if open { color::CAUTION } else { color::TEXT });
}

fn hull_color(hull: f32) -> Color32 {
    match hull {
        hull if hull < 0.3 => color::DANGER,
        hull if hull < 0.7 => color::CAUTION,
        _ => color::DATA,
    }
}

fn warned(tone: Color32) -> Color32 {
    if tone == color::DATA { color::TEXT } else { tone }
}

fn shield_ring(hud: &Hud, center: eframe::egui::Pos2, radius: f32, ship: &VehicleState) {
    let faces = ship.shields.as_ref().map_or(&[][..], |shields| &shields.faces);
    // The game sends the faces in the order front, back, left, right.
    let (middles, half): (&[f32], f32) = match faces.len() {
        0 => (&[], 0.0),
        1 => (&[0.0], 180.0),
        2 => (&[0.0, 180.0], 84.0),
        _ => (&[0.0, 180.0, 270.0, 90.0], 39.0),
    };
    if faces.is_empty() {
        hud.ring(center, radius, 3.0, color::LINE);
    }
    for (middle, level) in middles.iter().zip(faces) {
        let level = ratio(*level);
        hud.arc(center, radius, 15.0, middle - half, middle + half, color::LINE);
        hud.arc(center, radius, 15.0, middle - half * level, middle + half * level, level_color(level));
        if faces.len() > 1 {
            let angle = middle.to_radians();
            let place = center + vec2(angle.sin(), -angle.cos()) * (radius - 31.0);
            let text = decimal(f64::from(level) * 100.0, 0);
            hud.text(place, Align2::CENTER_CENTER, &text, 19.0, Weight::Medium, warned(level_color(level)));
        }
    }
    let size = radius * 0.4;
    let tone = ship.health.map_or(color::DIM, |hull| match hull_color(ratio(hull)) {
        color::DATA => color::DIM,
        warning => warning,
    });
    for side in [-1.0, 1.0] {
        hud.polygon(
            &[
                center + vec2(-0.6 * side, -size),
                center + vec2(size * 0.82 * side, size * 0.7),
                center + vec2(size * 0.82 * side, size * 0.5 + size * 0.28),
                center + vec2(-0.6 * side, size * 0.42),
            ],
            tone,
        );
    }
}

/// The warning lamps of the ship.
pub fn warnings(hud: &Hud, rect: Rect, ship: &VehicleState, pulse: f32) {
    let area = hud.panel(rect, "Warnungen");
    let Some(lamps) = ship.annunciators else {
        return note(hud, area, "Keine Daten.");
    };
    let lamps: [(&str, AnnunciatorState); 10] = {
        let VehicleAnnunciator { .. } = lamps;
        [
            ("Rakete", lamps.misl()),
            ("Treffer", lamps.hit()),
            ("Nähe", lamps.prox()),
            ("Schild", lamps.shld()),
            ("Energie", lamps.pwr()),
            ("Waffen", lamps.wpn()),
            ("Antrieb", lamps.thr()),
            ("Kühlung", lamps.cool()),
            ("Quantum", lamps.qdrv()),
            ("Radar", lamps.radr()),
        ]
    };
    for (cell, (label, state)) in grid(area, lamps.len(), 5, 8.0).zip(lamps) {
        let tone = if is_major(state) { color::DANGER } else { color::CAUTION };
        let flashing = matches!(state, AnnunciatorState::MajorFlashing | AnnunciatorState::MinorFlashing);
        let tone = if flashing { color::LINE.lerp_to_gamma(tone, 0.45 + 0.55 * pulse) } else { tone };
        hud.chip(cell, label, is_warning(state), tone);
    }
}

/// Which systems of the ship have power.
pub fn power(hud: &Hud, rect: Rect, ship: &VehicleState) {
    let area = hud.panel(rect, "Energie");
    let Some(power) = ship.power else {
        return note(hud, area, "Keine Daten.");
    };
    let systems = [
        ("Reaktor", power.powerplants),
        ("Triebwerke", power.engines),
        ("Waffen", power.weapons),
        ("Schilde", power.shield_generators),
        ("Emitter", power.shield_emitters),
        ("Kühlung", power.coolers),
        ("Leben", power.life_support),
        ("Schwerkraft", power.gravity_generators),
        ("Sensoren", power.sensors),
    ];
    for (cell, (label, on)) in grid(area, systems.len(), 3, 8.0).zip(systems) {
        hud.indicator(cell, label, on, true, color::DATA);
    }
}

/// The quantum drive and the jump.
pub fn quantum(hud: &Hud, rect: Rect, ship: &VehicleState) {
    let area = hud.panel(rect, "Quantum-Antrieb");
    let Some(travel) = &ship.quantum_travel else {
        return note(hud, area, "Dieses Schiff hat keinen Quantum-Antrieb.");
    };
    let (label, tone) = match travel.state() {
        QuantumTravelState::Off => ("Aus", color::DIM),
        QuantumTravelState::Idle => ("Bereit", color::TEXT),
        QuantumTravelState::Aligning => ("Ausrichten", color::CAUTION),
        QuantumTravelState::Traveling => ("Unterwegs", color::DATA),
        QuantumTravelState::Cooldown => ("Kühlt ab", color::DIM),
        QuantumTravelState::Unspecified => (NO_DATA, color::DIM),
    };
    hud.text(pos2(area.left(), area.top() + 14.0), Align2::LEFT_CENTER, label, 28.0, Weight::Medium, tone);
    let target = travel.destination.as_ref().map_or("Kein Ziel", |place| place.display_name.as_str());
    let tone = if travel.destination.is_some() { color::TEXT } else { color::DIM.gamma_multiply(0.7) };
    hud.pair(area, area.top() + 52.0, "Ziel", target, tone);
    let top = area.top() + 76.0;
    if travel.state() == QuantumTravelState::Traveling {
        let half = area.width() / 2.0;
        let eta = travel.eta_seconds.map_or_else(|| NO_DATA.to_owned(), |eta| duration(eta.into()));
        hud.reading(pos2(area.left(), top + 4.0), "Ankunft in", &eta, "", color::TEXT, half - 8.0);
        let (left, unit) = travel.remaining_distance_m.map_or((NO_DATA.to_owned(), ""), distance);
        hud.reading(pos2(area.left() + half, top + 4.0), "Entfernung", &left, unit, color::TEXT, half - 8.0);
    } else {
        for (row, (label, level)) in
            [("Hochfahren", travel.spool_ratio), ("Kalibrieren", travel.calibration_ratio)].into_iter().enumerate()
        {
            hud.gauge(area, top + row as f32 * 48.0, label, Some(ratio(level)), color::DATA);
        }
    }
}

/// Weapons and countermeasures.
pub fn weapons(hud: &Hud, rect: Rect, weapons: Option<&WeaponsFrame>) {
    const ROW: f32 = 34.0;
    let area = hud.panel(rect, "Waffen");
    let Some(weapons) = weapons else {
        return note(hud, area, "An diesem Platz bedienst du keine Waffen.");
    };
    let ready = weapons.weapons.iter().filter(|weapon| weapon.ready_to_fire).count();
    let group = if weapons.preset_name.is_empty() { "Waffengruppe" } else { &weapons.preset_name };
    let y = area.top() + 14.0;
    hud.fitted(pos2(area.left(), y), Align2::LEFT_CENTER, group, 24.0, Weight::Medium, color::TEXT, area.width() * 0.6);
    let text = format!("{ready} von {} bereit", weapons.weapons.len());
    hud.text(pos2(area.right(), y), Align2::RIGHT_CENTER, &text, 19.0, Weight::Normal, color::DIM);

    let below = area.bottom() - 132.0;
    let space = (((below - area.top() - 40.0) / ROW).floor() as usize).max(1);
    let shown = if weapons.weapons.len() > space { space - 1 } else { weapons.weapons.len() };
    let mut y = area.top() + 40.0 + ROW / 2.0;
    for weapon in weapons.weapons.iter().take(shown) {
        let (tone, state) = match (weapon.is_powered, weapon.ready_to_fire, weapon.contained_in_preset) {
            (false, ..) => (color::DIM.gamma_multiply(0.6), "ohne Strom"),
            (true, true, _) => (color::TEXT, "bereit"),
            (true, false, false) => (color::DIM, "nicht in Gruppe"),
            (true, false, true) => (color::CAUTION, "nicht bereit"),
        };
        let width = area.width() - 160.0;
        hud.fitted(pos2(area.left(), y), Align2::LEFT_CENTER, &weapon.name, 19.0, Weight::Normal, tone, width);
        hud.text(pos2(area.right(), y), Align2::RIGHT_CENTER, state, 17.0, Weight::Normal, tone);
        y += ROW;
    }
    if shown < weapons.weapons.len() {
        let text = format!("und {} weitere", weapons.weapons.len() - shown);
        hud.text(pos2(area.left(), y), Align2::LEFT_CENTER, &text, 18.0, Weight::Normal, color::DIM);
    }

    let charges = |kind: CountermeasureType| {
        let mut pods = weapons.countermeasures.iter().filter(|pod| pod.r#type() == kind).peekable();
        pods.peek()?;
        Some(pods.map(|pod| i64::from(pod.amount)).sum::<i64>())
    };
    let half = area.width() / 2.0;
    let bottom = area.bottom() - 122.0;
    for (column, (label, kind)) in
        [("Täuschkörper", CountermeasureType::Decoy), ("Störkörper", CountermeasureType::Noise)].into_iter().enumerate()
    {
        let amount = charges(kind);
        let tone = if amount == Some(0) { color::DANGER } else { color::TEXT };
        let text = amount.map_or_else(|| NO_DATA.to_owned(), whole);
        hud.reading(pos2(area.left() + half * column as f32, bottom), label, &text, "", tone, half - 8.0);
    }
    let set = weapons.settings.unwrap_or_default();
    let chips = Rect::from_min_max(pos2(area.left(), area.bottom() - 38.0), area.max);
    let settings = [("Gimbals frei", !set.gimbals_locked), ("Versetztes Feuer", set.staggered_fire)];
    for (cell, (label, on)) in grid(chips, 2, 2, 8.0).zip(settings) {
        hud.indicator(cell, label, on, true, color::DATA);
    }
}

/// Health and supplies of the character, and the air around it.
pub fn vitals(hud: &Hud, rect: Rect, actor: &ActorFrame) {
    let area = hud.panel(rect, "Spieler");
    let state = actor.state.clone().unwrap_or_default();
    let read = actor.vitals.unwrap_or_default();
    hud.fitted(
        pos2(area.left(), area.top() + 14.0),
        Align2::LEFT_CENTER,
        if state.player_name.is_empty() { "Pilot" } else { &state.player_name },
        28.0,
        Weight::Medium,
        color::TEXT,
        area.width() * 0.48,
    );
    hud.fitted(
        pos2(area.right(), area.top() + 15.0),
        Align2::RIGHT_CENTER,
        &occupation(actor),
        19.0,
        Weight::Normal,
        color::DIM,
        area.width() * 0.5,
    );
    let around = actor.environment;
    let body = read.body_temperature.map_or(f32::NAN, |gauge| gauge.current);
    let (air, tone) = match around.map(|around| around.breathable_atmosphere) {
        Some(true) => ("atembar", color::TEXT),
        Some(false) => ("nicht atembar", color::CAUTION),
        None => (NO_DATA, color::DIM),
    };
    let radiation = around.map_or(f32::NAN, |around| around.ambient_radiation_rate);
    let outside = around.map_or(f32::NAN, |around| around.external_temperature);
    let mut pairs = vec![
        ("Puls", format!("{} bpm", decimal(read.heart_rate.into(), 0)), color::TEXT),
        ("Körper", format!("{} °C", decimal(body.into(), 1)), color::TEXT),
        ("Außen", format!("{} °C", decimal(outside.into(), 0)), color::TEXT),
        ("Luft", air.to_owned(), tone),
        ("Druck", format!("{} atm", decimal(read.pressure.into(), 2)), color::TEXT),
        ("Schwerkraft", format!("{} G", decimal(read.gravity.into(), 2)), color::TEXT),
        ("Strahlung", decimal(radiation.into(), 1), if radiation > 0.0 { color::CAUTION } else { color::TEXT }),
    ];
    pairs.push(match read.intoxication_level {
        ..=0 => ("Rausch", "nüchtern".to_owned(), color::TEXT),
        1 => ("Rausch", "leicht".to_owned(), color::CAUTION),
        2 => ("Rausch", "berauscht".to_owned(), color::CAUTION),
        _ => ("Rausch", "Überdosis".to_owned(), color::DANGER),
    });

    let body = Rect::from_min_max(pos2(area.left(), area.top() + 42.0), area.max);
    let rows = 4.0 + pairs.len() as f32 / 2.0 * 0.66;
    let row = body.height() / rows;
    let level = |gauge: Option<Gauge>| gauge.and_then(|gauge| share(gauge.current, gauge.max));
    for (index, (label, gauge)) in
        [("Gesundheit", read.health), ("Sauerstoff", read.oxygen), ("Nahrung", read.hunger), ("Wasser", read.thirst)]
            .into_iter()
            .enumerate()
    {
        let level = level(gauge);
        hud.gauge(body, body.top() + index as f32 * row, label, level, level.map_or(color::DATA, level_color));
    }
    let below = Rect::from_min_max(pos2(body.left(), body.top() + 4.0 * row), body.max);
    for (cell, (label, value, tone)) in grid(below, pairs.len(), 2, 22.0).zip(pairs) {
        // `grid` also leaves a gap between the rows; the text may use it.
        hud.pair(cell, cell.center().y, label, &value, tone);
    }
}

fn occupation(actor: &ActorFrame) -> String {
    let Some(state) = &actor.state else { return String::new() };
    let role = match state.locomotion() {
        ActorLocomotionState::OnFoot => return "Zu Fuß".to_owned(),
        ActorLocomotionState::Eva => return "Im All (EVA)".to_owned(),
        ActorLocomotionState::Unspecified => return String::new(),
        ActorLocomotionState::Seated => match state.crew_role() {
            ActorCrewRole::Pilot => "Pilot",
            ActorCrewRole::Gunner => "Schütze",
            ActorCrewRole::Crew => "Crew",
            ActorCrewRole::Unspecified => "Sitzt",
        },
    };
    let mode = match state.operator_mode() {
        ActorOperatorMode::Flight => "Flug",
        ActorOperatorMode::Combat => "Kampf",
        ActorOperatorMode::Turret => "Turm",
        ActorOperatorMode::Missile => "Raketen",
        ActorOperatorMode::Scanning => "Scan",
        ActorOperatorMode::Mining => "Bergbau",
        ActorOperatorMode::QuantumNavigation => "Quantum",
        ActorOperatorMode::Refuel => "Tanken",
        ActorOperatorMode::Salvage => "Bergung",
        ActorOperatorMode::Inactive | ActorOperatorMode::Unspecified => return role.to_owned(),
    };
    format!("{role}, {mode}")
}

/// Where the player is and which law applies there.
pub fn location(hud: &Hud, rect: Rect, actor: &ActorFrame) {
    let area = hud.panel(rect, "Ort");
    let place = actor.state.as_ref().and_then(|state| state.location.as_ref());
    let names: Vec<&str> = place
        .iter()
        .flat_map(|place| &place.hierarchy)
        .map(|name| name.display_name.as_str())
        .filter(|name| !name.is_empty())
        .collect();
    let (here, above) = names.split_last().map_or(("Unbekannt", &[][..]), |(here, above)| (*here, above));
    let top = pos2(area.left(), area.top() + 14.0);
    hud.fitted(top, Align2::LEFT_CENTER, here, 28.0, Weight::Medium, color::TEXT, area.width());
    let path = above.join("  /  ");
    hud.fitted(top + vec2(0.0, 30.0), Align2::LEFT_CENTER, &path, 19.0, Weight::Normal, color::DIM, area.width());
    let law = place.and_then(|place| place.jurisdiction.as_ref()).map_or("keine", |law| law.display_name.as_str());
    hud.pair(area, area.bottom() - 44.0, "Zuständig", law, color::TEXT);
    let (text, tone) = match place.map(|place| place.armistice_zone) {
        Some(true) => ("ja, keine Waffen", color::DATA),
        Some(false) => ("nein", color::TEXT),
        None => (NO_DATA, color::DIM),
    };
    hud.pair(area, area.bottom() - 13.0, "Waffenruhe", text, tone);
}

/// Money and CrimeStat.
pub fn account(hud: &Hud, rect: Rect, actor: &ActorFrame) {
    let area = hud.panel(rect, "Konto und CrimeStat");
    let state = actor.state.clone().unwrap_or_default();
    let y = area.top() + (area.height() / 2.0).min(26.0);
    let end = hud.number(pos2(area.left(), y), &whole(state.uec_balance), 32.0, color::TEXT);
    hud.text(pos2(area.left() + end + 8.0, y + 4.0), Align2::LEFT_CENTER, "aUEC", 18.0, Weight::Normal, color::DIM);
    const MOST: u32 = 5;
    for step in 0..MOST {
        let left = area.right() - (MOST - step) as f32 * 21.0;
        let mark = Rect::from_min_size(pos2(left, y - 13.0), vec2(15.0, 26.0));
        hud.fill(mark, if step < state.crime_stat { color::DANGER } else { color::LINE });
    }
}

/// The contract the player tracks. `now` is the game time in Unix milliseconds.
pub fn contract(hud: &Hud, rect: Rect, contract: Option<&ContractDetails>, now: Option<i64>) {
    let area = hud.panel(rect, "Auftrag");
    let Some(contract) = contract else {
        return note(hud, area, "Du verfolgst gerade keinen Auftrag.");
    };
    let mut top = area.top();
    top += hud.paragraph(pos2(area.left(), top), &contract.title, 24.0, color::TEXT, area.width(), 2) + 2.0;
    if !contract.giver_name.is_empty() {
        top += hud.paragraph(pos2(area.left(), top), &contract.giver_name, 18.0, color::DIM, area.width(), 1);
    }
    let bottom = area.bottom() - if contract.ends_at_unix_ms.is_some() { 74.0 } else { 44.0 };
    if let Some(objective) = &contract.current_objective {
        top += 10.0;
        let rows = ((bottom - top) / 24.0).floor();
        if rows >= 1.0 {
            hud.paragraph(pos2(area.left(), top), &objective.text, 20.0, color::TEXT, area.width(), rows as usize);
        }
    }
    let (done, total) = (contract.objectives_completed, contract.objectives_total);
    if total > 0 {
        let y = bottom + 14.0;
        hud.pair(area, y, "Ziele", &format!("{done} von {total}"), color::TEXT);
        let bar = Rect::from_min_size(pos2(area.left(), y + 16.0), vec2(area.width(), 13.0));
        hud.segments(bar, done as f32 / total as f32, color::DATA);
    }
    if let (Some(end), Some(now)) = (contract.ends_at_unix_ms, now) {
        let left = (end - now) as f64 / 1e3;
        let tone = if left < 300.0 { color::CAUTION } else { color::TEXT };
        hud.pair(area, area.bottom() - 10.0, "Restzeit", &duration(left), tone);
    }
}

/// How computer, connection and game server are doing, on one line.
pub fn tech(hud: &Hud, line: Rect, debug: Option<&GameDebugInfo>) {
    let Some(debug) = debug else {
        let text = "Für Bildrate, Ping und Server im Spiel „Game Telemetry Debug Info“ einschalten";
        let at = line.left_center();
        hud.fitted(at, Align2::LEFT_CENTER, text, 17.0, Weight::Normal, color::DIM.gamma_multiply(0.7), line.width());
        return;
    };
    let tone = |bad: bool| if bad { color::CAUTION } else { color::TEXT };
    let mut parts = vec![("FPS", decimal(debug.fps.into(), 0), tone(debug.fps < 30.0))];
    if let Some(network) = debug.network {
        parts.push(("Ping", format!("{} ms", decimal(network.ping_ms.into(), 0)), tone(network.ping_ms >= 150.0)));
        let loss = network.packet_loss_percent;
        parts.push(("Verlust", format!("{} %", decimal(loss.into(), 1)), tone(loss >= 2.0)));
    }
    if let Some(server) = debug.server {
        parts.push(("Server-FPS", decimal(server.fps.into(), 0), tone(server.fps < 15.0)));
    }
    if let Some(memory) = debug.vram.filter(|memory| memory.budget_mb > 0) {
        let level = memory.used_mb as f32 / memory.budget_mb as f32;
        parts.push(("Grafikspeicher", percent(level), tone(level > 0.95)));
    }
    let shard = debug.shard_name.as_deref().or(debug.shard_id.as_deref()).filter(|name| !name.is_empty());
    if let Some(shard) = shard {
        parts.push(("Shard", shard.to_owned(), color::TEXT));
    }
    let mut x = line.left();
    let y = line.center().y;
    for (label, value, tone) in parts {
        let label = label.to_uppercase();
        x += hud.text(pos2(x, y), Align2::LEFT_CENTER, &label, 15.0, Weight::Medium, color::DIM) + 8.0;
        x += hud.text(pos2(x, y), Align2::LEFT_CENTER, &value, 19.0, Weight::Medium, tone) + 30.0;
    }
}

fn note(hud: &Hud, area: Rect, text: &str) {
    hud.paragraph(area.left_top(), text, 20.0, color::DIM, area.width(), 3);
}

/// Splits `area` into `count` cells, row by row.
fn grid(area: Rect, count: usize, columns: usize, gap: f32) -> impl Iterator<Item = Rect> {
    let rows = count.div_ceil(columns);
    // Wide gaps separate columns of text; rows stay close together.
    let row_gap = gap.min(8.0);
    let size = vec2(
        (area.width() - gap * (columns - 1) as f32) / columns as f32,
        (area.height() - row_gap * (rows - 1) as f32) / rows as f32,
    );
    (0..count).map(move |index| {
        let (row, column) = ((index / columns) as f32, (index % columns) as f32);
        Rect::from_min_size(area.min + vec2(column * (size.x + gap), row * (size.y + row_gap)), size)
    })
}
