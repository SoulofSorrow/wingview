//! Draws every state of the overview in many window sizes, to catch panics from odd layouts or values.

use eframe::egui::{self, Rect, Vec2, pos2};
use sc_telemetry_proto::v1::{
    TelemetryStreamResponse, VehicleFlight, VehicleFlightInstruments, VehicleFrame, VehicleShields, VehicleState,
    WeaponState, WeaponsFrame,
};
use wingview::{
    alerts::Alert,
    demo, hud,
    link::{Reading, Waiting},
    overview::{self, Scene},
};

const SIZES: [Vec2; 7] = [
    Vec2::new(1920.0, 1080.0),
    Vec2::new(1080.0, 1920.0),
    Vec2::new(480.0, 270.0),
    Vec2::new(1024.0, 1024.0),
    Vec2::new(3440.0, 1440.0),
    Vec2::new(1920.0, 480.0),
    Vec2::new(1.0, 1.0),
];

/// Draws the scene and checks that every shape has finite coordinates.
fn draw(ctx: &egui::Context, reading: Result<&Reading, Waiting>, alert: Option<Alert>) {
    for size in SIZES {
        let input =
            egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)), ..Default::default() };
        let scene = Scene { reading, alert, demo: false, covered: false, pulse: 0.5 };
        let mut output = ctx.run_ui(input, |ui| overview::draw(ui.painter(), ui.max_rect(), &scene));
        output.textures_delta.clear();
        assert_eq!(output.shapes.is_empty(), size.x < 64.0, "{size:?}");
        for shape in &output.shapes {
            // An empty text has no bounds and draws nothing.
            if matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text().is_empty()) {
                continue;
            }
            let bounds = shape.shape.visual_bounding_rect();
            assert!(!bounds.any_nan(), "{size:?}: {:?}", shape.shape);
        }
    }
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    hud::install_font(&ctx);
    ctx
}

#[test]
fn the_whole_demo_can_be_drawn() {
    let ctx = context();
    for second in (0..demo::LENGTH as u32).step_by(6) {
        draw(&ctx, Ok(&demo::reading(f64::from(second))), Some(Alert::Missile));
    }
}

#[test]
fn every_reason_to_wait_can_be_drawn() {
    let ctx = context();
    for waiting in [
        Waiting::ForSetup,
        Waiting::ForGame,
        Waiting::ForPassphrase,
        Waiting::Rejected,
        Waiting::ForData,
        Waiting::Trouble,
    ] {
        draw(&ctx, Err(waiting), None);
    }
}

#[test]
fn empty_and_broken_frames_are_survived() {
    let ctx = context();
    let nan = f32::NAN;
    let broken = VehicleState {
        name: "X".repeat(300),
        flight: Some(VehicleFlight {
            instruments: Some(VehicleFlightInstruments {
                speed: f32::INFINITY,
                heading: nan,
                altitude: Some(nan),
                radar_altitude: f32::MIN,
                ..Default::default()
            }),
            ..Default::default()
        }),
        shields: Some(VehicleShields { level: nan, faces: vec![nan; 9] }),
        health: Some(nan),
        ..Default::default()
    };
    let weapon = WeaponState { name: "W".repeat(200), ..Default::default() };
    let frames = [
        TelemetryStreamResponse::default(),
        TelemetryStreamResponse {
            vehicle: Some(VehicleFrame { state: Some(VehicleState::default()) }),
            ..Default::default()
        },
        TelemetryStreamResponse {
            vehicle: Some(VehicleFrame { state: Some(broken) }),
            weapons: Some(WeaponsFrame { weapons: vec![weapon; 40], ..Default::default() }),
            ..Default::default()
        },
    ];
    for frame in frames {
        for (dead, stale) in [(false, false), (true, false), (false, true)] {
            draw(&ctx, Ok(&Reading { frame: frame.clone(), contract: None, dead, stale }), None);
        }
    }
}
