#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod config;
mod dependencies;
mod downloader;
mod ffmpeg;
mod language;
mod metadata;
mod models;
mod presets;
mod process;
mod timecode;
mod ui;
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([780., 690.])
            .with_min_inner_size([610., 520.]),
        ..Default::default()
    };
    eframe::run_native(
        "Media Downloader",
        options,
        Box::new(|cc| {
            ui::style(&cc.egui_ctx);
            Ok(Box::new(app::App::default()))
        }),
    )
}
