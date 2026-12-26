//! The connection against the mock server of the Star Citizen SDK.

use std::time::{Duration, Instant};

use eframe::egui;
use sc_telemetry_client::Passphrase;
use sc_telemetry_mock::{MockServer, MockServerBuilder};
use sc_telemetry_proto::v1::{
    ActorContract, ActorFrame, ActorState, ContractDetails, EventsFrame, FrameHeader, GameEvent,
    TelemetryStreamResponse, game_event::GameEventType,
};
use tokio::runtime::Runtime;
use wingview::link::{Link, Reading, Waiting};

fn start(builder: MockServerBuilder) -> (Runtime, MockServer) {
    let runtime = Runtime::new().expect("a runtime for the mock server");
    let mock = runtime.block_on(builder.start());
    (runtime, mock)
}

fn open(address: String, passphrase: &str) -> Link {
    let passphrase = Passphrase::parse(passphrase).expect("valid").expect("not empty");
    Link::open(address, passphrase, false, egui::Context::default()).expect("a connection")
}

fn wait(
    link: &mut Link,
    limit: Duration,
    done: impl Fn(&Result<Reading, Waiting>) -> bool,
) -> Result<Reading, Waiting> {
    let end = Instant::now() + limit;
    loop {
        let reading = link.read();
        if done(&reading) {
            return reading;
        }
        assert!(Instant::now() < end, "still {reading:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn frame(sequence: u64) -> TelemetryStreamResponse {
    TelemetryStreamResponse {
        header: Some(FrameHeader { sequence, game_time_unix_ms: 1 }),
        actor: Some(ActorFrame::default()),
        ..Default::default()
    }
}

fn event(sequence: u64, kind: GameEventType) -> TelemetryStreamResponse {
    let events = vec![GameEvent { r#type: kind.into() }];
    TelemetryStreamResponse { events: Some(EventsFrame { events }), ..frame(sequence) }
}

#[test]
fn it_shows_frames_keeps_the_contract_and_never_acts() {
    let with_contract = |sequence, details| {
        let tracked_contract = Some(ActorContract { revision: 3, details });
        let state = Some(ActorState { tracked_contract, ..Default::default() });
        TelemetryStreamResponse { actor: Some(ActorFrame { state, ..Default::default() }), ..frame(sequence) }
    };
    let details = ContractDetails { title: "Cargo".to_owned(), ..Default::default() };
    let frames = [with_contract(1, Some(details)), with_contract(2, None)];
    let (_runtime, mock) = start(MockServer::builder().frames(frames).passphrase("words"));
    let mut link = open(mock.addr().to_string(), "words");
    let last = |reading: &Result<Reading, Waiting>| {
        reading.as_ref().is_ok_and(|reading| reading.frame.header.is_some_and(|header| header.sequence == 2))
    };
    let reading = wait(&mut link, Duration::from_secs(5), last).expect("a reading");
    assert_eq!(reading.contract.expect("the contract is kept").title, "Cargo");
    assert!(!reading.dead && !reading.stale);
    assert!(mock.counters().trigger_calls.is_empty());
}

#[test]
fn a_repeated_frame_becomes_outdated() {
    let (_runtime, _mock) = start(MockServer::builder().frames([frame(1)]).passphrase("words"));
    let mut link = open(_mock.addr().to_string(), "words");
    let reading = wait(&mut link, Duration::from_secs(3), Result::is_ok).expect("a reading");
    assert!(!reading.stale);
    wait(&mut link, Duration::from_secs(8), |reading| reading.as_ref().is_ok_and(|reading| reading.stale))
        .expect("stale");
}

#[test]
fn a_death_is_shown_until_the_respawn() {
    let mut frames = vec![event(1, GameEventType::ActorDead)];
    frames.extend((2..60).map(frame));
    frames.push(event(60, GameEventType::ActorRespawn));
    let (_runtime, _mock) = start(MockServer::builder().frames(frames).passphrase("words"));
    let mut link = open(_mock.addr().to_string(), "words");
    let dead = |expected| {
        move |reading: &Result<Reading, Waiting>| reading.as_ref().is_ok_and(|reading| reading.dead == expected)
    };
    wait(&mut link, Duration::from_secs(5), dead(true)).expect("dead");
    wait(&mut link, Duration::from_secs(5), dead(false)).expect("alive again");
}

#[test]
fn a_wrong_passphrase_is_reported() {
    let (_runtime, mock) = start(MockServer::builder().frames([frame(1)]).passphrase("right"));
    let mut link = open(mock.addr().to_string(), "wrong");
    let waiting = wait(&mut link, Duration::from_secs(5), |reading| matches!(reading, Err(Waiting::Rejected)));
    assert!(waiting.is_err());
}

#[test]
fn it_waits_for_a_game_that_is_not_running() {
    let mut link = open("127.0.0.1:1025".to_owned(), "words");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(link.read().expect_err("no game"), Waiting::ForGame);
}

#[test]
fn it_reconnects_by_itself() {
    let builder = MockServer::builder().frames((1..20).map(frame)).passphrase("words").abort();
    let (runtime, mock) = start(builder);
    let _link = open(mock.addr().to_string(), "words");
    runtime.block_on(mock.wait_for_stream_opens(2, Duration::from_secs(10)));
}

#[test]
fn an_answer_that_is_not_from_the_game_is_reported() {
    let builder = MockServer::builder().frames([frame(1)]).passphrase("words").corrupt_frames([0]);
    let (_runtime, mock) = start(builder);
    let mut link = open(mock.addr().to_string(), "words");
    let waiting = wait(&mut link, Duration::from_secs(5), |reading| matches!(reading, Err(Waiting::Trouble)));
    assert!(waiting.is_err());
}

#[test]
fn going_down_is_counted() {
    let mut frames = vec![frame(1), event(2, GameEventType::ActorDowned)];
    frames.extend((3..20).map(frame));
    frames.push(event(20, GameEventType::ActorDowned));
    let (_runtime, _mock) = start(MockServer::builder().frames(frames).passphrase("words"));
    let mut link = open(_mock.addr().to_string(), "words");
    wait(&mut link, Duration::from_secs(5), |reading| reading.as_ref().is_ok_and(|reading| reading.downs == 2))
        .expect("down twice");
}
