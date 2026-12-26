//! Starts the window.

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, IconData};
use wingview::{app::App, sound::Speakers, update};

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
    eframe::run_native(
        "WingView",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, demo_at, Box::new(Speakers));
            app.look_for_updates(update::ask);
            Ok(Box::new(app))
        }),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_start_is_read_from_the_arguments() {
        let start = |args: &str| demo_start(args.split_whitespace().map(str::to_owned));
        assert_eq!(start(""), None);
        assert_eq!(start("--other 60"), None);
        assert_eq!(start("--demo"), Some(0.0));
        assert_eq!(start("--demo 60"), Some(60.0));
        assert_eq!(start("--demo -5"), Some(0.0));
        assert_eq!(start("--demo inf"), Some(0.0));
        assert_eq!(start("--demo 1e9"), Some(3_600.0));
        assert_eq!(start("--demo soon"), Some(0.0));
    }

    #[test]
    fn the_icon_can_be_read() {
        assert!(icon().width > 0);
    }
}
