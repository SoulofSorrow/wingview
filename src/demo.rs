//! An invented flight, so that the display can be tried without the game.

use std::sync::Arc;

use sc_telemetry_proto::v1::{
    ActorCrewRole, ActorEnvironment, ActorFrame, ActorLocation, ActorLocomotionState, ActorOperatorMode, ActorState,
    ActorVitals, Availability, ContractDetails, ContractObjective, Countermeasures, FrameHeader, GameDebugInfo,
    GameFrame, GameState, Gauge, LocationName, NetworkStats, QuantumTravelState, ServerPerformance,
    TelemetryStreamResponse, VehicleAnnunciator, VehicleComponentDeploymentState, VehicleDoorState, VehicleFlight,
    VehicleFlightInstruments, VehicleFlightSettings, VehicleFlightState, VehicleFrame, VehicleMasterMode,
    VehicleMasterModeState, VehiclePowerState, VehicleQuantumTravel, VehicleShields, VehicleState,
    VehicleThrusterBoost, VehicleType, VideoMemory, WeaponState, WeaponsFrame, WeaponsSettings,
    countermeasures::CountermeasureType,
    vehicle_annunciator::AnnunciatorState,
    vehicle_door_state::{DoorLockState, DoorOpenState},
};

use crate::link::Reading;

/// Length of the flight in seconds. Then it starts again.
pub const LENGTH: f64 = 120.0;

const COMBAT: f64 = 35.0;
const ALIGN: f64 = 55.0;
const JUMP: f64 = 62.0;
const COOLDOWN: f64 = 84.0;
const ON_FOOT: f64 = 90.0;

/// An arbitrary moment in game time, in Unix milliseconds.
const START_MS: i64 = 1_798_190_000_000;

/// What the display shows `seconds` after the start of the demo.
pub fn reading(seconds: f64) -> Reading {
    let at = seconds.rem_euclid(LENGTH);
    let game_time = START_MS + (seconds * 1e3) as i64;
    let aboard = at < ON_FOOT;
    let frame = TelemetryStreamResponse {
        header: Some(FrameHeader { sequence: (seconds * 20.0) as u64, game_time_unix_ms: game_time }),
        vehicle: aboard.then(|| VehicleFrame { state: Some(ship(at)) }),
        weapons: aboard.then(|| weapons(at)),
        actor: Some(actor(at)),
        game: Some(game(at, game_time)),
        ..Default::default()
    };
    Reading { frame, contract: Some(Arc::new(contract(at))), dead: false, downs: 0, stale: false }
}

fn wave(at: f64, period: f64, low: f64, high: f64) -> f32 {
    let swing = (at / period * std::f64::consts::TAU).sin() * 0.5 + 0.5;
    (low + (high - low) * swing) as f32
}

fn ship(at: f64) -> VehicleState {
    let combat = (COMBAT..ALIGN).contains(&at);
    let shield = if combat { (1.0 - (at - COMBAT) / 22.0).max(0.12) as f32 } else { 0.94 };
    let mut state = VehicleState {
        name: "Demo Pathfinder".to_owned(),
        class_name: "DEMO_Pathfinder".to_owned(),
        manufacturer: "Demo-Werft".to_owned(),
        lights_enabled: true,
        flight: Some(VehicleFlight {
            state: Some(flight_state(at)),
            settings: Some(flight_settings(combat)),
            instruments: Some(instruments(at, combat)),
        }),
        power: Some(VehiclePowerState {
            powerplants: true,
            engines: true,
            weapons: at < ALIGN,
            coolers: true,
            life_support: true,
            gravity_generators: true,
            sensors: true,
            shield_generators: true,
            shield_emitters: true,
        }),
        shields: Some(VehicleShields {
            level: shield,
            faces: vec![shield, (shield * 0.7).max(0.05), shield, (shield * 0.9).max(0.05)],
        }),
        health: Some(if at < COMBAT { 0.98 } else { 0.91 }),
        annunciators: Some(lamps(at)),
        quantum_travel: Some(quantum(at)),
        ..Default::default()
    };
    state.set_type(VehicleType::Spaceship);
    let mut doors = VehicleDoorState::default();
    doors.set_open_state(DoorOpenState::Closed);
    doors.set_lock_state(DoorLockState::Locked);
    state.doors = Some(doors);
    let mut mode = VehicleMasterModeState { mode: 0, spooled: !(COMBAT..COMBAT + 2.0).contains(&at) };
    mode.set_mode(if combat { VehicleMasterMode::Scm } else { VehicleMasterMode::Navigation });
    state.master_mode = Some(mode);
    state
}

fn flight_state(at: f64) -> VehicleFlightState {
    let mut state = VehicleFlightState::default();
    state.set_gear(match at {
        at if at < 3.0 => VehicleComponentDeploymentState::Deployed,
        at if at < 6.0 => VehicleComponentDeploymentState::Retracting,
        _ => VehicleComponentDeploymentState::Retracted,
    });
    state.set_vtol(if at < 10.0 {
        VehicleComponentDeploymentState::Deployed
    } else {
        VehicleComponentDeploymentState::Retracted
    });
    state
}

fn flight_settings(combat: bool) -> VehicleFlightSettings {
    let on = Some(Availability { enabled: true, active: true });
    let off = Some(Availability { enabled: true, active: false });
    VehicleFlightSettings {
        ifcs_coupled: if combat { off } else { on },
        ifcs_esp: if combat { on } else { off },
        ifcs_gravity_compensation: on,
        ifcs_g_safe: on,
        ifcs_cruise_mode: off,
        ifcs_speed_limiter: if combat { off } else { on },
        ifcs_proximity_assist: on,
        ifcs_stability: on,
        ifcs_core: on,
        ifcs_wind_compensation: on,
        ifcs_command_behaviour: Some(Availability::default()),
        ..Default::default()
    }
}

fn instruments(at: f64, combat: bool) -> VehicleFlightInstruments {
    let near_planet = at < ALIGN;
    let climb = 40.0 + at * 220.0;
    let speed = match at {
        at if at < COMBAT => 60.0 + at as f32 * 12.0,
        at if at < ALIGN => wave(at, 7.0, 120.0, 410.0),
        at if at < JUMP => 90.0,
        at if at < COOLDOWN => 1_050.0,
        _ => 180.0,
    };
    VehicleFlightInstruments {
        speed,
        hydrogen_fuel: (0.82 - at / 900.0) as f32,
        quantum_fuel: Some(if at < JUMP { 0.64 } else { (0.64 - (at.min(COOLDOWN) - JUMP) / 150.0) as f32 }),
        g_meter: Some(Gauge {
            current: if combat { wave(at, 5.0, 0.6, 6.4) } else { wave(at, 11.0, 0.8, 1.9) },
            max: 7.2,
        }),
        boost: Some(VehicleThrusterBoost {
            engaged: combat && at % 7.0 < 3.0,
            output: 1.0,
            reserves: if combat { wave(at, 7.0, 0.15, 0.9) } else { 1.0 },
            critical: false,
        }),
        altitude: near_planet.then_some(climb as f32),
        radar_altitude: if near_planet { (climb * 0.93) as f32 } else { f32::MAX },
        vertical_speed_indicator: if near_planet { wave(at, 9.0, 60.0, 210.0) } else { 0.0 },
        atmospheric_density: if near_planet { (1.1 * (-climb / 5_200.0).exp()) as f32 } else { 0.0 },
        heading: ((at * 3.0 + 10.0) % 360.0) as f32,
    }
}

fn lamps(at: f64) -> VehicleAnnunciator {
    let nominal = AnnunciatorState::Nominal.into();
    let mut lamps = VehicleAnnunciator {
        pwr: nominal,
        wpn: nominal,
        thr: nominal,
        shld: nominal,
        cool: nominal,
        qdrv: nominal,
        radr: nominal,
        prox: nominal,
        hit: nominal,
        misl: nominal,
    };
    if (COMBAT + 5.0..COMBAT + 11.0).contains(&at) {
        lamps.set_misl(AnnunciatorState::MajorFlashing);
    }
    if (COMBAT + 10.0..COMBAT + 13.0).contains(&at) {
        lamps.set_hit(AnnunciatorState::MajorOn);
    }
    if (COMBAT + 12.0..ALIGN).contains(&at) {
        lamps.set_shld(AnnunciatorState::MinorOn);
        lamps.set_cool(AnnunciatorState::MinorFlashing);
    }
    if at >= ALIGN {
        lamps.set_wpn(AnnunciatorState::Off);
    }
    lamps
}

fn quantum(at: f64) -> VehicleQuantumTravel {
    let mut travel = VehicleQuantumTravel::default();
    travel.set_state(match at {
        at if at < ALIGN => QuantumTravelState::Idle,
        at if at < JUMP => QuantumTravelState::Aligning,
        at if at < COOLDOWN => QuantumTravelState::Traveling,
        _ => QuantumTravelState::Cooldown,
    });
    if (ALIGN..JUMP).contains(&at) {
        let progress = ((at - ALIGN) / (JUMP - ALIGN)) as f32;
        travel.spool_ratio = (progress * 1.6).min(1.0);
        travel.calibration_ratio = progress;
    }
    if (ALIGN..COOLDOWN).contains(&at) {
        travel.destination = Some(place("Station Morgenlicht"));
    }
    if (JUMP..COOLDOWN).contains(&at) {
        let left = COOLDOWN - at;
        travel.spool_ratio = 1.0;
        travel.calibration_ratio = 1.0;
        travel.eta_seconds = Some(left as f32);
        travel.remaining_distance_m = Some(left * 1.4e9);
    }
    travel
}

fn weapons(at: f64) -> WeaponsFrame {
    let powered = at < ALIGN;
    let weapon = |name: &str, contained_in_preset: bool| WeaponState {
        name: name.to_owned(),
        is_powered: powered,
        ready_to_fire: powered && contained_in_preset,
        contained_in_preset,
    };
    let pod = |kind: CountermeasureType, amount: u32| {
        let mut pod = Countermeasures { r#type: 0, amount };
        pod.set_type(kind);
        pod
    };
    let used = if at > COMBAT + 6.0 { 4 } else { 0 };
    WeaponsFrame {
        settings: Some(WeaponsSettings { gimbals_locked: false, staggered_fire: true, ..Default::default() }),
        preset_index: 0,
        preset_name: "Alle Waffen".to_owned(),
        weapons: vec![
            weapon("Laser-Repeater links", true),
            weapon("Laser-Repeater rechts", true),
            weapon("Kanone Bug", true),
            weapon("Kanone Heck", false),
        ],
        countermeasures: vec![pod(CountermeasureType::Decoy, 24 - used), pod(CountermeasureType::Noise, 6)],
    }
}

fn place(name: &str) -> LocationName {
    LocationName { id: name.to_owned(), display_name: name.to_owned() }
}

fn actor(at: f64) -> ActorFrame {
    let aboard = at < ON_FOOT;
    let gauge = |current: f32, max: f32| Some(Gauge { current, max });
    let mut state = ActorState {
        seat_name: if aboard { "Pilotensitz".to_owned() } else { String::new() },
        uec_balance: 1_284_350,
        location: Some(ActorLocation {
            hierarchy: match at {
                at if at < ALIGN => vec![place("Demo-System"), place("Aurelia"), place("Hafen Nordkap")],
                at if at < COOLDOWN => vec![place("Demo-System")],
                _ => vec![place("Demo-System"), place("Aurelia"), place("Station Morgenlicht")],
            },
            jurisdiction: Some(place("Demo-Behörde")),
            armistice_zone: !aboard,
        }),
        crime_stat: 1,
        player_name: "DemoPilot".to_owned(),
        ..Default::default()
    };
    state.set_locomotion(if aboard { ActorLocomotionState::Seated } else { ActorLocomotionState::OnFoot });
    if aboard {
        state.set_crew_role(ActorCrewRole::Pilot);
        state.set_operator_mode(match at {
            at if at < COMBAT => ActorOperatorMode::Flight,
            at if at < ALIGN => ActorOperatorMode::Combat,
            _ => ActorOperatorMode::QuantumNavigation,
        });
    }
    ActorFrame {
        vitals: Some(ActorVitals {
            health: gauge(94.0, 100.0),
            oxygen: gauge(if aboard { 100.0 } else { 88.0 }, 100.0),
            hunger: gauge(71.0, 100.0),
            thirst: gauge((38.0 - at / 10.0) as f32, 100.0),
            body_temperature: gauge(36.8, 42.0),
            heart_rate: if (COMBAT..ALIGN).contains(&at) { 128.0 } else { 82.0 },
            gravity: 1.0,
            pressure: if aboard { 1.0 } else { 0.98 },
            intoxication_level: 0,
        }),
        state: Some(state),
        environment: Some(ActorEnvironment {
            external_temperature: wave(at, 60.0, 17.0, 21.0),
            ambient_radiation_rate: 0.0,
            breathable_atmosphere: true,
        }),
    }
}

fn contract(at: f64) -> ContractDetails {
    let done = if at < ON_FOOT { 2 } else { 3 };
    ContractDetails {
        contract_id: "demo".to_owned(),
        title: "Eilfracht nach Morgenlicht".to_owned(),
        giver_name: "Demo-Spedition".to_owned(),
        current_objective: Some(ContractObjective {
            text: if done == 2 {
                "Fliege zur Station Morgenlicht".to_owned()
            } else {
                "Gib 3 Kisten am Frachtaufzug ab".to_owned()
            },
        }),
        objectives_completed: done,
        objectives_total: 4,
        ends_at_unix_ms: Some(START_MS + 2_500_000),
    }
}

fn game(at: f64, game_time: i64) -> GameFrame {
    let mut game = GameFrame {
        game_mode: "SC_Default".to_owned(),
        debug: Some(GameDebugInfo {
            fps: wave(at, 13.0, 68.0, 91.0),
            frame_time_ms: 12.4,
            main_thread_ms: 9.8,
            render_thread_ms: 7.1,
            gpu_ms: Some(11.6),
            vram: Some(VideoMemory { used_mb: 9_216, budget_mb: 15_360 }),
            network: Some(NetworkStats {
                ping_ms: wave(at, 17.0, 34.0, 52.0),
                packet_loss_percent: 0.0,
                bits_per_second_in: 1_900_000,
                bits_per_second_out: 240_000,
            }),
            server: Some(ServerPerformance {
                fps: wave(at, 23.0, 22.0, 29.0),
                min_frame_time_ms: 31.0,
                max_frame_time_ms: 58.0,
                hitch_count: 0,
            }),
            universe_time_unix_ms: game_time + 7 * 3_600_000,
            shard_id: Some("demo-1".to_owned()),
            shard_name: Some("Demo-Shard 1".to_owned()),
        }),
        ..Default::default()
    };
    game.set_state(GameState::InGame);
    game
}
