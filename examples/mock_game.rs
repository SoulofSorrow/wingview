//! A fake game that plays the demo flight. Passphrase: `demo`.

use std::time::Duration;

use sc_telemetry_mock::MockServer;
use sc_telemetry_proto::v1::{ActorContract, TelemetryStreamResponse};
use wingview::demo;

const INTERVAL_MS: u64 = 50;

#[tokio::main]
async fn main() {
    let count = (demo::LENGTH * 1e3) as u64 / INTERVAL_MS;
    let frames = (0..count).map(|index| frame((index * INTERVAL_MS) as f64 / 1e3));
    let mock = MockServer::builder()
        .frames(frames)
        .interval(Duration::from_millis(INTERVAL_MS))
        .passphrase("demo")
        .end_stream()
        .start()
        .await;
    println!("Address: {}  Passphrase: demo  Stop with Ctrl+C", mock.addr());
    if let Err(error) = tokio::signal::ctrl_c().await {
        eprintln!("cannot wait for Ctrl+C: {error}");
    }
}

fn frame(seconds: f64) -> TelemetryStreamResponse {
    let reading = demo::reading(seconds);
    let mut frame = reading.frame;
    if let Some(state) = frame.actor.as_mut().and_then(|actor| actor.state.as_mut()) {
        let details = reading.contract.map(|details| (*details).clone());
        let revision = details.as_ref().map_or(1, |details| details.objectives_completed);
        state.tracked_contract = Some(ActorContract { revision, details });
    }
    frame
}
