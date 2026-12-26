//! The connection to the game. It only reads: no function of this program triggers an action.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use eframe::egui;
use sc_telemetry_client::{
    ConnectionStatus, Dial, GameTask, LifeEvent, LifeEvents, Passphrase, Receivers, channels, stream,
};
use sc_telemetry_proto::v1::{ContractDetails, TelemetryStreamResponse, game_event::GameEventType};
use tokio::runtime::Runtime;

/// Values older than this are shown as outdated.
const STALE_AFTER: Duration = Duration::from_secs(5);
/// The game usually starts after this program, so it keeps trying at a short interval.
const KEEP_TRYING_FAST: Duration = Duration::from_secs(60 * 60 * 24 * 365);

/// Why there are no values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// The player has not entered a passphrase yet.
    ForSetup,
    /// Nothing answers. Usually the game is not running.
    ForGame,
    /// The game has not made a passphrase yet.
    ForPassphrase,
    /// The game refused the passphrase. Nothing happens until the player enters another one.
    Rejected,
    /// Connected, but no frame has arrived yet.
    ForData,
    /// Something answered, but not as the game does.
    Trouble,
}

/// Current values and what is needed to judge them.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The last frame of the game.
    pub frame: TelemetryStreamResponse,
    /// The contract the player tracks.
    pub contract: Option<Arc<ContractDetails>>,
    /// Whether the character is dead.
    pub dead: bool,
    /// How often the character went down since the connection was opened.
    pub downs: u64,
    /// Whether the values stopped changing.
    pub stale: bool,
}

/// A running connection. Dropping it ends the connection.
pub struct Link {
    receivers: Receivers,
    task: GameTask,
    waiting: Waiting,
    sequence: Option<u64>,
    fresh_at: Instant,
    life_before: u64,
    downs: Arc<AtomicU64>,
    // Last field: the tasks above run on it.
    _runtime: Runtime,
}

impl Link {
    /// Starts to connect, and keeps trying until it is dropped. Fails if the system gives no threads.
    pub fn open(
        address: String,
        passphrase: Passphrase,
        after_rejection: bool,
        ctx: egui::Context,
    ) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()?;
        let (senders, receivers) = channels();
        let entered = runtime.enter();
        let task = stream::spawn(
            Dial {
                addr: address,
                passphrase: Some(passphrase),
                after_rejection,
                fast_until: Some(tokio::time::Instant::now() + KEEP_TRYING_FAST),
            },
            senders,
        );
        drop(entered);
        let (mut frames, mut status) = (receivers.frames.clone(), receivers.status.clone());
        let downs = Arc::new(AtomicU64::new(0));
        let counter = downs.clone();
        runtime.spawn(async move {
            loop {
                let changed = tokio::select! {
                    changed = frames.changed() => {
                        // Counted here and not in `read`, which does not see every frame.
                        counter.fetch_add(frames.borrow_and_update().as_ref().map_or(0, downs_in), Ordering::Relaxed);
                        changed
                    }
                    changed = status.changed() => changed,
                };
                if changed.is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Ok(Self {
            receivers,
            task,
            waiting: Waiting::ForGame,
            sequence: None,
            fresh_at: Instant::now(),
            life_before: 0,
            downs,
            _runtime: runtime,
        })
    }

    /// The current values, or why there are none.
    pub fn read(&mut self) -> Result<Reading, Waiting> {
        let status = self.receivers.status.borrow().clone();
        match status {
            ConnectionStatus::Disconnected { last_error: Some(error) } => self.waiting = reason(&error),
            ConnectionStatus::Disconnected { last_error: None } => self.waiting = Waiting::ForGame,
            ConnectionStatus::Unauthenticated => self.waiting = Waiting::Rejected,
            // The last reason stays while the next attempt runs, otherwise the text would flicker.
            ConnectionStatus::Connecting => {}
            ConnectionStatus::Connected | ConnectionStatus::Stale => self.waiting = Waiting::ForData,
        }
        let life = *self.receivers.life.borrow();
        let Some(frame) = self.receivers.frames.borrow().clone() else {
            self.sequence = None;
            // A death before the connection broke says nothing about the next session.
            self.life_before = life.seq;
            return Err(self.waiting);
        };
        let sequence = frame.header.map(|header| header.sequence);
        if sequence != self.sequence || self.sequence.is_none() {
            self.sequence = sequence;
            self.fresh_at = Instant::now();
        }
        let contract = self.receivers.contract.borrow().current().and_then(|tracked| tracked.details.clone());
        Ok(Reading {
            frame,
            contract,
            dead: is_dead(life, self.life_before),
            downs: self.downs.load(Ordering::Relaxed),
            stale: self.fresh_at.elapsed() >= STALE_AFTER,
        })
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn is_dead(life: LifeEvents, seen_before: u64) -> bool {
    life.seq != seen_before && life.last == Some(LifeEvent::Died)
}

/// The client reports deaths, but not going down.
fn downs_in(frame: &TelemetryStreamResponse) -> u64 {
    let events = frame.events.iter().flat_map(|frame| &frame.events);
    events.filter(|event| event.r#type() == GameEventType::ActorDowned).count() as u64
}

/// The client only passes on text, so the text has to tell the cases apart.
fn reason(error: &str) -> Waiting {
    let error = error.to_lowercase();
    if error.contains("could not reach") {
        Waiting::ForGame
    } else if error.contains("passphrase") {
        Waiting::ForPassphrase
    } else if error.contains("unimplemented") || error.contains("not implemented") || error.contains("malformed") {
        Waiting::Trouble
    } else {
        Waiting::ForGame
    }
}

#[cfg(test)]
mod tests {
    use sc_telemetry_client::ClientError;
    use tonic::{Code, Status};

    use super::*;

    #[test]
    fn the_errors_of_the_client_are_told_apart() {
        let rpc = |code, message: &str| ClientError::Rpc(Status::new(code, message));
        let malformed = ClientError::MalformedFrame { message: "bad tag".to_owned() };
        for (error, expected) in [
            (rpc(Code::Unavailable, "no passphrase yet"), Waiting::ForPassphrase),
            (rpc(Code::Unavailable, "connection reset"), Waiting::ForGame),
            (rpc(Code::Unimplemented, ""), Waiting::Trouble),
            (malformed, Waiting::Trouble),
        ] {
            assert_eq!(reason(&error.to_string()), expected, "{error}");
        }
    }
}
