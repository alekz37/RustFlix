#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bg_tasks;
mod dialogs;
mod encoder_icons;
mod i18n;
mod icons;
mod panels;
mod theme;
mod ui_helpers;

#[cfg(test)]
mod gui_tests;

use app::RustFlixApp;
use eframe::egui;

fn detect_portable_mode() -> bool {
    if std::env::args().any(|a| a == "--portable" || a == "-p") {
        return true;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.txt").is_file() {
                return true;
            }
        }
    }
    false
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/rustflix_icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let portable_mode = detect_portable_mode();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 780.0])
        .with_min_inner_size([960.0, 560.0])
        .with_drag_and_drop(true);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "RustFlix",
        options,
        Box::new(move |cc| Ok(Box::new(RustFlixApp::new(cc, portable_mode)))),
    )
}
