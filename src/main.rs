#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod model;
mod network;
mod platform;
mod ui;

use crate::platform::system::{acquire_single_instance, attach_parent_console};
use crate::ui::tokens::build_app_icon;
use crate::ui::QuickIpApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match cli::parse_cli_args(&args) {
        Ok(Some(cmd)) => {
            attach_parent_console();
            let code = cli::execute(cmd);
            std::process::exit(code);
        }
        Err(err) => {
            attach_parent_console();
            eprintln!("参数错误：{err}");
            std::process::exit(1);
        }
        Ok(None) => {}
    }

    let _single_instance = match acquire_single_instance() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let start_in_tray = args.iter().any(|a| a.eq_ignore_ascii_case("--tray"));

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("QuickIP")
            .with_icon(build_app_icon())
            .with_decorations(true)
            .with_transparent(cfg!(windows))
            .with_inner_size([1000.0, 660.0])
            .with_min_inner_size([860.0, 580.0]),
        ..Default::default()
    };

    eframe::run_native(
        "QuickIP",
        native_options,
        Box::new(move |cc| Ok(Box::new(QuickIpApp::new(cc, start_in_tray)))),
    )
}
