#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ifc_parser;
mod models;

use app::IfcAnalyzerApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("IFC Analyzer"),
        ..Default::default()
    };

    eframe::run_native(
        "IFC Analyzer",
        options,
        Box::new(|cc| Ok(Box::new(IfcAnalyzerApp::new(cc)))),
    )
}
