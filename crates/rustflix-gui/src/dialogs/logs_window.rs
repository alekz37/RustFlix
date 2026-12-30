use std::path::Path;

use eframe::egui::{self, RichText};

use crate::theme::Palette;

#[derive(Debug, Default)]
pub struct LogsWindowState {
    pub open: bool,
    pub filter: String,
}

/// Dedicated pop-out Logs viewer mirroring FastFlix's `widgets/logs.py`.
pub fn show_logs_window(
    ctx: &egui::Context,
    p: &Palette,
    state: &mut LogsWindowState,
    logs: &mut Vec<String>,
    logs_dir: &Path,
) {
    if !state.open {
        return;
    }
    let mut still_open = state.open;

    egui::Window::new("RustFlix Logs")
        .open(&mut still_open)
        .default_width(780.0)
        .default_height(460.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Filter:").color(p.muted));
                ui.add_sized([220.0, 22.0], egui::TextEdit::singleline(&mut state.filter));
                if ui.button("Copy All").clicked() {
                    ctx.copy_text(logs.join("\n"));
                }
                if ui.button("Clear").clicked() {
                    logs.clear();
                }
                if ui.button("Open Logs Folder").clicked() {
                    let _ = open::that(logs_dir);
                }
            });
            ui.separator();

            let needle = state.filter.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in logs.iter() {
                        if needle.is_empty() || line.to_lowercase().contains(&needle) {
                            ui.monospace(line);
                        }
                    }
                });
        });

    state.open = still_open;
}
