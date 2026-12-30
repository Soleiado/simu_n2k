//! Simulateur NMEA 2000 — interface graphique (egui).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod n2k;
mod sim;
mod transport;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([920.0, 540.0])
            .with_title("Simulateur NMEA 2000 — Actisense NGX-1"),
        ..Default::default()
    };
    eframe::run_native(
        "Simulateur NMEA 2000",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
