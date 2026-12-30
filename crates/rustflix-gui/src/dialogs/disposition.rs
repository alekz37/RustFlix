use std::collections::BTreeMap;

use eframe::egui::{self, RichText};

use crate::theme::Palette;
use crate::ui_helpers::{primary_button, secondary_button};

const EXTRA_DISPOSITIONS: &[(&str, &str)] = &[
    ("comment", "Commentary"),
    ("lyrics", "Lyrics"),
    ("karaoke", "Karaoke"),
    ("original", "Original"),
    ("hearing_impaired", "Hearing Impaired"),
    ("visual_impaired", "Visual Impaired"),
    ("descriptions", "Descriptions"),
    ("dub", "Dub"),
    ("clean_effects", "Clean Effects"),
];

pub struct DispositionTarget {
    pub is_audio: bool,
    pub track_idx: usize,
    pub label: String,
    pub dispositions: BTreeMap<String, bool>,
}

pub enum DispositionAction {
    None,
    Apply {
        is_audio: bool,
        track_idx: usize,
        dispositions: BTreeMap<String, bool>,
    },
    Cancel,
}

pub fn show_disposition_dialog(
    ctx: &egui::Context,
    p: &Palette,
    target: &mut DispositionTarget,
) -> DispositionAction {
    let mut action = DispositionAction::None;
    let mut open = true;

    egui::Window::new(format!("Disposition — {}", target.label))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .show(ctx, |ui| {
            let mut default_flag = *target.dispositions.get("default").unwrap_or(&false);
            let mut forced_flag = *target.dispositions.get("forced").unwrap_or(&false);

            ui.horizontal(|ui| {
                if ui.checkbox(&mut default_flag, "Default").changed() {
                    target
                        .dispositions
                        .insert("default".to_string(), default_flag);
                }
                ui.add_space(12.0);
                if ui.checkbox(&mut forced_flag, "Forced").changed() {
                    target
                        .dispositions
                        .insert("forced".to_string(), forced_flag);
                }
            });

            ui.separator();
            ui.label(
                RichText::new("Extra Disposition (optional)")
                    .size(12.0)
                    .color(p.muted),
            );

            let current_extra = EXTRA_DISPOSITIONS
                .iter()
                .find(|(k, _)| *target.dispositions.get(*k).unwrap_or(&false))
                .map(|(k, _)| *k)
                .unwrap_or("none");
            let mut selected_extra = current_extra.to_string();

            ui.radio_value(&mut selected_extra, "none".to_string(), "No Extra");
            egui::Grid::new("disposition_extras_grid")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for (idx, (key, label)) in EXTRA_DISPOSITIONS.iter().enumerate() {
                        ui.radio_value(&mut selected_extra, (*key).to_string(), *label);
                        if idx % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });

            if selected_extra != current_extra {
                for (key, _) in EXTRA_DISPOSITIONS {
                    target.dispositions.insert((*key).to_string(), false);
                }
                if selected_extra != "none" {
                    target.dispositions.insert(selected_extra, true);
                }
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, p, "Set").clicked() {
                    action = DispositionAction::Apply {
                        is_audio: target.is_audio,
                        track_idx: target.track_idx,
                        dispositions: target.dispositions.clone(),
                    };
                }
                if secondary_button(ui, p, "Cancel").clicked() {
                    action = DispositionAction::Cancel;
                }
            });
        });

    if !open && matches!(action, DispositionAction::None) {
        action = DispositionAction::Cancel;
    }
    action
}
