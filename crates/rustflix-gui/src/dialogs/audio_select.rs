use eframe::egui::{self, RichText};
use rustflix_core::models::video::Video;

use crate::theme::Palette;

#[derive(Debug, Clone, Default)]
pub struct AudioSelectState {
    pub open: bool,
    pub lang_filter: String,
    pub codec_preset: String,
    pub downmix_preset: String,
}

impl AudioSelectState {
    pub fn new() -> Self {
        Self {
            open: false,
            lang_filter: String::new(),
            codec_preset: "copy".to_string(),
            downmix_preset: "No Downmix".to_string(),
        }
    }
}

/// Guided audio track selection dialog mirroring FastFlix's `audio_select.py`.
pub fn show_audio_select_dialog(
    ctx: &egui::Context,
    p: &Palette,
    state: &mut AudioSelectState,
    video: Option<&mut Video>,
) -> bool {
    if !state.open {
        return false;
    }
    let mut dirty = false;
    let mut still_open = state.open;

    egui::Window::new("Audio Track Selector")
        .open(&mut still_open)
        .default_width(520.0)
        .default_height(340.0)
        .show(ctx, |ui| {
            let Some(v) = video else {
                ui.label(RichText::new("No video loaded.").color(p.muted));
                return;
            };

            ui.horizontal(|ui| {
                ui.label("Language filter:");
                ui.add_sized([90.0, 22.0], egui::TextEdit::singleline(&mut state.lang_filter));
                if ui.button("Select Matching").clicked() {
                    let needle = state.lang_filter.trim().to_lowercase();
                    for t in &mut v.audio_tracks {
                        t.enabled = needle.is_empty() || t.language.to_lowercase().contains(&needle);
                    }
                    dirty = true;
                }
                if ui.button("Enable All").clicked() {
                    for t in &mut v.audio_tracks {
                        t.enabled = true;
                    }
                    dirty = true;
                }
                if ui.button("Disable All").clicked() {
                    for t in &mut v.audio_tracks {
                        t.enabled = false;
                    }
                    dirty = true;
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Bulk codec:");
                egui::ComboBox::from_id_salt("audio_sel_codec")
                    .selected_text(&state.codec_preset)
                    .show_ui(ui, |ui| {
                        for c in ["copy", "aac", "libopus", "ac3", "eac3", "flac"] {
                            ui.selectable_value(&mut state.codec_preset, c.to_string(), c);
                        }
                    });
                ui.label("Downmix:");
                egui::ComboBox::from_id_salt("audio_sel_downmix")
                    .selected_text(&state.downmix_preset)
                    .show_ui(ui, |ui| {
                        for dm in ["No Downmix", "stereo", "5.1", "7.1", "mono"] {
                            ui.selectable_value(&mut state.downmix_preset, dm.to_string(), dm);
                        }
                    });
                if ui.button("Apply to Enabled").clicked() {
                    for t in &mut v.audio_tracks {
                        if t.enabled {
                            t.conversion_codec = if state.codec_preset == "copy" {
                                "none".to_string()
                            } else {
                                state.codec_preset.clone()
                            };
                            t.downmix = if state.downmix_preset == "No Downmix" {
                                None
                            } else {
                                Some(state.downmix_preset.clone())
                            };
                        }
                    }
                    dirty = true;
                }
            });

            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for t in &mut v.audio_tracks {
                        let label = format!(
                            "#{} [{}] {} ({} ch) {}",
                            t.index, t.language, t.codec, t.channels, t.title
                        );
                        dirty |= ui.checkbox(&mut t.enabled, label).changed();
                    }
                });
        });

    state.open = still_open;
    dirty
}
