use std::path::PathBuf;

use eframe::egui::{self, RichText};
use rustflix_core::config::Config;

use crate::theme::Palette;

#[derive(Debug, Clone, Default)]
pub struct BatchFileEntry {
    pub path: PathBuf,
    pub resolution: String,
    pub codec: String,
}

pub enum MultipleFilesAction {
    None,
    AddFiles,
    PickOutputDir,
    EnqueueAll,
}

pub fn show_multiple_files_dialog(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    config: &mut Config,
    files: &mut Vec<BatchFileEntry>,
    output_dir: &mut String,
) -> MultipleFilesAction {
    let mut action = MultipleFilesAction::None;
    let mut still_open = *open;

    egui::Window::new("Multiple Files (Batch)")
        .open(&mut still_open)
        .default_width(640.0)
        .default_height(420.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Add Videos...").clicked() {
                    action = MultipleFilesAction::AddFiles;
                }
                if ui.button("Clear List").clicked() {
                    files.clear();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let profile_names: Vec<String> = config.profiles.keys().cloned().collect();
                    egui::ComboBox::from_id_salt("batch_profile_combo")
                        .width(160.0)
                        .selected_text(&config.selected_profile)
                        .show_ui(ui, |ui| {
                            for name in &profile_names {
                                ui.selectable_value(
                                    &mut config.selected_profile,
                                    name.clone(),
                                    name,
                                );
                            }
                        });
                    ui.label(RichText::new("Profile:").color(p.muted));
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Output Folder:").color(p.muted));
                ui.add_sized(
                    [(ui.available_width() - 90.0).max(160.0), 22.0],
                    egui::TextEdit::singleline(output_dir),
                );
                if ui.button("Browse...").clicked() {
                    action = MultipleFilesAction::PickOutputDir;
                }
            });

            ui.separator();

            if files.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(40.0);
                    ui.label(
                        RichText::new("No files added. Click 'Add Videos...' to build a batch.")
                            .color(p.muted),
                    );
                });
            } else {
                let mut remove_idx: Option<usize> = None;
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        egui::Grid::new("batch_files_grid")
                            .num_columns(4)
                            .striped(true)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("File").strong());
                                ui.label(RichText::new("Resolution").strong());
                                ui.label(RichText::new("Codec").strong());
                                ui.label("");
                                ui.end_row();

                                for (idx, item) in files.iter().enumerate() {
                                    let name = item
                                        .path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("?");
                                    ui.label(name)
                                        .on_hover_text(item.path.to_string_lossy());
                                    ui.label(&item.resolution);
                                    ui.label(&item.codec);
                                    if ui.small_button("X").clicked() {
                                        remove_idx = Some(idx);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                if let Some(i) = remove_idx {
                    files.remove(i);
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} file(s)", files.len())).color(p.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(!files.is_empty(), egui::Button::new("Add All to Queue"))
                        .clicked()
                    {
                        action = MultipleFilesAction::EnqueueAll;
                    }
                });
            });
        });

    *open = still_open;
    action
}
