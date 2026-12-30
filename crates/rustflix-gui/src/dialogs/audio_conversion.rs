use eframe::egui::{self, RichText};

use crate::theme::Palette;
use crate::ui_helpers::{primary_button, secondary_button};

const AUDIO_CODECS: &[&str] = &[
    "copy",
    "aac",
    "libfdk_aac",
    "libopus",
    "ac3",
    "eac3",
    "flac",
    "libvorbis",
    "libmp3lame",
    "truehd",
];

const CHANNEL_LAYOUTS: &[&str] = &["No Downmix", "mono", "stereo", "2.1", "5.1", "7.1"];

const AQ_PRESETS: &[(Option<u8>, &str)] = &[
    (None, "Custom Bitrate"),
    (Some(0), "AQ 0 (Highest)"),
    (Some(1), "AQ 1"),
    (Some(2), "AQ 2 (Balanced)"),
    (Some(3), "AQ 3"),
    (Some(4), "AQ 4"),
    (Some(5), "AQ 5 (Smallest)"),
];

pub struct AudioConversionTarget {
    pub track_idx: usize,
    pub label: String,
    pub codec: String,
    pub profile: Option<String>,
    pub aq: Option<u8>,
    pub bitrate: String,
    pub downmix: Option<String>,
}

pub enum AudioConversionAction {
    None,
    Save {
        track_idx: usize,
        codec: String,
        profile: Option<String>,
        aq: Option<u8>,
        bitrate: Option<String>,
        downmix: Option<String>,
    },
    Cancel,
}

pub fn show_audio_conversion_dialog(
    ctx: &egui::Context,
    p: &Palette,
    target: &mut AudioConversionTarget,
) -> AudioConversionAction {
    let mut action = AudioConversionAction::None;
    let mut open = true;
    let mut save_clicked = false;
    let mut cancel_clicked = false;

    egui::Window::new(format!("Audio Conversion — {}", target.label))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .show(ctx, |ui| {
            egui::Grid::new("audio_conv_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Codec").color(p.muted));
                    let codec_lbl = if target.codec.is_empty() {
                        "copy"
                    } else {
                        target.codec.as_str()
                    };
                    egui::ComboBox::from_id_salt("ac_codec")
                        .width(180.0)
                        .selected_text(codec_lbl)
                        .show_ui(ui, |ui| {
                            for &c in AUDIO_CODECS {
                                let val = if c == "copy" { "" } else { c };
                                if ui
                                    .selectable_label(target.codec == val, c)
                                    .clicked()
                                {
                                    target.codec = val.to_string();
                                }
                            }
                        });
                    ui.end_row();

                    if matches!(target.codec.as_str(), "aac" | "libfdk_aac") {
                        ui.label(RichText::new("AAC Profile").color(p.muted));
                        let prof_lbl = target.profile.as_deref().unwrap_or("default");
                        egui::ComboBox::from_id_salt("ac_profile")
                            .width(180.0)
                            .selected_text(prof_lbl)
                            .show_ui(ui, |ui| {
                                for opt in ["default", "aac_low", "aac_he", "aac_he_v2"] {
                                    let val = if opt == "default" {
                                        None
                                    } else {
                                        Some(opt.to_string())
                                    };
                                    if ui
                                        .selectable_label(target.profile == val, opt)
                                        .clicked()
                                    {
                                        target.profile = val;
                                    }
                                }
                            });
                        ui.end_row();
                    }

                    if !target.codec.is_empty() {
                        ui.label(RichText::new("Audio Quality").color(p.muted));
                        let aq_lbl = AQ_PRESETS
                            .iter()
                            .find(|(v, _)| *v == target.aq)
                            .map(|(_, l)| *l)
                            .unwrap_or("Custom Bitrate");
                        egui::ComboBox::from_id_salt("ac_aq")
                            .width(180.0)
                            .selected_text(aq_lbl)
                            .show_ui(ui, |ui| {
                                for &(val, lbl) in AQ_PRESETS {
                                    if ui.selectable_label(target.aq == val, lbl).clicked() {
                                        target.aq = val;
                                    }
                                }
                            });
                        ui.end_row();

                        if target.aq.is_none() {
                            ui.label(RichText::new("Bitrate").color(p.muted));
                            ui.add_sized(
                                [180.0, 22.0],
                                egui::TextEdit::singleline(&mut target.bitrate)
                                    .hint_text("e.g. 192k, 320k, 640k"),
                            );
                            ui.end_row();
                        }

                        ui.label(RichText::new("Channel Layout").color(p.muted));
                        let dm_lbl = target.downmix.as_deref().unwrap_or("No Downmix");
                        egui::ComboBox::from_id_salt("ac_downmix")
                            .width(180.0)
                            .selected_text(dm_lbl)
                            .show_ui(ui, |ui| {
                                for &opt in CHANNEL_LAYOUTS {
                                    let val = if opt == "No Downmix" {
                                        None
                                    } else {
                                        Some(opt.to_string())
                                    };
                                    if ui
                                        .selectable_label(target.downmix == val, opt)
                                        .clicked()
                                    {
                                        target.downmix = val;
                                    }
                                }
                            });
                        ui.end_row();
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_button(ui, p, "Save").clicked() {
                    save_clicked = true;
                }
                if secondary_button(ui, p, "Cancel").clicked() {
                    cancel_clicked = true;
                }
            });
        });

    if save_clicked {
        action = AudioConversionAction::Save {
            track_idx: target.track_idx,
            codec: target.codec.clone(),
            profile: target.profile.clone(),
            aq: target.aq,
            bitrate: if target.aq.is_none() && !target.bitrate.trim().is_empty() {
                Some(target.bitrate.trim().to_string())
            } else {
                None
            },
            downmix: target.downmix.clone(),
        };
    } else if cancel_clicked || !open {
        action = AudioConversionAction::Cancel;
    }

    action
}
