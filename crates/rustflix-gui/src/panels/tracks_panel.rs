use eframe::egui::{self, RichText};
use rustflix_core::models::tracks::{AttachmentTrack, SubtitleKind, SubtitleTrack};
use rustflix_core::models::video::Video;

use crate::icons::{icon_button, Icon};
use crate::theme::Palette;
use crate::ui_helpers::{card_frame, pill_badge, section_header, subtle_frame};

fn renumber_outdex(video: &mut Video) {
    for (i, a) in video.audio_tracks.iter_mut().enumerate() {
        a.outdex = i + 1;
    }
    let audio_count = video.audio_tracks.len();
    for (i, s) in video.subtitle_tracks.iter_mut().enumerate() {
        s.outdex = 1 + audio_count + i;
    }
}

pub enum TracksAction {
    None,
    EditDisposition {
        is_audio: bool,
        track_idx: usize,
        label: String,
    },
    EditAudioConversion {
        track_idx: usize,
        label: String,
    },
    ExtractSubtitle {
        track_idx: usize,
    },
    OcrSubtitle {
        track_idx: usize,
    },
}

fn parse_subtitle_filename_metadata(filename: &str) -> (String, bool) {
    let lower = filename.to_lowercase();
    let forced = lower.contains(".forced.") || lower.ends_with("_forced") || lower.contains(" forced");
    let lang = if lower.contains(".ita.") || lower.contains(".it.") {
        "ita"
    } else if lower.contains(".eng.") || lower.contains(".en.") {
        "eng"
    } else if lower.contains(".fra.") || lower.contains(".fre.") || lower.contains(".fr.") {
        "fre"
    } else if lower.contains(".spa.") || lower.contains(".es.") {
        "spa"
    } else if lower.contains(".deu.") || lower.contains(".ger.") || lower.contains(".de.") {
        "ger"
    } else if lower.contains(".jpn.") || lower.contains(".ja.") {
        "jpn"
    } else {
        ""
    };
    (lang.to_string(), forced)
}

pub fn show_audio_panel(ui: &mut egui::Ui, p: &Palette, video: &mut Video) -> (bool, TracksAction) {
    let mut changed = false;
    let mut action = TracksAction::None;

    ui.horizontal(|ui| {
        if ui.small_button("Select All").clicked() {
            for t in &mut video.audio_tracks {
                t.enabled = true;
            }
            changed = true;
        }
        if ui.small_button("Deselect All").clicked() {
            for t in &mut video.audio_tracks {
                t.enabled = false;
            }
            changed = true;
        }
    });
    ui.add_space(4.0);

    if video.audio_tracks.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(RichText::new("No audio tracks detected in source.").color(p.muted));
        });
        return (changed, action);
    }

    let mut swap: Option<(usize, usize)> = None;
    let mut dup_idx: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;
    let track_count = video.audio_tracks.len();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, track) in video.audio_tracks.iter_mut().enumerate() {
            subtle_frame(p).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut track.enabled, "").changed();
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
                    ui.add_enabled_ui(i + 1 < track_count, |ui| {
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
                            && i + 1 < track_count
                        {
                            swap = Some((i, i + 1));
                        }
                    });
                    ui.label(RichText::new(&track.friendly_info).strong().color(p.text));
                    if !track.original {
                        pill_badge(ui, "dup", p.accent, p.info_bg);
                    }

                    let mut codec = if track.conversion_codec.is_empty() {
                        "copy".to_string()
                    } else {
                        track.conversion_codec.clone()
                    };
                    egui::ComboBox::from_id_salt(format!("audio_codec_{i}"))
                        .width(96.0)
                        .selected_text(&codec)
                        .show_ui(ui, |ui| {
                            for c in [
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
                            ] {
                                if ui.selectable_value(&mut codec, c.to_string(), c).changed() {
                                    track.conversion_codec = if c == "copy" {
                                        String::new()
                                    } else {
                                        c.to_string()
                                    };
                                    changed = true;
                                }
                            }
                        });

                    if !track.conversion_codec.is_empty() {
                        if matches!(track.conversion_codec.as_str(), "aac" | "libfdk_aac") {
                            let mut prof = track
                                .conversion_profile
                                .clone()
                                .unwrap_or_else(|| "default".to_string());
                            egui::ComboBox::from_id_salt(format!("audio_aac_prof_{i}"))
                                .width(84.0)
                                .selected_text(&prof)
                                .show_ui(ui, |ui| {
                                    for opt in ["default", "aac_low", "aac_he", "aac_he_v2"] {
                                        if ui
                                            .selectable_value(&mut prof, opt.to_string(), opt)
                                            .changed()
                                        {
                                            track.conversion_profile = if opt == "default" {
                                                None
                                            } else {
                                                Some(opt.to_string())
                                            };
                                            changed = true;
                                        }
                                    }
                                });
                        }
                        let mut br = track.conversion_bitrate.clone().unwrap_or_default();
                        if ui
                            .add_sized(
                                [68.0, 20.0],
                                egui::TextEdit::singleline(&mut br).hint_text("Bitrate"),
                            )
                            .changed()
                        {
                            track.conversion_bitrate =
                                if br.trim().is_empty() { None } else { Some(br) };
                            changed = true;
                        }
                        let mut dm = track
                            .downmix
                            .clone()
                            .unwrap_or_else(|| "No Downmix".to_string());
                        egui::ComboBox::from_id_salt(format!("audio_dm_{i}"))
                            .width(92.0)
                            .selected_text(&dm)
                            .show_ui(ui, |ui| {
                                for opt in ["No Downmix", "mono", "stereo", "2.1", "5.1", "7.1"] {
                                    if ui.selectable_value(&mut dm, opt.to_string(), opt).changed()
                                    {
                                        track.downmix = if opt == "No Downmix" {
                                            None
                                        } else {
                                            Some(opt.to_string())
                                        };
                                        changed = true;
                                    }
                                }
                            });

                        ui.label(RichText::new("dB").color(p.muted));
                        let mut vol_str = track
                            .volume_db
                            .map(|v| format!("{v:.1}"))
                            .unwrap_or_default();
                        if ui
                            .add_sized(
                                [40.0, 20.0],
                                egui::TextEdit::singleline(&mut vol_str).hint_text("0.0"),
                            )
                            .changed()
                        {
                            track.volume_db = vol_str.trim().parse::<f32>().ok();
                            changed = true;
                        }
                        changed |= ui.checkbox(&mut track.loudnorm, "Loudnorm").changed();
                        let mut af = track.filter_chain.clone().unwrap_or_default();
                        if ui
                            .add_sized(
                                [88.0, 20.0],
                                egui::TextEdit::singleline(&mut af).hint_text("-af filter"),
                            )
                            .changed()
                        {
                            track.filter_chain =
                                if af.trim().is_empty() { None } else { Some(af) };
                            changed = true;
                        }
                    }

                    ui.label(RichText::new("Lang").color(p.muted));
                    changed |= ui
                        .add_sized(
                            [46.0, 20.0],
                            egui::TextEdit::singleline(&mut track.language),
                        )
                        .changed();
                    ui.label(RichText::new("Title").color(p.muted));
                    changed |= ui
                        .add_sized([115.0, 20.0], egui::TextEdit::singleline(&mut track.title))
                        .changed();

                    if ui.small_button("Advanced...").clicked() {
                        action = TracksAction::EditAudioConversion {
                            track_idx: i,
                            label: format!("Audio #{}", track.index),
                        };
                    }
                    if ui.small_button("Disposition").clicked() {
                        action = TracksAction::EditDisposition {
                            is_audio: true,
                            track_idx: i,
                            label: format!("Audio #{}", track.index),
                        };
                    }
                    if ui.small_button("Duplicate").clicked() {
                        dup_idx = Some(i);
                    }
                    if !track.original && ui.small_button("Remove").clicked() {
                        remove_idx = Some(i);
                    }
                });
            });
            ui.add_space(3.0);
        }
    });

    if let Some((a, b)) = swap {
        video.audio_tracks.swap(a, b);
        renumber_outdex(video);
        changed = true;
    }
    if let Some(idx) = dup_idx {
        let mut clone = video.audio_tracks[idx].clone();
        clone.original = false;
        video.audio_tracks.insert(idx + 1, clone);
        renumber_outdex(video);
        changed = true;
    }
    if let Some(idx) = remove_idx {
        video.audio_tracks.remove(idx);
        renumber_outdex(video);
        changed = true;
    }

    (changed, action)
}

#[allow(dead_code)]
pub fn show_subtitle_panel(
    ui: &mut egui::Ui,
    p: &Palette,
    video: &mut Video,
) -> (bool, TracksAction) {
    show_subtitle_panel_with_ocr(ui, p, video, false)
}

pub fn show_subtitle_panel_with_ocr(
    ui: &mut egui::Ui,
    p: &Palette,
    video: &mut Video,
    ocr_available: bool,
) -> (bool, TracksAction) {
    let mut changed = false;
    let mut action = TracksAction::None;

    ui.horizontal(|ui| {
        if ui.button("Add External Subtitle...").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Subtitles", &["srt", "ass", "ssa", "vtt", "sub"])
                .pick_file()
            {
                let next_outdex = 1 + video.audio_tracks.len() + video.subtitle_tracks.len();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("external.srt")
                    .to_string();
                let (detected_lang, forced) = parse_subtitle_filename_metadata(&name);
                let mut dispositions = std::collections::BTreeMap::new();
                if forced {
                    dispositions.insert("forced".to_string(), true);
                }
                video.subtitle_tracks.push(SubtitleTrack {
                    index: 0,
                    outdex: next_outdex,
                    enabled: true,
                    external: true,
                    file_path: Some(path),
                    subtitle_type: SubtitleKind::Text,
                    long_name: name,
                    language: detected_lang,
                    dispositions,
                    ..SubtitleTrack::default()
                });
                changed = true;
            }
        }
        if ui.small_button("Select All").clicked() {
            for t in &mut video.subtitle_tracks {
                t.enabled = true;
            }
            changed = true;
        }
        if ui.small_button("Deselect All").clicked() {
            for t in &mut video.subtitle_tracks {
                t.enabled = false;
            }
            changed = true;
        }
    });
    ui.add_space(4.0);

    if video.subtitle_tracks.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(RichText::new("No subtitle tracks.").color(p.muted));
        });
        return (changed, action);
    }

    let is_mp4 = video
        .video_settings
        .output_path
        .as_deref()
        .and_then(|path| path.extension())
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_lowercase().as_str(), "mp4" | "m4v" | "mov"))
        .unwrap_or(false);
    let is_rigaya = video.video_settings.video_encoder_settings.is_rigaya();

    if is_mp4 {
        let incompat_count = video
            .subtitle_tracks
            .iter()
            .filter(|t| {
                t.enabled
                    && !t.burn_in
                    && if is_rigaya {
                        !t.external && !t.is_mp4_copy_compatible()
                    } else {
                        t.subtitle_type.is_bitmap()
                    }
            })
            .count();
        if incompat_count > 0 {
            egui::Frame::new()
                .fill(p.warning_bg)
                .stroke(egui::Stroke::new(1.0_f32, p.warning))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    let msg = if is_rigaya {
                        format!(
                            "Warning: {incompat_count} enabled subtitle track(s) are incompatible with MP4 direct copy (only mov_text/tx3g supported). Switch output container to .mkv to keep them intact."
                        )
                    } else {
                        format!(
                            "Warning: {incompat_count} enabled bitmap subtitle track(s) cannot be muxed into MP4. Switch output container to .mkv to keep them intact."
                        )
                    };
                    ui.label(RichText::new(msg).color(p.warning).size(12.0));
                });
            ui.add_space(4.0);
        }
    }

    let mut new_burn_in: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;
    let mut swap: Option<(usize, usize)> = None;
    let sub_count = video.subtitle_tracks.len();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, track) in video.subtitle_tracks.iter_mut().enumerate() {
            subtle_frame(p).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    changed |= ui.checkbox(&mut track.enabled, "").changed();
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
                    ui.add_enabled_ui(i + 1 < sub_count, |ui| {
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
                            && i + 1 < sub_count
                        {
                            swap = Some((i, i + 1));
                        }
                    });
                    ui.label(
                        RichText::new(format!("#{} {}", track.index, track.long_name)).strong(),
                    );
                    pill_badge(ui, track.subtitle_type.as_str(), p.text, p.card);
                    if track.external {
                        pill_badge(ui, "EXT", p.accent, p.info_bg);
                    }
                    if is_mp4
                        && track.enabled
                        && !track.burn_in
                        && (track.subtitle_type.is_bitmap()
                            || (is_rigaya && !track.external && !track.is_mp4_copy_compatible()))
                    {
                        pill_badge(ui, "Skipped in MP4", p.warning, p.warning_bg);
                    }
                    let mut burn = track.burn_in;
                    if ui.checkbox(&mut burn, "Burn-in").changed() {
                        if burn {
                            new_burn_in = Some(i);
                        } else {
                            track.burn_in = false;
                        }
                        changed = true;
                    }
                    ui.label(RichText::new("Lang").color(p.muted));
                    changed |= ui
                        .add_sized(
                            [46.0, 20.0],
                            egui::TextEdit::singleline(&mut track.language),
                        )
                        .changed();
                    ui.label(RichText::new("Title").color(p.muted));
                    changed |= ui
                        .add_sized([115.0, 20.0], egui::TextEdit::singleline(&mut track.title))
                        .changed();
                    if !track.external && ui.small_button("Extract").clicked() {
                        action = TracksAction::ExtractSubtitle { track_idx: i };
                    }
                    if ocr_available
                        && !track.external
                        && track.subtitle_type.is_bitmap()
                        && ui.small_button("OCR → SRT").clicked()
                    {
                        action = TracksAction::OcrSubtitle { track_idx: i };
                    }
                    if ui.small_button("Disposition").clicked() {
                        action = TracksAction::EditDisposition {
                            is_audio: false,
                            track_idx: i,
                            label: format!("Subtitle #{}", track.index),
                        };
                    }
                    if track.external && ui.small_button("Remove").clicked() {
                        remove_idx = Some(i);
                    }
                });
            });
            ui.add_space(3.0);
        }
    });

    if let Some((a, b)) = swap {
        video.subtitle_tracks.swap(a, b);
        renumber_outdex(video);
        changed = true;
    }
    if let Some(selected_idx) = new_burn_in {
        for (i, t) in video.subtitle_tracks.iter_mut().enumerate() {
            t.burn_in = i == selected_idx;
        }
    }
    if let Some(idx) = remove_idx {
        video.subtitle_tracks.remove(idx);
        renumber_outdex(video);
        changed = true;
    }

    (changed, action)
}

pub fn show_data_panel(ui: &mut egui::Ui, p: &Palette, video: &mut Video) -> bool {
    let mut changed = false;
    if video.data_tracks.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(RichText::new("No data or attachment tracks detected.").color(p.muted));
        });
        return false;
    }
    card_frame(p).show(ui, |ui| {
        for track in &mut video.data_tracks {
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut track.enabled, &track.friendly_info)
                    .changed();
                if track.is_timecode() {
                    pill_badge(ui, "MP4 -timecode", p.accent, p.info_bg);
                }
            });
        }
    });
    changed
}

#[allow(dead_code)]
pub fn show_cover_panel(ui: &mut egui::Ui, p: &Palette, video: &mut Video) -> bool {
    show_cover_panel_with_thumbs(ui, p, video, &std::collections::HashMap::new())
}

pub fn show_cover_panel_with_thumbs(
    ui: &mut egui::Ui,
    p: &Palette,
    video: &mut Video,
    cover_thumbs: &std::collections::HashMap<String, egui::TextureHandle>,
) -> bool {
    let mut changed = false;
    const SLOTS: &[(&str, &str)] = &[
        ("cover", "Cover (Portrait)"),
        ("small_cover", "Small Cover"),
        ("cover_land", "Landscape Cover"),
        ("small_cover_land", "Small Landscape Cover"),
    ];

    card_frame(p).show(ui, |ui| {
        section_header(ui, p, "Cover Art Attachments");
        ui.label(
            RichText::new(
                "MKV embeds covers via -attach; MP4/M4V embeds them as attached_pic streams.",
            )
            .size(12.0)
            .color(p.muted),
        );
        ui.add_space(6.0);

        for (slot_key, slot_label) in SLOTS {
            let current_path = video
                .attachment_tracks
                .iter()
                .find(|a| a.filename.as_deref() == Some(*slot_key))
                .and_then(|a| a.file_path.as_ref())
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default();

            ui.horizontal(|ui| {
                if let Some(tex) = cover_thumbs.get(*slot_key) {
                    let size = tex.size_vec2();
                    let scale = (48.0 / size.x.max(1.0)).min(48.0 / size.y.max(1.0));
                    ui.add(egui::Image::new((tex.id(), size * scale)).corner_radius(4));
                }
                ui.add_sized(
                    [150.0, 20.0],
                    egui::Label::new(RichText::new(*slot_label).color(p.text)),
                );
                let mut disp = current_path.clone();
                ui.add_sized(
                    [300.0, 21.0],
                    egui::TextEdit::singleline(&mut disp).hint_text("None"),
                );
                if ui.button("Browse").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &["jpg", "jpeg", "png"])
                        .pick_file()
                    {
                        if let Some(existing) = video
                            .attachment_tracks
                            .iter_mut()
                            .find(|a| a.filename.as_deref() == Some(*slot_key))
                        {
                            existing.file_path = Some(path);
                        } else {
                            let next_outdex = video.attachment_tracks.len();
                            video.attachment_tracks.push(AttachmentTrack {
                                outdex: next_outdex,
                                attachment_type: "cover".to_string(),
                                file_path: Some(path),
                                filename: Some((*slot_key).to_string()),
                                ..AttachmentTrack::default()
                            });
                        }
                        changed = true;
                    }
                }
                if !current_path.is_empty() && ui.button("Clear").clicked() {
                    video
                        .attachment_tracks
                        .retain(|a| a.filename.as_deref() != Some(*slot_key));
                    changed = true;
                }
            });
        }
    });

    changed
}
