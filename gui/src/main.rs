#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
mod app;
mod config;
mod data_loader;
mod helpers;
mod lod;
mod toast;
mod types;
mod utils;
use crate::app::WaveformApp;
use crate::utils::{load_app_icon, setup_chinese_font};

fn main() -> Result<(), eframe::Error> {
    let (config, _) = crate::config::AppConfig::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_title("波形查看回放")
            .with_icon(load_app_icon())
            .with_decorations(true)
            .with_transparent(false)
            .with_fullscreen(config.fullscreen),
        ..Default::default()
    };
    eframe::run_native(
        "Waveform Viewer",
        options,
        Box::new(|cc| {
            setup_chinese_font(&cc.egui_ctx);
            Ok(Box::new(WaveformApp::new(cc)))
        }),
    )
}
