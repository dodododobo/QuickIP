#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod network;
mod platform;
mod ui;

use crate::platform::system::acquire_single_instance;
use crate::ui::QuickIpApp;

fn main() -> eframe::Result<()> {
    let _single_instance = match acquire_single_instance() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let start_in_tray = std::env::args().any(|a| a.eq_ignore_ascii_case("--tray"));

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("QuickIP v2.0")
            .with_inner_size([1080.0, 700.0])
            .with_min_inner_size([860.0, 560.0])
            .with_decorations(false)
            .with_transparent(true),
        ..Default::default()
    };

    eframe::run_native(
        "QuickIP v2.0",
        native_options,
        Box::new(move |cc| Ok(Box::new(QuickIpApp::new(cc, start_in_tray)))),
    )
}
