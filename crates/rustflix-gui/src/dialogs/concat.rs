use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::icons::{icon_button, Icon};
use crate::theme::Palette;
use crate::ui_helpers::{card_frame, primary_button, secondary_button, subtle_frame};

pub enum ConcatAction {
    None,
    CreateAndLoad(PathBuf),
}

pub fn show_concat_dialog(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    files: &mut Vec<PathBuf>,
    error: &mut Option<String>,
) -> ConcatAction {
    let mut action = ConcatAction::None;
    let mut still_open = *open;
    let mut close_clicked = false;

    egui::Window::new("Concatenate Videos")
        .open(&mut still_open)
        .resizable(true)
        .default_width(560.0)
        .default_height(380.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Select multiple videos with matching codec/resolution to join via FFmpeg concat demuxer.",
                )
                .size(12.0)
                .color(p.muted),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                if secondary_button(ui, p, "Add Files...").clicked() {
                    if let Some(picked) = rfd::FileDialog::new().pick_files() {
                        files.extend(picked);
                        *error = None;
                    }
                }
                if !files.is_empty() && secondary_button(ui, p, "Clear List").clicked() {
                    files.clear();
                    *error = None;
                }
            });

            ui.add_space(6.0);

            if files.is_empty() {
                card_frame(p).show(ui, |ui| {
                    ui.label(RichText::new("No files added yet.").color(p.muted));
                });
            } else {
                let mut swap: Option<(usize, usize)> = None;
                let mut remove: Option<usize> = None;
                let len = files.len();

                egui::ScrollArea::vertical()
                    .id_salt("concat_files_scroll")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        for (i, path) in files.iter().enumerate() {
                            subtle_frame(p).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_enabled_ui(i > 0, |ui| {
                                        if icon_button(
                                            ui,
                                            Icon::ArrowUp,
                                            "Move up",
                                            egui::vec2(20.0, 20.0),
                                            p.text,
                                            p.surface,
                                            egui::Stroke::new(1.0_f32, p.border),
                                        )
                                        .clicked()
                                            && i > 0
                                        {
                                            swap = Some((i, i - 1));
                                        }
                                    });
                                    ui.add_enabled_ui(i + 1 < len, |ui| {
                                        if icon_button(
                                            ui,
                                            Icon::ArrowDown,
                                            "Move down",
                                            egui::vec2(20.0, 20.0),
                                            p.text,
                                            p.surface,
                                            egui::Stroke::new(1.0_f32, p.border),
                                        )
                                        .clicked()
                                            && i + 1 < len
                                        {
                                            swap = Some((i, i + 1));
                                        }
                                    });
                                    ui.label(
                                        RichText::new(format!("{}. {}", i + 1, path.display()))
                                            .size(12.0)
                                            .color(p.text),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Remove").clicked() {
                                                remove = Some(i);
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(2.0);
                        }
                    });

                if let Some((a, b)) = swap {
                    files.swap(a, b);
                }
                if let Some(idx) = remove {
                    files.remove(idx);
                }
            }

            if let Some(ref err) = error {
                ui.add_space(4.0);
                ui.colored_label(p.danger, err);
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let can_create = files.len() >= 2;
                if ui
                    .add_enabled_ui(can_create, |ui| primary_button(ui, p, "Create & Load"))
                    .inner
                    .clicked()
                {
                    if let Some(save_path) = rfd::FileDialog::new()
                        .add_filter("Concat List", &["txt", "concat"])
                        .set_file_name("concat_list.txt")
                        .save_file()
                    {
                        let mut content = String::new();
                        for path in files.iter() {
                            let escaped = path
                                .to_string_lossy()
                                .replace('\\', "/")
                                .replace('\'', "'\\''");
                            content.push_str(&format!("file '{escaped}'\n"));
                        }
                        match std::fs::write(&save_path, content) {
                            Ok(()) => {
                                *error = None;
                                action = ConcatAction::CreateAndLoad(save_path);
                            }
                            Err(e) => {
                                *error = Some(format!("Failed to write concat file: {e}"));
                            }
                        }
                    }
                }
                if secondary_button(ui, p, "Close").clicked() {
                    close_clicked = true;
                }
            });
        });

    if close_clicked {
        still_open = false;
    }
    *open = still_open;
    action
}
