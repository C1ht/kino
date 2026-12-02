// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod config;
mod images;
mod jf;
mod mpv;
mod player;
mod task;
mod ui;
mod video;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_title("Kino")
            .with_app_id("kino")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Kino", opts, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
