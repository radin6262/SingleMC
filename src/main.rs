#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod app;
mod curseforge;
mod fabric;
mod http;
mod instances;
mod java;
mod launch;
mod modpack;
mod modrinth;
mod mojang;
mod neoforge;
mod quilt;
mod paths;
mod settings;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([880.0, 560.0])
            .with_title("SingleMC"),
        ..Default::default()
    };
    eframe::run_native(
        "SingleMC",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
