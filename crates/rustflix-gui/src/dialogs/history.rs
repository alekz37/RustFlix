use std::path::PathBuf;

use eframe::egui::{self, RichText};
use rustflix_core::models::encoders::EncoderSettings;
use rustflix_core::models::history::HistoryEntry;

use crate::theme::Palette;
use crate::ui_helpers::{pill_badge, subtle_frame};

pub enum HistoryAction {
    None,
    Reapply(Box<EncoderSettings>),
    OpenFolder(PathBuf),
    ClearAll,
}

pub fn show_history_dialog(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    entries: &[HistoryEntry],
) -> HistoryAction {
    let mut still_open = *open;
    let mut action = HistoryAction::None;

    egui::Window::new("Encoding History")
        .open(&mut still_open)
        .resizable(true)
        .default_width(640.0)
        .default_height(400.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} entries", entries.len())).color(p.muted));
                if !entries.is_empty() && ui.small_button("Clear History").clicked() {
                    action = HistoryAction::ClearAll;
                }
            });
            ui.separator();

            if entries.is_empty() {
                ui.label(RichText::new("No encoding history recorded yet.").color(p.muted));
                return;
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for entry in entries {
                    subtle_frame(p).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if entry.success {
                                pill_badge(ui, "OK", p.success, p.success_bg);
                            } else {
                                pill_badge(ui, "Failed", p.danger, p.danger_bg);
                            }
                            ui.strong(&entry.encoder_name);
                            ui.label(RichText::new(&entry.resolution).color(p.muted));
                            ui.label(
                                RichText::new(&entry.encoder_settings_summary)
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        });
                        ui.label(RichText::new(&entry.output).size(11.5).color(p.muted));
                        ui.horizontal(|ui| {
                            if ui.small_button("Re-apply Settings").clicked() {
                                action = HistoryAction::Reapply(Box::new(
                                    entry.encoder_settings.clone(),
                                ));
                            }
                            if let Some(parent) = PathBuf::from(&entry.output).parent() {
                                if !parent.as_os_str().is_empty()
                                    && ui.small_button("Open Folder").clicked()
                                {
                                    action = HistoryAction::OpenFolder(parent.to_path_buf());
                                }
                            }
                        });
                    });
                    ui.add_space(3.0);
                }
            });
        });

    *open = still_open;
    action
}
