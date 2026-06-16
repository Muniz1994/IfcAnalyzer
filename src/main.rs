#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ifc_parser;
mod models;

use app::IfcAnalyzerApp;
use std::io::Cursor;
use std::sync::Arc;

const APP_ICON_BYTES: &[u8] = include_bytes!("../assets/icons/iconifc.ico");

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    let icon_dir = ico::IconDir::read(Cursor::new(APP_ICON_BYTES)).ok()?;
    let image = icon_dir
        .entries()
        .iter()
        .max_by_key(|entry| u64::from(entry.width()) * u64::from(entry.height()))?
        .decode()
        .ok()?;
    let width = image.width();
    let height = image.height();

    Some(Arc::new(egui::IconData {
        rgba: image.rgba_data().to_vec(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(load_app_icon().unwrap_or_else(|| Arc::new(egui::IconData::default())))
            .with_inner_size([800.0, 600.0])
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
