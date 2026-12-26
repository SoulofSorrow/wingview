//! Draws every state of the overview in many window sizes, to catch panics from odd layouts or values.

mod common;

use common::Screen;
use eframe::egui::{self, Rect, Vec2, pos2};
use sc_telemetry_proto::v1::{
    TelemetryStreamResponse, VehicleFlight, VehicleFlightInstruments, VehicleFrame, VehicleShields, VehicleState,
    WeaponState, WeaponsFrame,
};
use wingview::{
    alerts::Alert,
    demo, hud,
    layout::Panel,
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
        let scene = Scene { reading, alert, on_tablet: &[], demo: false, covered: false, update: None, pulse: 0.5 };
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
            draw(&ctx, Ok(&Reading { frame: frame.clone(), contract: None, dead, downs: 0, stale }), None);
        }
    }
}

/// The titles that are on the screen while the tablet shows these panels.
fn titles(second: f64, on_tablet: &[Panel]) -> Vec<Panel> {
    let ctx = context();
    let size = egui::vec2(1920.0, 1080.0);
    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)), ..Default::default() };
    let reading = demo::reading(second);
    let scene =
        Scene { reading: Ok(&reading), alert: None, on_tablet, demo: false, covered: false, update: None, pulse: 0.5 };
    let mut output = ctx.run_ui(input, |ui| overview::draw(ui.painter(), ui.max_rect(), &scene));
    output.textures_delta.clear();
    let screen = Screen::new(&output.shapes);
    assert_eq!(screen.shows("ALLES AUF DEM TABLET"), second > 90.0 && on_tablet.contains(&Panel::Vitals));
    assert_eq!(screen.shows("FPS"), !on_tablet.contains(&Panel::Tech));
    // In the panel of warnings the lamps for power and weapons have the names of other panels.
    Panel::ABOARD.into_iter().filter(|panel| screen.is_title(&panel.label().to_uppercase())).collect()
}

#[test]
fn panels_on_the_tablet_are_left_out() {
    assert_eq!(titles(10.0, &[]), Panel::ABOARD);
    let left = titles(10.0, &[Panel::Ship, Panel::Weapons, Panel::Power, Panel::Tech]);
    let expected =
        Panel::ABOARD.into_iter().filter(|panel| !matches!(panel, Panel::Ship | Panel::Weapons | Panel::Power));
    assert_eq!(left, expected.collect::<Vec<_>>());
    assert_eq!(titles(100.0, &[]).len(), 4);
    assert_eq!(titles(100.0, &Panel::ON_FOOT), []);
}
