//! Starts the window.

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, IconData};
use wingview::app::App;

fn main() -> eframe::Result {
    let demo_at = demo_start(std::env::args().skip(1));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("wingview")
            .with_title("WingView")
            .with_icon(icon())
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([480.0, 270.0]),
        ..Default::default()
    };
    eframe::run_native("WingView", options, Box::new(move |cc| Ok(Box::new(App::new(cc, demo_at)))))
}

/// `--demo` starts the demo, `--demo 60` starts it at second 60.
fn demo_start(mut args: impl Iterator<Item = String>) -> Option<f64> {
    args.find(|arg| arg == "--demo")?;
    let second = args.next().and_then(|text| text.parse::<f64>().ok()).unwrap_or(0.0);
    Some(if second.is_finite() { second.clamp(0.0, 3_600.0) } else { 0.0 })
}

fn icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()
}
