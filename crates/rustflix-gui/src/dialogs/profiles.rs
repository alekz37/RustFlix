use eframe::egui::{self, RichText};
use rustflix_core::config::Config;
use rustflix_core::models::encoders::EncoderSettings;
use rustflix_core::models::profiles::{AudioMatch, MatchItem, MatchType, Profile};

use crate::theme::Palette;
use crate::ui_helpers::{primary_button, subtle_frame};

pub fn show_profiles_dialog(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    config: &mut Config,
    new_profile_name: &mut String,
    current_encoder: Option<&EncoderSettings>,
) {
    let mut still_open = *open;

    egui::Window::new("Manage Profiles")
        .open(&mut still_open)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [220.0, 22.0],
                    egui::TextEdit::singleline(new_profile_name).hint_text("New profile name"),
                );
                if primary_button(ui, p, "Save Current as Profile").clicked() {
                    let name = new_profile_name.trim().to_string();
                    if !name.is_empty() {
                        let profile = Profile {
                            encoder: current_encoder
                                .map(|e| e.name().to_string())
                                .unwrap_or_else(|| "HEVC (x265)".to_string()),
                            encoder_settings: current_encoder.cloned(),
                            ..Profile::default()
                        };
                        config.profiles.insert(name.clone(), profile);
                        config.selected_profile = name;
                        new_profile_name.clear();
                        let _ = config.save();
                    }
                }
            });
            ui.separator();

            let names: Vec<String> = config.profiles.keys().cloned().collect();
            let mut to_delete: Option<String> = None;

            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    for name in &names {
                        let selected = *name == config.selected_profile;
                        subtle_frame(p).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .selectable_label(selected, RichText::new(name).strong())
                                    .clicked()
                                {
                                    config.selected_profile = name.clone();
                                }
                                if let Some(prof) = config.profiles.get(name) {
                                    ui.label(RichText::new(&prof.encoder).color(p.muted));
                                    ui.label(RichText::new(&prof.output_type).color(p.muted));
                                }
                                if names.len() > 1 && ui.small_button("Delete").clicked() {
                                    to_delete = Some(name.clone());
                                }
                            });
                        });
                    }
                });

            if let Some(del) = to_delete {
                config.profiles.remove(&del);
                if config.selected_profile == del {
                    if let Some(first) = config.profiles.keys().next().cloned() {
                        config.selected_profile = first;
                    }
                }
                let _ = config.save();
            }

            if let Some(prof) = config.profiles.get_mut(&config.selected_profile) {
                ui.separator();
                ui.strong(format!("Editing: {}", config.selected_profile));
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut prof.auto_crop, "Auto Crop");
                    ui.checkbox(&mut prof.remove_hdr, "Remove HDR");
                    ui.checkbox(&mut prof.remove_metadata, "Remove Metadata");
                    ui.checkbox(&mut prof.copy_chapters, "Copy Chapters");
                });
                ui.horizontal(|ui| {
                    ui.label("Audio Rules:");
                    if ui.small_button("+ Add Rule").clicked() {
                        prof.audio_filters.push(AudioMatch {
                            match_type: MatchType::All,
                            match_item: MatchItem::Language,
                            match_input: "eng".to_string(),
                            ..AudioMatch::default()
                        });
                    }
                });
                let mut remove_rule: Option<usize> = None;
                for (i, rule) in prof.audio_filters.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("#{}:", i + 1));
                        ui.add_sized(
                            [80.0, 20.0],
                            egui::TextEdit::singleline(&mut rule.match_input),
                        );
                        let mut conv = rule.conversion.clone().unwrap_or_default();
                        if ui
                            .add_sized(
                                [80.0, 20.0],
                                egui::TextEdit::singleline(&mut conv).hint_text("codec"),
                            )
                            .changed()
                        {
                            rule.conversion = if conv.trim().is_empty() {
                                None
                            } else {
                                Some(conv)
                            };
                        }
                        let mut br = rule.bitrate.clone().unwrap_or_default();
                        if ui
                            .add_sized(
                                [70.0, 20.0],
                                egui::TextEdit::singleline(&mut br).hint_text("bitrate"),
                            )
                            .changed()
                        {
                            rule.bitrate = if br.trim().is_empty() { None } else { Some(br) };
                        }
                        if ui.small_button("X").clicked() {
                            remove_rule = Some(i);
                        }
                    });
                }
                if let Some(idx) = remove_rule {
                    prof.audio_filters.remove(idx);
                }

                ui.add_space(6.0);
                if ui.button("Save Changes").clicked() {
                    let _ = config.save();
                }
            }
        });

    *open = still_open;
}
