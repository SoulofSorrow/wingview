//! Checks that every panel shows the right value, at the right label and in the right color.

mod common;

use common::Screen;
use eframe::egui::{self, Rect, pos2, vec2};
use sc_telemetry_proto::v1::{
    ActorCrewRole, ActorEnvironment, ActorFrame, ActorLocation, ActorLocomotionState, ActorOperatorMode, ActorState,
    ActorVitals, Availability, ContractDetails, ContractObjective, Countermeasures, GameDebugInfo, Gauge, LocationName,
    NetworkStats, QuantumTravelState, ServerPerformance, VehicleAnnunciator,
    VehicleComponentDeploymentState as Deployment, VehicleDoorState, VehicleFlight, VehicleFlightInstruments,
    VehicleFlightSettings, VehicleFlightState, VehicleMasterMode, VehicleMasterModeState, VehiclePowerState,
    VehicleQuantumTravel, VehicleShields, VehicleState, VehicleThrusterBoost, VideoMemory, WeaponState, WeaponsFrame,
    WeaponsSettings,
    countermeasures::CountermeasureType,
    vehicle_annunciator::AnnunciatorState,
    vehicle_door_state::{DoorLockState, DoorOpenState},
};
use wingview::{
    hud::{self, Hud, color},
    panels,
};

/// Paints one panel at its design size.
fn paint(width: f32, height: f32, panel: impl Fn(&Hud, Rect)) -> Screen {
    let window = vec2(1920.0, 1080.0);
    let ctx = egui::Context::default();
    hud::install_font(&ctx);
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), window)), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        let hud = Hud::new(ui.painter(), ui.max_rect(), window.x, window.y);
        panel(&hud, Rect::from_min_size(pos2(40.0, 40.0), vec2(width, height)));
    });
    output.textures_delta.clear();
    Screen::new(&output.shapes)
}

fn flight(flight: VehicleFlight, mode: Option<VehicleMasterModeState>) -> Screen {
    let ship = VehicleState { flight: Some(flight), master_mode: mode, ..Default::default() };
    paint(460.0, 640.0, |hud, rect| panels::flight(hud, rect, &ship))
}

fn instruments(instruments: VehicleFlightInstruments) -> VehicleFlight {
    VehicleFlight { instruments: Some(instruments), ..Default::default() }
}

fn gauge(current: f32, max: f32) -> Option<Gauge> {
    Some(Gauge { current, max })
}

fn place(name: &str) -> LocationName {
    LocationName { id: String::new(), display_name: name.to_owned() }
}

#[test]
fn flight_shows_each_instrument_at_its_label() {
    let screen = flight(
        instruments(VehicleFlightInstruments {
            speed: 1_234.4,
            altitude: Some(12_345.0),
            radar_altitude: 321.0,
            vertical_speed_indicator: -17.0,
            atmospheric_density: 1.25,
            g_meter: gauge(2.5, 7.5),
            boost: Some(VehicleThrusterBoost { engaged: true, reserves: 0.62, ..Default::default() }),
            ..Default::default()
        }),
        None,
    );
    assert_eq!(screen.below("TEMPO").0, "1.234m/s");
    assert_eq!(screen.below("HÖHE").0, "12,3km");
    assert_eq!(screen.below("ÜBER GRUND").0, "321m");
    assert_eq!(screen.below("STEIGEN").0, "-17m/s");
    assert_eq!(screen.below("G-KRAFT"), ("2,5G  max. 7,5".to_owned(), color::TEXT));
    assert_eq!(screen.beside("ATMOSPHÄRE").0, "1,25 kg/m³");
    assert_eq!(screen.beside("BOOST AKTIV"), ("62 %", color::TEXT));
}

#[test]
fn flight_warns_of_high_g_and_low_boost() {
    let boost = |reserves, critical| Some(VehicleThrusterBoost { reserves, critical, ..Default::default() });
    let read = VehicleFlightInstruments { g_meter: gauge(-6.0, 8.0), boost: boost(0.3, false), ..Default::default() };
    let screen = flight(instruments(read), None);
    assert_eq!(screen.below("G-KRAFT").1, color::CAUTION);
    assert_eq!(screen.beside("BOOST"), ("30 %", color::CAUTION));
    let read = VehicleFlightInstruments { boost: boost(0.9, true), ..Default::default() };
    assert_eq!(flight(instruments(read), None).beside("BOOST"), ("90 %", color::DANGER));
}

#[test]
fn flight_shows_no_height_without_ground() {
    let read = VehicleFlightInstruments { radar_altitude: 5e6, ..Default::default() };
    let screen = flight(instruments(read), None);
    assert_eq!(screen.below("HÖHE").0, "–");
    assert_eq!(screen.below("ÜBER GRUND").0, "–");
}

#[test]
fn the_compass_names_the_heading() {
    let at = |heading| flight(instruments(VehicleFlightInstruments { heading, ..Default::default() }), None);
    for (heading, name) in [(359.8, "N"), (90.0, "E"), (180.0, "S"), (-90.0, "W"), (60.0, "060")] {
        let screen = at(heading);
        // The middle of the panel stands for the heading.
        assert!((screen.place(name).x - 270.0).abs() < 2.0, "{heading}: {:?}", screen.place(name));
    }
}

#[test]
fn flight_names_the_master_mode() {
    for (mode, name) in [
        (VehicleMasterMode::Navigation, "NAV"),
        (VehicleMasterMode::Scm, "SCM"),
        (VehicleMasterMode::Stealth, "TARNUNG"),
    ] {
        for (spooled, tone) in [(true, color::DATA), (false, color::CAUTION)] {
            let state = VehicleMasterModeState { mode: mode.into(), spooled };
            assert_eq!(flight(VehicleFlight::default(), Some(state)).color(name), tone);
        }
    }
}

#[test]
fn flight_lights_up_gear_vtol_and_landing() {
    let with = |state| flight(VehicleFlight { state: Some(state), ..Default::default() }, None);
    let lit = |screen: &Screen| ["Gelandet", "Fahrwerk", "VTOL"].map(|label| screen.color(label) == color::TEXT);
    let landed = with(VehicleFlightState { is_landed: true, ..Default::default() });
    assert_eq!(lit(&landed), [true, false, false]);
    for (state, on) in [
        (Deployment::Deployed, true),
        (Deployment::Deploying, true),
        (Deployment::Retracting, true),
        (Deployment::Retracted, false),
    ] {
        let state = Some(state.into());
        assert_eq!(lit(&with(VehicleFlightState { gear: state, ..Default::default() })), [false, on, false]);
        assert_eq!(lit(&with(VehicleFlightState { vtol: state, ..Default::default() })), [false, false, on]);
    }
}

/// A label and what switches it on.
type Switch<T> = (&'static str, fn(&mut T));

/// Checks that each switch lights up its own label and no other one.
fn assert_wiring<T: Default>(labels: &[Switch<T>], screen: impl Fn(T) -> Screen) {
    for (own, switch_on) in labels {
        let mut state = T::default();
        switch_on(&mut state);
        let screen = screen(state);
        for (label, _) in labels {
            assert_eq!(screen.color(label) == color::TEXT, label == own, "{label} while only {own} is on");
        }
    }
}

const ON: Option<Availability> = Some(Availability { enabled: true, active: true });

#[test]
fn each_flight_assist_has_its_own_light() {
    assert_wiring::<VehicleFlightSettings>(
        &[
            ("Gekoppelt", |set| set.ifcs_coupled = ON),
            ("ESP", |set| set.ifcs_esp = ON),
            ("G-Safe", |set| set.ifcs_g_safe = ON),
            ("Tempomat", |set| set.ifcs_cruise_mode = ON),
            ("Tempolimit", |set| set.ifcs_speed_limiter = ON),
            ("Stabilität", |set| set.ifcs_stability = ON),
            ("Schwerkraft", |set| set.ifcs_gravity_compensation = ON),
            ("Wind", |set| set.ifcs_wind_compensation = ON),
            ("Näherung", |set| set.ifcs_proximity_assist = ON),
            ("Lagehaltung", |set| set.ifcs_command_behaviour = ON),
            ("IFCS-Kern", |set| set.ifcs_core = ON),
            ("Nachtsicht", |set| set.flight_light_amplification = true),
        ],
        |settings| {
            let flight = Some(VehicleFlight { settings: Some(settings), ..Default::default() });
            let ship = VehicleState { flight, ..Default::default() };
            paint(460.0, 330.0, |hud, rect| panels::assists(hud, rect, &ship))
        },
    );
}

#[test]
fn each_system_has_its_own_power_light() {
    assert_wiring::<VehiclePowerState>(
        &[
            ("Reaktor", |power| power.powerplants = true),
            ("Triebwerke", |power| power.engines = true),
            ("Waffen", |power| power.weapons = true),
            ("Schilde", |power| power.shield_generators = true),
            ("Emitter", |power| power.shield_emitters = true),
            ("Kühlung", |power| power.coolers = true),
            ("Leben", |power| power.life_support = true),
            ("Schwerkraft", |power| power.gravity_generators = true),
            ("Sensoren", |power| power.sensors = true),
        ],
        |power| {
            let ship = VehicleState { power: Some(power), ..Default::default() };
            paint(500.0, 230.0, |hud, rect| panels::power(hud, rect, &ship))
        },
    );
}

#[test]
fn each_warning_has_its_own_lamp() {
    assert_wiring::<VehicleAnnunciator>(
        &[
            ("RAKETE", |lamps| lamps.set_misl(AnnunciatorState::MajorOn)),
            ("TREFFER", |lamps| lamps.set_hit(AnnunciatorState::MajorFlashing)),
            ("NÄHE", |lamps| lamps.set_prox(AnnunciatorState::MinorOn)),
            ("SCHILD", |lamps| lamps.set_shld(AnnunciatorState::MinorFlashing)),
            ("ENERGIE", |lamps| lamps.set_pwr(AnnunciatorState::MajorOn)),
            ("WAFFEN", |lamps| lamps.set_wpn(AnnunciatorState::MajorOn)),
            ("ANTRIEB", |lamps| lamps.set_thr(AnnunciatorState::MajorOn)),
            ("KÜHLUNG", |lamps| lamps.set_cool(AnnunciatorState::MajorOn)),
            ("QUANTUM", |lamps| lamps.set_qdrv(AnnunciatorState::MajorOn)),
            ("RADAR", |lamps| lamps.set_radr(AnnunciatorState::MajorOn)),
        ],
        |lamps| {
            let ship = VehicleState { annunciators: Some(lamps), ..Default::default() };
            paint(500.0, 210.0, |hud, rect| panels::warnings(hud, rect, &ship, 1.0))
        },
    );
}

fn ship(state: VehicleState) -> Screen {
    paint(500.0, 520.0, |hud, rect| panels::ship(hud, rect, &state))
}

#[test]
fn ship_shows_shields_hull_and_fuel() {
    let read = VehicleFlightInstruments { hydrogen_fuel: 0.34, quantum_fuel: Some(0.88), ..Default::default() };
    let screen = ship(VehicleState {
        shields: Some(VehicleShields { level: 0.56, faces: Vec::new() }),
        health: Some(0.69),
        flight: Some(instruments(read)),
        ..Default::default()
    });
    assert_eq!(screen.below("SCHILDE"), ("56%".to_owned(), color::TEXT));
    assert_eq!(screen.below("HÜLLE"), ("69%".to_owned(), color::CAUTION));
    assert_eq!(screen.beside("WASSERSTOFF"), ("34 %", color::CAUTION));
    assert_eq!(screen.beside("QUANTUM-TREIBSTOFF"), ("88 %", color::TEXT));
}

#[test]
fn ship_turns_red_when_it_is_nearly_lost() {
    let shields = Some(VehicleShields { level: 0.1, faces: Vec::new() });
    let screen = ship(VehicleState { shields, health: Some(0.2), ..Default::default() });
    assert_eq!(screen.below("SCHILDE").1, color::DANGER);
    assert_eq!(screen.below("HÜLLE").1, color::DANGER);
}

#[test]
fn ship_shows_a_dash_for_what_it_does_not_have() {
    let screen = ship(VehicleState::default());
    assert_eq!(screen.below("SCHILDE").0, "–");
    assert_eq!(screen.below("HÜLLE").0, "–");
    assert_eq!(screen.beside("QUANTUM-TREIBSTOFF").0, "–");
    assert_eq!(screen.beside("TÜREN").0, "–");
}

#[test]
fn the_shield_faces_stand_front_back_left_right() {
    let screen = ship(VehicleState {
        shields: Some(VehicleShields { level: 0.99, faces: vec![0.81, 0.72, 0.63, 0.54] }),
        ..Default::default()
    });
    let [front, back, left, right] = ["81", "72", "63", "54"].map(|level| screen.place(level));
    assert!(front.y < left.y && left.y < back.y);
    assert!(left.x < front.x && front.x < right.x);
    assert!((left.y - right.y).abs() < 1.0 && (front.x - back.x).abs() < 1.0);
}

#[test]
fn ship_tells_whether_the_doors_are_open() {
    for (open, lock, text, tone) in [
        (DoorOpenState::Opened, DoorLockState::Unlocked, "offen, entriegelt", color::CAUTION),
        (DoorOpenState::Closed, DoorLockState::Locked, "geschlossen, verriegelt", color::TEXT),
        (DoorOpenState::Closed, DoorLockState::Unspecified, "geschlossen", color::TEXT),
    ] {
        let mut doors = VehicleDoorState::default();
        doors.set_open_state(open);
        doors.set_lock_state(lock);
        assert_eq!(ship(VehicleState { doors: Some(doors), ..Default::default() }).beside("TÜREN"), (text, tone));
    }
}

fn quantum(travel: VehicleQuantumTravel) -> Screen {
    let ship = VehicleState { quantum_travel: Some(travel), ..Default::default() };
    paint(450.0, 270.0, |hud, rect| panels::quantum(hud, rect, &ship))
}

#[test]
fn quantum_names_every_state() {
    for (state, name) in [
        (QuantumTravelState::Off, "Aus"),
        (QuantumTravelState::Idle, "Bereit"),
        (QuantumTravelState::Aligning, "Ausrichten"),
        (QuantumTravelState::Traveling, "Unterwegs"),
        (QuantumTravelState::Cooldown, "Kühlt ab"),
    ] {
        let screen = quantum(VehicleQuantumTravel { state: state.into(), ..Default::default() });
        assert!(screen.shows(name), "{name}");
        assert_eq!(screen.beside("ZIEL").0, "Kein Ziel");
    }
}

#[test]
fn quantum_shows_the_preparation_and_then_the_jump() {
    let mut travel = VehicleQuantumTravel {
        spool_ratio: 0.4,
        calibration_ratio: 0.7,
        destination: Some(place("Hafen")),
        eta_seconds: Some(83.0),
        remaining_distance_m: Some(2.5e9),
        ..Default::default()
    };
    travel.set_state(QuantumTravelState::Aligning);
    let screen = quantum(travel.clone());
    assert_eq!(screen.beside("ZIEL").0, "Hafen");
    assert_eq!(screen.beside("HOCHFAHREN").0, "40 %");
    assert_eq!(screen.beside("KALIBRIEREN").0, "70 %");
    travel.set_state(QuantumTravelState::Traveling);
    let screen = quantum(travel);
    assert_eq!(screen.below("ANKUNFT IN").0, "1:23");
    assert_eq!(screen.below("ENTFERNUNG").0, "2,50Mio. km");
}

fn weapon(name: &str, is_powered: bool, ready_to_fire: bool, contained_in_preset: bool) -> WeaponState {
    WeaponState { name: name.to_owned(), is_powered, ready_to_fire, contained_in_preset }
}

fn weapons(weapons: WeaponsFrame) -> Screen {
    paint(450.0, 400.0, |hud, rect| panels::weapons(hud, rect, Some(&weapons)))
}

#[test]
fn weapons_shows_the_state_of_each_weapon() {
    let screen = weapons(WeaponsFrame {
        preset_name: "Alle".to_owned(),
        weapons: vec![
            weapon("A", true, true, true),
            weapon("B", false, false, true),
            weapon("C", true, false, false),
            weapon("D", true, false, true),
        ],
        ..Default::default()
    });
    assert_eq!(screen.beside("Alle").0, "1 von 4 bereit");
    assert_eq!(screen.beside("A"), ("bereit", color::TEXT));
    assert_eq!(screen.beside("B").0, "ohne Strom");
    assert_eq!(screen.beside("C"), ("nicht in Gruppe", color::DIM));
    assert_eq!(screen.beside("D"), ("nicht bereit", color::CAUTION));
}

#[test]
fn weapons_counts_those_that_do_not_fit() {
    let all: Vec<_> = (1..=20).map(|number| weapon(&format!("Waffe {number}"), true, true, true)).collect();
    let screen = weapons(WeaponsFrame { weapons: all, ..Default::default() });
    let shown = (1..=20).filter(|number| screen.shows(&format!("Waffe {number}"))).count();
    assert!(shown > 0 && shown < 20);
    assert!(screen.shows(&format!("und {} weitere", 20 - shown)));
}

#[test]
fn weapons_adds_up_the_countermeasures_of_a_kind() {
    let pod = |kind: CountermeasureType, amount| Countermeasures { r#type: kind.into(), amount };
    let screen = weapons(WeaponsFrame {
        countermeasures: vec![
            pod(CountermeasureType::Decoy, 20),
            pod(CountermeasureType::Noise, 0),
            pod(CountermeasureType::Decoy, 4),
        ],
        ..Default::default()
    });
    assert_eq!(screen.below("TÄUSCHKÖRPER"), ("24".to_owned(), color::TEXT));
    assert_eq!(screen.below("STÖRKÖRPER"), ("0".to_owned(), color::DANGER));
    assert_eq!(weapons(WeaponsFrame::default()).below("STÖRKÖRPER").0, "–");
}

#[test]
fn weapons_shows_gimbals_and_staggered_fire() {
    for (gimbals_locked, staggered_fire) in [(true, true), (false, false)] {
        let settings = Some(WeaponsSettings { gimbals_locked, staggered_fire, ..Default::default() });
        let screen = weapons(WeaponsFrame { settings, ..Default::default() });
        assert_eq!(screen.color("Gimbals frei") == color::TEXT, !gimbals_locked);
        assert_eq!(screen.color("Versetztes Feuer") == color::TEXT, staggered_fire);
    }
}

fn vitals(actor: ActorFrame) -> Screen {
    paint(460.0, 580.0, |hud, rect| panels::vitals(hud, rect, &actor))
}

#[test]
fn vitals_shows_each_value_at_its_label() {
    let screen = vitals(ActorFrame {
        state: Some(ActorState { player_name: "Test".to_owned(), ..Default::default() }),
        vitals: Some(ActorVitals {
            health: gauge(45.0, 50.0),
            oxygen: gauge(80.0, 100.0),
            hunger: gauge(30.0, 100.0),
            thirst: gauge(10.0, 100.0),
            body_temperature: gauge(36.6, 42.0),
            heart_rate: 91.0,
            gravity: 0.5,
            pressure: 1.25,
            intoxication_level: 0,
        }),
        environment: Some(ActorEnvironment {
            external_temperature: -40.0,
            ambient_radiation_rate: 3.5,
            breathable_atmosphere: false,
        }),
    });
    assert!(screen.shows("Test"));
    for (label, value, tone) in [
        ("GESUNDHEIT", "90 %", color::TEXT),
        ("SAUERSTOFF", "80 %", color::TEXT),
        ("NAHRUNG", "30 %", color::CAUTION),
        ("WASSER", "10 %", color::DANGER),
        ("PULS", "91 bpm", color::TEXT),
        ("KÖRPER", "36,6 °C", color::TEXT),
        ("AUSSEN", "-40 °C", color::TEXT),
        ("LUFT", "nicht atembar", color::CAUTION),
        ("DRUCK", "1,25 atm", color::TEXT),
        ("SCHWERKRAFT", "0,50 G", color::TEXT),
        ("STRAHLUNG", "3,5", color::CAUTION),
        ("RAUSCH", "nüchtern", color::TEXT),
    ] {
        assert_eq!(screen.beside(label), (value, tone), "{label}");
    }
}

#[test]
fn vitals_names_the_level_of_intoxication() {
    for (intoxication_level, name) in [(1, "leicht"), (2, "berauscht"), (3, "Überdosis")] {
        let vitals_now = Some(ActorVitals { intoxication_level, ..Default::default() });
        assert_eq!(vitals(ActorFrame { vitals: vitals_now, ..Default::default() }).beside("RAUSCH").0, name);
    }
}

#[test]
fn vitals_tells_what_the_player_does() {
    use ActorCrewRole as Role;
    use ActorLocomotionState::{Eva, OnFoot, Seated};
    use ActorOperatorMode as Mode;
    for (locomotion, role, mode, text) in [
        (OnFoot, Role::Pilot, Mode::Flight, "Zu Fuß"),
        (Eva, Role::Unspecified, Mode::Unspecified, "Im All (EVA)"),
        (Seated, Role::Pilot, Mode::Flight, "Pilot, Flug"),
        (Seated, Role::Pilot, Mode::Combat, "Pilot, Kampf"),
        (Seated, Role::Gunner, Mode::Turret, "Schütze, Turm"),
        (Seated, Role::Pilot, Mode::Missile, "Pilot, Raketen"),
        (Seated, Role::Crew, Mode::Scanning, "Crew, Scan"),
        (Seated, Role::Pilot, Mode::Mining, "Pilot, Bergbau"),
        (Seated, Role::Pilot, Mode::QuantumNavigation, "Pilot, Quantum"),
        (Seated, Role::Pilot, Mode::Refuel, "Pilot, Tanken"),
        (Seated, Role::Pilot, Mode::Salvage, "Pilot, Bergung"),
        (Seated, Role::Crew, Mode::Inactive, "Crew"),
        (Seated, Role::Unspecified, Mode::Unspecified, "Sitzt"),
    ] {
        let mut state = ActorState { player_name: "Test".to_owned(), ..Default::default() };
        state.set_locomotion(locomotion);
        state.set_crew_role(role);
        state.set_operator_mode(mode);
        assert!(vitals(ActorFrame { state: Some(state), ..Default::default() }).shows(text), "{text}");
    }
}

#[test]
fn location_shows_place_law_and_armistice() {
    let with = |location| {
        let actor = ActorFrame { state: Some(ActorState { location, ..Default::default() }), ..Default::default() };
        paint(460.0, 260.0, |hud, rect| panels::location(hud, rect, &actor))
    };
    let mut location = ActorLocation {
        hierarchy: vec![place("System"), place(""), place("Planet"), place("Hafen")],
        jurisdiction: Some(place("Behörde")),
        armistice_zone: true,
    };
    let screen = with(Some(location.clone()));
    assert!(screen.shows("Hafen") && screen.shows("System  /  Planet"));
    assert_eq!(screen.beside("ZUSTÄNDIG").0, "Behörde");
    assert_eq!(screen.beside("WAFFENRUHE").0, "ja, keine Waffen");
    location.armistice_zone = false;
    assert_eq!(with(Some(location)).beside("WAFFENRUHE").0, "nein");
    let screen = with(None);
    assert!(screen.shows("Unbekannt"));
    assert_eq!(screen.beside("WAFFENRUHE").0, "–");
}

#[test]
fn account_shows_the_money() {
    let state = Some(ActorState { uec_balance: 1_284_350, ..Default::default() });
    let actor = ActorFrame { state, ..Default::default() };
    let screen = paint(460.0, 140.0, |hud, rect| panels::account(hud, rect, &actor));
    assert_eq!(screen.below("KONTO UND CRIMESTAT").0, "1.284.350aUEC");
}

#[test]
fn contract_shows_objective_progress_and_time_left() {
    let details = ContractDetails {
        title: "Fracht".to_owned(),
        giver_name: "Spedition".to_owned(),
        current_objective: Some(ContractObjective { text: "Kisten abholen".to_owned() }),
        objectives_completed: 1,
        objectives_total: 3,
        ends_at_unix_ms: Some(1_000_000),
        ..Default::default()
    };
    let at = |now| paint(460.0, 320.0, |hud, rect| panels::contract(hud, rect, Some(&details), now));
    let screen = at(Some(400_000));
    assert!(screen.shows("Fracht") && screen.shows("Spedition") && screen.shows("Kisten abholen"));
    assert_eq!(screen.beside("ZIELE").0, "1 von 3");
    assert_eq!(screen.beside("RESTZEIT"), ("10:00", color::TEXT));
    assert_eq!(at(Some(800_000)).beside("RESTZEIT"), ("3:20", color::CAUTION));
    assert!(!at(None).shows("RESTZEIT"));
}

#[test]
fn tech_shows_each_value_and_marks_bad_ones() {
    let line = |debug: &GameDebugInfo| {
        let debug = debug.clone();
        paint(1_500.0, 44.0, move |hud, rect| panels::tech(hud, rect, Some(&debug)))
    };
    let network =
        |ping_ms, packet_loss_percent| Some(NetworkStats { ping_ms, packet_loss_percent, ..Default::default() });
    let server = |fps| Some(ServerPerformance { fps, ..Default::default() });
    let mut debug = GameDebugInfo {
        fps: 75.0,
        network: network(42.0, 0.5),
        server: server(28.0),
        vram: Some(VideoMemory { used_mb: 600, budget_mb: 1_000 }),
        shard_id: Some("id".to_owned()),
        shard_name: Some("Name".to_owned()),
        ..Default::default()
    };
    let screen = line(&debug);
    for (label, value) in [
        ("FPS", "75"),
        ("PING", "42 ms"),
        ("VERLUST", "0,5 %"),
        ("SERVER-FPS", "28"),
        ("GRAFIKSPEICHER", "60 %"),
        ("SHARD", "Name"),
    ] {
        assert_eq!(screen.beside(label), (value, color::TEXT), "{label}");
    }
    debug.fps = 20.0;
    debug.network = network(200.0, 5.0);
    debug.server = server(9.0);
    debug.vram = Some(VideoMemory { used_mb: 990, budget_mb: 1_000 });
    debug.shard_name = None;
    let screen = line(&debug);
    for label in ["FPS", "PING", "VERLUST", "SERVER-FPS", "GRAFIKSPEICHER"] {
        assert_eq!(screen.beside(label).1, color::CAUTION, "{label}");
    }
    assert_eq!(screen.beside("SHARD").0, "id");
}
