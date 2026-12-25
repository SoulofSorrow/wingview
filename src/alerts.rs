//! Decides what the player has to notice at once.

use sc_telemetry_proto::v1::{QuantumTravelState, TelemetryStreamResponse, vehicle_annunciator::AnnunciatorState};

use crate::format::ratio;

/// Seconds before the end of a quantum jump at which the arrival is announced.
const ARRIVAL_SECONDS: f32 = 15.0;
/// The lamps of a ship blink. An alert outlives its cause by this time, so that it does not flicker.
const LINGER_SECONDS: f64 = 1.5;
/// Two limits, so that a level swinging around one of them does not switch the alert on and off.
const SHIELDS_LOW: f32 = 0.25;
const SHIELDS_RECOVERED: f32 = 0.35;

/// A reason to look up, most urgent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    /// A missile is on its way to the ship.
    Missile,
    /// The ship was hit.
    Hit,
    /// The shields are almost gone.
    ShieldsLow,
    /// The quantum jump ends soon.
    Arrival,
}

impl Alert {
    const ALL: [Self; 4] = [Self::Missile, Self::Hit, Self::ShieldsLow, Self::Arrival];

    /// The text on the screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Missile => "Rakete im Anflug",
            Self::Hit => "Treffer",
            Self::ShieldsLow => "Schilde schwach",
            Self::Arrival => "Ankunft",
        }
    }

    /// Whether the player is in danger, as opposed to merely informed.
    pub fn is_danger(self) -> bool {
        self != Self::Arrival
    }
}

/// Remembers when each cause was last seen.
#[derive(Debug, Default)]
pub struct AlertWatch {
    last_seen: [Option<f64>; 4],
}

impl AlertWatch {
    /// The most urgent alert at `now`, in seconds. No frame means no current values and no alert.
    pub fn update(&mut self, frame: Option<&TelemetryStreamResponse>, now: f64) -> Option<Alert> {
        let Some(vehicle) = frame.and_then(|frame| frame.vehicle.as_ref()?.state.as_ref()) else {
            self.last_seen = Default::default();
            return None;
        };
        let lamps = vehicle.annunciators.unwrap_or_default();
        let shields_off = lamps.shld() == AnnunciatorState::Off;
        let landed = vehicle.flight.as_ref().and_then(|flight| flight.state).is_some_and(|state| state.is_landed);
        let shield_limit = if self.active(Alert::ShieldsLow) { SHIELDS_RECOVERED } else { SHIELDS_LOW };
        // Parked or switched off on purpose is no emergency.
        let shields_low = !landed
            && !shields_off
            && vehicle.shields.as_ref().is_some_and(|shields| ratio(shields.level) < shield_limit);
        // Once announced, the arrival stays until the jump ends, even if the estimate rises again.
        let arriving = vehicle.quantum_travel.as_ref().is_some_and(|travel| {
            travel.state() == QuantumTravelState::Traveling
                && (self.active(Alert::Arrival)
                    || travel.eta_seconds.is_some_and(|eta| (0.0..=ARRIVAL_SECONDS).contains(&eta)))
        });
        for (alert, present) in [
            (Alert::Missile, is_warning(lamps.misl())),
            (Alert::Hit, is_warning(lamps.hit())),
            (Alert::ShieldsLow, shields_low),
            (Alert::Arrival, arriving),
        ] {
            let seen = &mut self.last_seen[alert as usize];
            if present {
                *seen = Some(now);
            } else if seen.is_some_and(|at| now - at > LINGER_SECONDS) {
                *seen = None;
            }
        }
        Alert::ALL.into_iter().find(|alert| self.active(*alert))
    }

    fn active(&self, alert: Alert) -> bool {
        self.last_seen[alert as usize].is_some()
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
        VehicleAnnunciator, VehicleFlight, VehicleFlightState, VehicleFrame, VehicleQuantumTravel, VehicleShields,
        VehicleState,
    };

    use super::*;

    fn frame(state: VehicleState) -> TelemetryStreamResponse {
        TelemetryStreamResponse { vehicle: Some(VehicleFrame { state: Some(state) }), ..Default::default() }
    }

    fn shields(level: f32) -> VehicleState {
        VehicleState { shields: Some(VehicleShields { level, faces: vec![] }), ..Default::default() }
    }

    fn lamp(misl: AnnunciatorState, hit: AnnunciatorState) -> TelemetryStreamResponse {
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
}
