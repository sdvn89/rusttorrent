#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod engine;
mod format;
mod i18n;
mod theme;

use app::TorrentApp;
use config::AppSettings;
use eframe::egui;
use tracing_subscriber::EnvFilter;

fn main() -> eframe::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init();

    let startup_args: Vec<String> = std::env::args().skip(1).collect();
    let settings = AppSettings::load();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1160.0, 720.0])
            .with_min_inner_size([840.0, 520.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "RustTorrent",
        native_options,
        Box::new(move |cc| Ok(Box::new(TorrentApp::new(cc, settings, startup_args)))),
    )
}
