//! Decides what the player has to notice at once.

use sc_telemetry_proto::v1::{QuantumTravelState, VehicleState, VehicleType, vehicle_annunciator::AnnunciatorState};

use crate::{format::ratio, link::Reading};

/// Seconds before the end of a quantum jump at which the arrival is announced.
const ARRIVAL_SECONDS: f32 = 15.0;
/// The lamps of a ship blink. An alert outlives its cause by this time, so that it does not flicker.
const LINGER_SECONDS: f64 = 1.5;
/// Two limits, so that a level swinging around one of them does not switch the alert on and off.
const SHIELDS_LOW: f32 = 0.25;
const SHIELDS_RECOVERED: f32 = 0.35;
const FUEL_LOW: f32 = 0.15;
const FUEL_REFILLED: f32 = 0.2;
/// The game reports going down but not getting up again, so this alert ends by itself.
const DOWNED_SECONDS: f64 = 10.0;

/// A reason to look up, most urgent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    /// A missile is on its way to the ship.
    Missile,
    /// The ship was hit.
    Hit,
    /// The character went down.
    Downed,
    /// The shields are almost gone.
    ShieldsLow,
    /// Hydrogen or quantum fuel runs out.
    FuelLow,
    /// The quantum jump ends soon.
    Arrival,
}

impl Alert {
    /// All alerts, most urgent first.
    pub const ALL: [Self; 6] = [Self::Missile, Self::Hit, Self::Downed, Self::ShieldsLow, Self::FuelLow, Self::Arrival];

    /// The text on the screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Missile => "Rakete im Anflug",
            Self::Hit => "Treffer",
            Self::Downed => "Kampfunfähig",
            Self::ShieldsLow => "Schilde schwach",
            Self::FuelLow => "Wenig Treibstoff",
            Self::Arrival => "Ankunft",
        }
    }

    /// Whether the player is in danger, as opposed to merely informed.
    pub fn is_danger(self) -> bool {
        self != Self::Arrival
    }
}

/// Which alerts are on, in the order of [`Alert::ALL`].
pub type ActiveAlerts = [bool; Alert::ALL.len()];

/// Remembers when each cause was last seen.
#[derive(Debug, Default)]
pub struct AlertWatch {
    last_seen: [Option<f64>; Alert::ALL.len()],
    downs_before: u64,
}

impl AlertWatch {
    /// The most urgent alert at `now`, in seconds. Without current values there is none.
    pub fn update(&mut self, reading: Option<&Reading>, now: f64) -> Option<Alert> {
        let Some(reading) = reading else {
            self.last_seen = Default::default();
            return None;
        };
        // A new connection counts from zero.
        let went_down = reading.downs > self.downs_before;
        self.downs_before = reading.downs;
        if reading.stale || reading.dead {
            self.last_seen = Default::default();
            return None;
        }
        let mut present = ActiveAlerts::default();
        if let Some(vehicle) = reading.frame.vehicle.as_ref().and_then(|frame| frame.state.as_ref()) {
            present = self.causes(vehicle);
        } else {
            // Without a ship its alerts end at once.
            self.last_seen = Alert::ALL.map(|alert| self.last_seen[alert as usize].filter(|_| alert == Alert::Downed));
        }
        for (seen, present) in self.last_seen.iter_mut().zip(present) {
            if present {
                *seen = Some(now);
            } else if seen.is_some_and(|at| now - at > LINGER_SECONDS) {
                *seen = None;
            }
        }
        if went_down {
            self.last_seen[Alert::Downed as usize] = Some(now + DOWNED_SECONDS);
        }
        Alert::ALL.into_iter().find(|alert| self.is_active(*alert))
    }

    /// All alerts that are on since the last update.
    pub fn active(&self) -> ActiveAlerts {
        self.last_seen.map(|seen| seen.is_some())
    }

    fn is_active(&self, alert: Alert) -> bool {
        self.last_seen[alert as usize].is_some()
    }

    /// What the ship gives reason for right now.
    fn causes(&self, vehicle: &VehicleState) -> ActiveAlerts {
        let lamps = vehicle.annunciators.unwrap_or_default();
        let shields_off = lamps.shld() == AnnunciatorState::Off;
        let landed = vehicle.flight.as_ref().and_then(|flight| flight.state).is_some_and(|state| state.is_landed);
        let shield_limit = if self.is_active(Alert::ShieldsLow) { SHIELDS_RECOVERED } else { SHIELDS_LOW };
        let fuel_limit = if self.is_active(Alert::FuelLow) { FUEL_REFILLED } else { FUEL_LOW };
        Alert::ALL.map(|alert| match alert {
            Alert::Missile => is_warning(lamps.misl()),
            Alert::Hit => is_warning(lamps.hit()),
            Alert::Downed => false,
            // Parked or switched off on purpose is no emergency.
            Alert::ShieldsLow => {
                !landed
                    && !shields_off
                    && vehicle.shields.as_ref().is_some_and(|shields| ratio(shields.level) < shield_limit)
            }
            // Ground vehicles have no hydrogen tank and report it as empty.
            Alert::FuelLow => {
                !landed
                    && vehicle.r#type() != VehicleType::Ground
                    && vehicle.flight.as_ref().and_then(|flight| flight.instruments).is_some_and(|read| {
                        ratio(read.hydrogen_fuel) < fuel_limit
                            || read.quantum_fuel.is_some_and(|level| ratio(level) < fuel_limit)
                    })
            }
            // Once announced, the arrival stays until the jump ends, even if the estimate rises again.
            Alert::Arrival => vehicle.quantum_travel.as_ref().is_some_and(|travel| {
                travel.state() == QuantumTravelState::Traveling
                    && (self.is_active(Alert::Arrival)
                        || travel.eta_seconds.is_some_and(|eta| (0.0..=ARRIVAL_SECONDS).contains(&eta)))
            }),
        })
    }
}

/// Whether a lamp reports a problem.
pub fn is_warning(state: AnnunciatorState) -> bool {
    is_major(state) || matches!(state, AnnunciatorState::MinorFlashing | AnnunciatorState::MinorOn)
}

/// Whether a lamp reports a serious problem.
pub fn is_major(state: AnnunciatorState) -> bool {
    matches!(state, AnnunciatorState::MajorFlashing | AnnunciatorState::MajorOn)
}

#[cfg(test)]
mod tests {
    use sc_telemetry_proto::v1::{
        TelemetryStreamResponse, VehicleAnnunciator, VehicleFlight, VehicleFlightInstruments, VehicleFlightState,
        VehicleFrame, VehicleQuantumTravel, VehicleShields,
    };

    use super::*;

    fn frame(state: VehicleState) -> Reading {
        Reading { frame: ship(state), ..on_foot(0) }
    }

    fn ship(state: VehicleState) -> TelemetryStreamResponse {
        TelemetryStreamResponse { vehicle: Some(VehicleFrame { state: Some(state) }), ..Default::default() }
    }

    fn on_foot(downs: u64) -> Reading {
        Reading { frame: Default::default(), contract: None, dead: false, downs, stale: false }
    }

    fn shields(level: f32) -> VehicleState {
        VehicleState { shields: Some(VehicleShields { level, faces: vec![] }), ..Default::default() }
    }

    fn lamp(misl: AnnunciatorState, hit: AnnunciatorState) -> Reading {
        frame(VehicleState {
            annunciators: Some(VehicleAnnunciator { misl: misl.into(), hit: hit.into(), ..Default::default() }),
            ..Default::default()
        })
    }

    #[test]
    fn a_blinking_lamp_gives_one_steady_alert_and_the_missile_wins() {
        let mut watch = AlertWatch::default();
        let on = lamp(AnnunciatorState::MajorFlashing, AnnunciatorState::MajorOn);
        let off = lamp(AnnunciatorState::Nominal, AnnunciatorState::Nominal);
        assert_eq!(watch.update(Some(&on), 0.0), Some(Alert::Missile));
        assert_eq!(watch.update(Some(&off), 1.0), Some(Alert::Missile));
        assert_eq!(watch.update(Some(&off), 2.0), None);
    }

    #[test]
    fn low_shields_need_to_recover_clearly() {
        let mut watch = AlertWatch::default();
        assert_eq!(watch.update(Some(&frame(shields(0.30))), 0.0), None);
        assert_eq!(watch.update(Some(&frame(shields(0.20))), 1.0), Some(Alert::ShieldsLow));
        assert_eq!(watch.update(Some(&frame(shields(0.30))), 9.0), Some(Alert::ShieldsLow));
        assert_eq!(watch.update(Some(&frame(shields(0.50))), 20.0), None);
    }

    #[test]
    fn a_parked_ship_without_shields_is_no_emergency() {
        let mut state = shields(0.0);
        state.flight = Some(VehicleFlight {
            state: Some(VehicleFlightState { is_landed: true, ..Default::default() }),
            ..Default::default()
        });
        assert_eq!(AlertWatch::default().update(Some(&frame(state)), 0.0), None);
    }

    #[test]
    fn the_arrival_is_announced_once_and_losing_the_ship_ends_everything() {
        let jump = |eta| {
            let mut travel = VehicleQuantumTravel { eta_seconds: Some(eta), ..Default::default() };
            travel.set_state(QuantumTravelState::Traveling);
            frame(VehicleState { quantum_travel: Some(travel), ..Default::default() })
        };
        let mut watch = AlertWatch::default();
        assert_eq!(watch.update(Some(&jump(40.0)), 0.0), None);
        assert_eq!(watch.update(Some(&jump(14.0)), 1.0), Some(Alert::Arrival));
        assert_eq!(watch.update(Some(&jump(17.0)), 5.0), Some(Alert::Arrival));
        assert_eq!(watch.update(None, 5.1), None);
    }

    #[test]
    fn low_fuel_is_reported_until_it_is_refilled_but_not_for_ground_vehicles() {
        let tanks = |hydrogen_fuel, quantum_fuel, kind: VehicleType| {
            let instruments = Some(VehicleFlightInstruments { hydrogen_fuel, quantum_fuel, ..Default::default() });
            let flight = Some(VehicleFlight { instruments, ..Default::default() });
            frame(VehicleState { flight, r#type: kind.into(), ..Default::default() })
        };
        let ship = VehicleType::Spaceship;
        let mut watch = AlertWatch::default();
        assert_eq!(watch.update(Some(&tanks(0.5, None, ship)), 0.0), None);
        assert_eq!(watch.update(Some(&tanks(0.5, Some(0.1), ship)), 1.0), Some(Alert::FuelLow));
        assert_eq!(watch.update(Some(&tanks(0.18, Some(0.5), ship)), 9.0), Some(Alert::FuelLow));
        assert_eq!(watch.update(Some(&tanks(0.5, Some(0.5), ship)), 20.0), None);
        assert_eq!(watch.update(Some(&tanks(0.0, None, VehicleType::Ground)), 30.0), None);
    }

    #[test]
    fn going_down_is_reported_once_and_ends_by_itself() {
        let mut watch = AlertWatch::default();
        assert_eq!(watch.update(Some(&on_foot(0)), 0.0), None);
        assert_eq!(watch.update(Some(&on_foot(1)), 1.0), Some(Alert::Downed));
        assert_eq!(watch.update(Some(&on_foot(1)), 10.0), Some(Alert::Downed));
        assert_eq!(watch.update(Some(&on_foot(1)), 20.0), None);
        // Down and dead in one go: nothing is left to report after the respawn.
        assert_eq!(watch.update(Some(&Reading { dead: true, ..on_foot(2) }), 21.0), None);
        assert_eq!(watch.update(Some(&on_foot(2)), 22.0), None);
        // A new connection counts from zero.
        assert_eq!(watch.update(Some(&on_foot(0)), 23.0), None);
        assert_eq!(watch.update(Some(&on_foot(1)), 24.0), Some(Alert::Downed));
    }

    #[test]
    fn several_alerts_are_on_at_once() {
        let mut state = shields(0.1);
        let hit = AnnunciatorState::MajorOn.into();
        state.annunciators = Some(VehicleAnnunciator { hit, ..Default::default() });
        let mut watch = AlertWatch::default();
        assert_eq!(watch.update(Some(&frame(state)), 0.0), Some(Alert::Hit));
        assert_eq!(watch.active(), Alert::ALL.map(|alert| matches!(alert, Alert::Hit | Alert::ShieldsLow)));
    }
}
