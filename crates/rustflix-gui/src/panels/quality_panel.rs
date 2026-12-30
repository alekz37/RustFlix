use eframe::egui::{self, RichText};
use rustflix_core::models::encoders::{EncoderSettings, RigayaSettings};

use crate::icons::{icon_text_button, paint_icon, Icon};
use crate::theme::Palette;
use crate::ui_helpers::{card_frame, centered_divider};

const X265_CRFS: &[(&str, f64)] = &[
    ("28 (x265 default - lower quality)", 28.0),
    ("27", 27.0),
    ("26", 26.0),
    ("25", 25.0),
    ("24 (480p)", 24.0),
    ("23 (720p)", 23.0),
    ("22 (1080p)", 22.0),
    ("21 (1440p)", 21.0),
    ("20 (2160p)", 20.0),
    ("19", 19.0),
    ("18", 18.0),
    ("17", 17.0),
    ("16", 16.0),
    ("15", 15.0),
    ("14 (higher quality)", 14.0),
];

const X264_CRFS: &[(&str, f64)] = &[
    ("28 (lower quality)", 28.0),
    ("27", 27.0),
    ("26", 26.0),
    ("25", 25.0),
    ("24", 24.0),
    ("23 (x264 default)", 23.0),
    ("22 (1080p)", 22.0),
    ("21 (1440p)", 21.0),
    ("20 (2160p)", 20.0),
    ("19", 19.0),
    ("18", 18.0),
    ("17", 17.0),
    ("16", 16.0),
    ("15", 15.0),
    ("14 (higher quality)", 14.0),
];

const NVENC_CRFS: &[(&str, f64)] = &[
    ("28", 28.0),
    ("27", 27.0),
    ("26", 26.0),
    ("25", 25.0),
    ("24", 24.0),
    ("23", 23.0),
    ("22", 22.0),
    ("21", 21.0),
    ("20", 20.0),
    ("19", 19.0),
    ("18", 18.0),
    ("17", 17.0),
    ("16", 16.0),
    ("15", 15.0),
    ("14", 14.0),
];

const SVT_AV1_QPS: &[(&str, f64)] = &[
    ("14", 14.0),
    ("15", 15.0),
    ("16", 16.0),
    ("17", 17.0),
    ("18", 18.0),
    ("19", 19.0),
    ("20", 20.0),
    ("21", 21.0),
    ("22", 22.0),
    ("23", 23.0),
    ("24 - recommended", 24.0),
    ("25", 25.0),
    ("26", 26.0),
    ("27", 27.0),
    ("28", 28.0),
    ("29", 29.0),
    ("30 - standard", 30.0),
    ("31", 31.0),
    ("32", 32.0),
    ("33", 33.0),
    ("34", 34.0),
    ("35", 35.0),
    ("36", 36.0),
    ("50", 50.0),
];

const AOM_CRFS: &[(&str, f64)] = &[
    ("34", 34.0),
    ("32", 32.0),
    ("30", 30.0),
    ("28", 28.0),
    ("26", 26.0),
    ("24", 24.0),
    ("22", 22.0),
    ("20", 20.0),
];

const RAV1E_QPS: &[(&str, f64)] = &[
    ("60 - high quality", 60.0),
    ("70", 70.0),
    ("80 - recommended", 80.0),
    ("90", 90.0),
    ("100 - rav1e default", 100.0),
    ("110", 110.0),
    ("120", 120.0),
    ("140", 140.0),
    ("200", 200.0),
];

const VP9_CRFS: &[(&str, f64)] = &[
    ("37 (240p)", 37.0),
    ("36 (360p)", 36.0),
    ("33 (480p)", 33.0),
    ("32 (720p)", 32.0),
    ("31 (1080p)", 31.0),
    ("24 (1440p)", 24.0),
    ("15 (2160p)", 15.0),
];

const VVC_QPS: &[(&str, f64)] = &[
    ("28", 28.0),
    ("27", 27.0),
    ("26", 26.0),
    ("25", 25.0),
    ("24 (480p)", 24.0),
    ("23 (720p)", 23.0),
    ("22 (1080p)", 22.0),
    ("21 (1440p)", 21.0),
    ("20 (2160p)", 20.0),
    ("19", 19.0),
    ("18", 18.0),
    ("17", 17.0),
    ("16", 16.0),
    ("15", 15.0),
    ("14 (higher quality)", 14.0),
];

const RECOMMENDED_BITRATES: &[(&str, &str)] = &[
    ("150k   (320x240p @ 30fps)", "150k"),
    ("276k   (640x360p @ 30fps)", "276k"),
    ("512k   (640x480p @ 30fps)", "512k"),
    ("1500k  (1280x720p @ 30fps)", "1500k"),
    ("2000k  (1280x720p @ 60fps)", "2000k"),
    ("3000k  (1920x1080p @ 30fps)", "3000k"),
    ("4000k  (1920x1080p @ 60fps)", "4000k"),
    ("6000k  (2560x1440p @ 30fps)", "6000k"),
    ("9000k  (2560x1440p @ 60fps)", "9000k"),
    ("12000k (3840x2160p @ 30fps)", "12000k"),
    ("18000k (3840x2160p @ 60fps)", "18000k"),
];

const RIGAYA_BITRATES: &[(&str, &str)] = &[
    ("200k   (320x240p @ 30fps)", "200k"),
    ("300k   (640x360p @ 30fps)", "300k"),
    ("1000k  (640x480p @ 30fps)", "1000k"),
    ("1750k  (1280x720p @ 30fps)", "1750k"),
    ("2500k  (1280x720p @ 60fps)", "2500k"),
    ("4000k  (1920x1080p @ 30fps)", "4000k"),
    ("5000k  (1920x1080p @ 60fps)", "5000k"),
    ("7000k  (2560x1440p @ 30fps)", "7000k"),
    ("10000k (2560x1440p @ 60fps)", "10000k"),
    ("15000k (3840x2160p @ 30fps)", "15000k"),
    ("20000k (3840x2160p @ 60fps)", "20000k"),
];

const X265_PIX_FMTS: &[(&str, &str)] = &[
    ("8-bit: yuv420p", "yuv420p"),
    ("10-bit: yuv420p10le", "yuv420p10le"),
    ("12-bit: yuv420p12le", "yuv420p12le"),
    ("8-bit 422: yuv422p", "yuv422p"),
    ("8-bit 444: yuv444p", "yuv444p"),
    ("10-bit 422: yuv422p10le", "yuv422p10le"),
    ("10-bit 444: yuv444p10le", "yuv444p10le"),
    ("12-bit 422: yuv422p12le", "yuv422p12le"),
    ("12-bit 444: yuv444p12le", "yuv444p12le"),
];

const X265_AQ_MODES: &[(i32, &str)] = &[
    (0, "disabled"),
    (1, "enabled"),
    (2, "enabled + auto-variance"),
    (3, "enabled + av + dark bias"),
    (4, "enabled + av + edge"),
];

const X265_B_ADAPT: &[(i32, &str)] = &[(0, "none"), (1, "fast"), (2, "full")];

const RIGAYA_LEVELS: &[&str] = &[
    "auto", "1.0", "2.0", "2.1", "3.0", "3.1", "4.0", "4.1", "5.0", "5.1", "5.2", "6.0", "6.1",
    "6.2",
];

fn pix_fmt_label(pf: &str) -> &str {
    X265_PIX_FMTS
        .iter()
        .find(|(_, val)| *val == pf)
        .map(|(lbl, _)| *lbl)
        .unwrap_or(pf)
}

#[allow(clippy::too_many_arguments)]
fn show_crf_bitrate_modes(
    ui: &mut egui::Ui,
    p: &Palette,
    id_prefix: &str,
    qp_label: &str,
    recommended_qps: &[(&str, f64)],
    default_qp: f64,
    default_bitrate: &str,
    qp: &mut Option<f64>,
    bitrate: &mut Option<String>,
    passes: Option<&mut u8>,
) -> bool {
    show_crf_bitrate_modes_ext(
        ui,
        p,
        id_prefix,
        qp_label,
        recommended_qps,
        RECOMMENDED_BITRATES,
        default_qp,
        default_bitrate,
        qp,
        bitrate,
        passes,
    )
}

#[allow(clippy::too_many_arguments)]
fn show_crf_bitrate_modes_ext(
    ui: &mut egui::Ui,
    p: &Palette,
    id_prefix: &str,
    qp_label: &str,
    recommended_qps: &[(&str, f64)],
    recommended_bitrates: &[(&str, &str)],
    default_qp: f64,
    default_bitrate: &str,
    qp: &mut Option<f64>,
    bitrate: &mut Option<String>,
    passes: Option<&mut u8>,
) -> bool {
    let mut changed = false;
    let mut use_bitrate = bitrate.is_some();

    // Row 1: CRF / QP / CQP / Q
    ui.horizontal(|ui| {
        if ui
            .add_sized([68.0, 22.0], egui::RadioButton::new(!use_bitrate, qp_label))
            .clicked()
        {
            use_bitrate = false;
            *bitrate = None;
            if qp.is_none() {
                *qp = Some(default_qp);
            }
            changed = true;
        }

        let current_qp = qp.unwrap_or(default_qp);
        let matched_qp_label = recommended_qps
            .iter()
            .find(|(_, v)| (*v - current_qp).abs() < 0.001)
            .map(|(lbl, _)| *lbl)
            .unwrap_or("Custom");

        ui.add_enabled_ui(!use_bitrate, |ui| {
            egui::ComboBox::from_id_salt(format!("{id_prefix}_qp_combo"))
                .width(195.0)
                .selected_text(matched_qp_label)
                .show_ui(ui, |ui| {
                    for &(lbl, val) in recommended_qps {
                        if ui
                            .selectable_label((*qp == Some(val)) && matched_qp_label == lbl, lbl)
                            .clicked()
                        {
                            *qp = Some(val);
                            changed = true;
                        }
                    }
                    if ui
                        .selectable_label(matched_qp_label == "Custom", "Custom")
                        .clicked()
                    {
                        *qp = Some(current_qp);
                        changed = true;
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut val_str = format!("{}", current_qp);
                let resp = ui.add_sized([72.0, 22.0], egui::TextEdit::singleline(&mut val_str));
                if resp.changed() {
                    if let Ok(parsed) = val_str.trim().parse::<f64>() {
                        *qp = Some(parsed);
                        changed = true;
                    }
                }
                ui.label(RichText::new("Custom:").color(p.muted));
            });
        });
    });

    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);

    // Row 2: Bitrate
    ui.horizontal(|ui| {
        if ui
            .add_sized([68.0, 22.0], egui::RadioButton::new(use_bitrate, "Bitrate"))
            .clicked()
        {
            use_bitrate = true;
            *bitrate = Some(default_bitrate.to_string());
            changed = true;
        }

        let current_br = bitrate
            .clone()
            .unwrap_or_else(|| default_bitrate.to_string());
        let matched_br_label = recommended_bitrates
            .iter()
            .find(|(_, v)| *v == current_br)
            .map(|(lbl, _)| *lbl)
            .unwrap_or("Custom");

        ui.add_enabled_ui(use_bitrate, |ui| {
            egui::ComboBox::from_id_salt(format!("{id_prefix}_br_combo"))
                .width(195.0)
                .selected_text(matched_br_label)
                .show_ui(ui, |ui| {
                    for &(lbl, val) in recommended_bitrates {
                        if ui.selectable_label(current_br == val, lbl).clicked() {
                            *bitrate = Some(val.to_string());
                            changed = true;
                        }
                    }
                    if ui
                        .selectable_label(matched_br_label == "Custom", "Custom")
                        .clicked()
                    {
                        *bitrate = Some(current_br.clone());
                        changed = true;
                    }
                });

            if let Some(p_ref) = passes {
                ui.add_space(10.0);
                ui.label(RichText::new("Passes:").color(p.muted));
                egui::ComboBox::from_id_salt(format!("{id_prefix}_passes_combo"))
                    .width(52.0)
                    .selected_text(format!("{}", *p_ref))
                    .show_ui(ui, |ui| {
                        changed |= ui.selectable_value(p_ref, 1, "1").changed();
                        changed |= ui.selectable_value(p_ref, 2, "2").changed();
                    });
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("k").color(p.muted));
                let mut num_str = current_br
                    .trim_end_matches('k')
                    .trim_end_matches('K')
                    .to_string();
                let resp = ui.add_sized([68.0, 22.0], egui::TextEdit::singleline(&mut num_str));
                if resp.changed() {
                    let clean = num_str.trim().trim_end_matches('k').trim_end_matches('K');
                    if !clean.is_empty() {
                        *bitrate = Some(format!("{clean}k"));
                        changed = true;
                    }
                }
                ui.label(RichText::new("Custom:").color(p.muted));
            });
        });
    });

    changed
}

/// FastFlix-style CQP / Bitrate mode selector for Rigaya encoders (cqp stored as String).
fn show_rigaya_modes(
    ui: &mut egui::Ui,
    p: &Palette,
    id_prefix: &str,
    s: &mut RigayaSettings,
) -> bool {
    let mut changed = false;
    let is_qvbr = s.rc_mode == "qvbr";
    let is_bitrate = !is_qvbr && (s.rc_mode == "vbr" || s.bitrate.is_some());
    let is_cqp = !is_qvbr && !is_bitrate;
    let default_br = "5000k";

    // Row 1: CQP
    ui.horizontal(|ui| {
        if ui
            .add_sized([68.0, 22.0], egui::RadioButton::new(is_cqp, "CQP"))
            .clicked()
        {
            s.bitrate = None;
            s.rc_mode = "cqp".to_string();
            if s.cqp.trim().is_empty() {
                s.cqp = "20:23:25".to_string();
            }
            changed = true;
        }

        let current_cqp = s.cqp.trim().to_string();
        let matched_cqp = NVENC_CRFS
            .iter()
            .find(|(lbl, _)| *lbl == current_cqp)
            .map(|(lbl, _)| *lbl)
            .unwrap_or("Custom");

        ui.add_enabled_ui(is_cqp, |ui| {
            egui::ComboBox::from_id_salt(format!("{id_prefix}_cqp_combo"))
                .width(120.0)
                .selected_text(matched_cqp)
                .show_ui(ui, |ui| {
                    for &(lbl, _) in NVENC_CRFS {
                        if ui.selectable_label(current_cqp == lbl, lbl).clicked() {
                            s.cqp = lbl.to_string();
                            s.bitrate = None;
                            s.rc_mode = "cqp".to_string();
                            changed = true;
                        }
                    }
                    if ui
                        .selectable_label(matched_cqp == "Custom", "Custom")
                        .clicked()
                    {
                        s.bitrate = None;
                        s.rc_mode = "cqp".to_string();
                        changed = true;
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized([92.0, 22.0], egui::TextEdit::singleline(&mut s.cqp))
                    .changed()
                {
                    s.bitrate = None;
                    s.rc_mode = "cqp".to_string();
                    changed = true;
                }
                ui.label(RichText::new("Custom:").color(p.muted));
            });
        });
    });

    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);

    // Row 2: Bitrate
    ui.horizontal(|ui| {
        if ui
            .add_sized([68.0, 22.0], egui::RadioButton::new(is_bitrate, "Bitrate"))
            .clicked()
        {
            if s.bitrate.is_none() {
                s.bitrate = Some(default_br.to_string());
            }
            s.rc_mode = "vbr".to_string();
            changed = true;
        }

        let current_br = s
            .bitrate
            .clone()
            .unwrap_or_else(|| default_br.to_string());
        let matched_br_label = RIGAYA_BITRATES
            .iter()
            .find(|(_, v)| *v == current_br)
            .map(|(lbl, _)| *lbl)
            .unwrap_or("Custom");

        ui.add_enabled_ui(is_bitrate, |ui| {
            egui::ComboBox::from_id_salt(format!("{id_prefix}_br_combo"))
                .width(195.0)
                .selected_text(matched_br_label)
                .show_ui(ui, |ui| {
                    for &(lbl, val) in RIGAYA_BITRATES {
                        if ui.selectable_label(current_br == val, lbl).clicked() {
                            s.bitrate = Some(val.to_string());
                            s.rc_mode = "vbr".to_string();
                            changed = true;
                        }
                    }
                    if ui
                        .selectable_label(matched_br_label == "Custom", "Custom")
                        .clicked()
                    {
                        s.bitrate = Some(current_br.clone());
                        s.rc_mode = "vbr".to_string();
                        changed = true;
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("k").color(p.muted));
                let mut num_str = current_br
                    .trim_end_matches('k')
                    .trim_end_matches('K')
                    .to_string();
                let resp = ui.add_sized([68.0, 22.0], egui::TextEdit::singleline(&mut num_str));
                if resp.changed() {
                    let clean = num_str.trim().trim_end_matches('k').trim_end_matches('K');
                    if clean == "0" {
                        s.bitrate = Some("0".to_string());
                        s.rc_mode = "vbr".to_string();
                        changed = true;
                    } else if !clean.is_empty() {
                        s.bitrate = Some(format!("{clean}k"));
                        s.rc_mode = "vbr".to_string();
                        changed = true;
                    }
                }
                ui.label(RichText::new("Custom:").color(p.muted));
            });
        });
    });

    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);

    // Row 3: QVBR
    ui.horizontal(|ui| {
        if ui
            .add_sized([68.0, 22.0], egui::RadioButton::new(is_qvbr, "QVBR"))
            .clicked()
        {
            s.rc_mode = "qvbr".to_string();
            if s.qvbr_quality.is_none() {
                s.qvbr_quality = Some(20.0);
            }
            changed = true;
        }

        ui.add_enabled_ui(is_qvbr, |ui| {
            ui.label(RichText::new("Quality").color(p.muted));
            let qvbr_disp = s
                .qvbr_quality
                .map(|v| format!("{}", v as i32))
                .unwrap_or_else(|| "20".to_string());
            egui::ComboBox::from_id_salt(format!("{id_prefix}_qvbr_mode_q"))
                .width(64.0)
                .selected_text(qvbr_disp)
                .show_ui(ui, |ui| {
                    for q in 1..=51 {
                        let qf = q as f32;
                        if ui
                            .selectable_label(s.qvbr_quality == Some(qf), q.to_string())
                            .clicked()
                        {
                            s.qvbr_quality = Some(qf);
                            s.rc_mode = "qvbr".to_string();
                            changed = true;
                        }
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("k").color(p.muted));
                let mut max_br = s
                    .vbr_target
                    .clone()
                    .unwrap_or_default()
                    .trim_end_matches('k')
                    .trim_end_matches('K')
                    .to_string();
                let resp = ui.add_sized(
                    [68.0, 22.0],
                    egui::TextEdit::singleline(&mut max_br).hint_text("Auto"),
                );
                if resp.changed() {
                    let clean = max_br.trim().trim_end_matches('k').trim_end_matches('K');
                    s.vbr_target = if clean.is_empty() || clean == "0" {
                        None
                    } else {
                        Some(format!("{clean}k"))
                    };
                    changed = true;
                }
                ui.label(RichText::new("Max Bitrate:").color(p.muted));
            });
        });
    });

    changed
}

/// Convenience wrapper for encoders storing QP/CRF as `Option<i32>`.
#[allow(clippy::too_many_arguments)]
fn show_opt_i32_modes(
    ui: &mut egui::Ui,
    p: &Palette,
    id_prefix: &str,
    qp_label: &str,
    recommended_qps: &[(&str, f64)],
    default_qp: i32,
    default_bitrate: &str,
    qp: &mut Option<i32>,
    bitrate: &mut Option<String>,
) -> bool {
    let mut qp_f = qp.map(|v| v as f64);
    let changed = show_crf_bitrate_modes(
        ui,
        p,
        id_prefix,
        qp_label,
        recommended_qps,
        default_qp as f64,
        default_bitrate,
        &mut qp_f,
        bitrate,
        None,
    );
    if changed {
        *qp = qp_f.map(|v| v.round() as i32);
    }
    changed
}

/// Convenience wrapper for encoders storing QP/CRF as `i32`.
#[allow(clippy::too_many_arguments)]
fn show_i32_modes(
    ui: &mut egui::Ui,
    p: &Palette,
    id_prefix: &str,
    qp_label: &str,
    recommended_qps: &[(&str, f64)],
    default_bitrate: &str,
    qp: &mut i32,
    bitrate: &mut Option<String>,
) -> bool {
    let mut qp_f = Some(*qp as f64);
    let changed = show_crf_bitrate_modes(
        ui,
        p,
        id_prefix,
        qp_label,
        recommended_qps,
        *qp as f64,
        default_bitrate,
        &mut qp_f,
        bitrate,
        None,
    );
    if changed {
        if let Some(v) = qp_f {
            *qp = v.round() as i32;
        }
    }
    changed
}

fn show_custom_footer(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    extra: &mut String,
    both_passes: Option<&mut bool>,
    links: &[(&str, &str)],
) -> bool {
    let mut changed = false;
    let has_both_passes = both_passes.is_some();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).color(p.muted));
        let links_reserve = if !links.is_empty() && !has_both_passes {
            110.0
        } else {
            8.0
        };
        let bp_reserve = if has_both_passes { 104.0 } else { 0.0 };
        let field_w = (ui.available_width() - bp_reserve - links_reserve).max(120.0);
        changed |= ui
            .add_sized([field_w, 24.0], egui::TextEdit::singleline(extra))
            .changed();
        if let Some(bp) = both_passes {
            changed |= ui.checkbox(bp, "Both Passes").changed();
        } else if links.len() == 1 {
            ui.add_space(8.0);
            ui.hyperlink_to(links[0].0, links[0].1);
        }
    });

    if links.len() > 1 || (!links.is_empty() && has_both_passes) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (idx, (label, url)) in links.iter().enumerate() {
                if idx > 0 {
                    ui.label(RichText::new("|").color(p.muted));
                }
                ui.hyperlink_to(*label, *url);
            }
        });
    }
    changed
}

fn show_custom_ffmpeg_footer(
    ui: &mut egui::Ui,
    p: &Palette,
    extra: &mut String,
    both_passes: Option<&mut bool>,
    links: &[(&str, &str)],
) -> bool {
    show_custom_footer(ui, p, "Custom ffmpeg options", extra, both_passes, links)
}

fn two_col_widths(ui: &egui::Ui) -> (f32, f32, f32) {
    let total_w = ui.available_width();
    let gap = 18.0;
    let left_w = (total_w * 0.34).clamp(250.0, 380.0);
    let right_w = (total_w - left_w - gap).max(320.0);
    (left_w, right_w, gap)
}

fn show_ipb_q_group(
    ui: &mut egui::Ui,
    p: &Palette,
    id_prefix: &str,
    label: &str,
    value: &mut Option<String>,
    enabled: bool,
) -> bool {
    let mut changed = false;
    let parts: Vec<&str> = value
        .as_deref()
        .map(|s| s.split(':').collect())
        .unwrap_or_default();
    let mut q_i = parts.first().copied().unwrap_or("I").to_string();
    let mut q_p = parts.get(1).copied().unwrap_or("P").to_string();
    let mut q_b = parts.get(2).copied().unwrap_or("B").to_string();
    if q_i.is_empty() {
        q_i = "I".to_string();
    }
    if q_p.is_empty() {
        q_p = "P".to_string();
    }
    if q_b.is_empty() {
        q_b = "B".to_string();
    }

    ui.add_enabled_ui(enabled, |ui| {
        ui.label(RichText::new(label).color(p.muted));
        let mut local_changed = false;
        for (slot, default_tag, slot_val) in [
            ("i", "I", &mut q_i),
            ("p", "P", &mut q_p),
            ("b", "B", &mut q_b),
        ] {
            egui::ComboBox::from_id_salt(format!("{id_prefix}_{slot}"))
                .width(44.0)
                .selected_text(slot_val.as_str())
                .show_ui(ui, |ui| {
                    local_changed |= ui
                        .selectable_value(slot_val, default_tag.to_string(), default_tag)
                        .changed();
                    for q in 0..=51 {
                        let qs = q.to_string();
                        local_changed |= ui.selectable_value(slot_val, qs.clone(), qs).changed();
                    }
                });
        }
        if local_changed {
            if q_i == "I" && q_p == "P" && q_b == "B" {
                *value = None;
            } else {
                fn norm<'a>(v: &'a str, d: &str) -> &'a str {
                    if v == d { "" } else { v }
                }
                *value = Some(format!(
                    "{}:{}:{}",
                    norm(&q_i, "I"),
                    norm(&q_p, "P"),
                    norm(&q_b, "B")
                ));
            }
            changed = true;
        }
    });
    changed
}

fn show_single_q_combo(
    ui: &mut egui::Ui,
    p: &Palette,
    id: &str,
    label: &str,
    value: &mut Option<String>,
    enabled: bool,
) -> bool {
    let mut changed = false;
    let mut cur = value
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("I")
        .to_string();
    ui.add_enabled_ui(enabled, |ui| {
        ui.label(RichText::new(label).color(p.muted));
        egui::ComboBox::from_id_salt(id)
            .width(48.0)
            .selected_text(&cur)
            .show_ui(ui, |ui| {
                if ui.selectable_value(&mut cur, "I".to_string(), "I").changed() {
                    *value = None;
                    changed = true;
                }
                for q in 0..=51 {
                    let qs = q.to_string();
                    if ui.selectable_value(&mut cur, qs.clone(), qs.clone()).changed() {
                        *value = Some(qs);
                        changed = true;
                    }
                }
            });
    });
    changed
}

fn show_opt_u8_combo(
    ui: &mut egui::Ui,
    p: &Palette,
    id: &str,
    label: &str,
    value: &mut Option<u8>,
    max_val: u8,
) -> bool {
    let mut changed = false;
    let cur = value
        .map(|v| v.to_string())
        .unwrap_or_else(|| "Auto".to_string());
    ui.label(RichText::new(label).color(p.muted));
    egui::ComboBox::from_id_salt(id)
        .width(62.0)
        .selected_text(cur)
        .show_ui(ui, |ui| {
            changed |= ui.selectable_value(value, None, "Auto").changed();
            for n in 0..=max_val {
                changed |= ui
                    .selectable_value(value, Some(n), n.to_string())
                    .changed();
            }
        });
    changed
}

fn show_rigaya_level_combo(
    ui: &mut egui::Ui,
    p: &Palette,
    id: &str,
    level: &mut String,
) -> bool {
    let mut changed = false;
    let disp = if level.trim().is_empty() {
        "auto"
    } else {
        level.as_str()
    };
    ui.label(RichText::new("Level").color(p.muted));
    egui::ComboBox::from_id_salt(id)
        .width(64.0)
        .selected_text(disp)
        .show_ui(ui, |ui| {
            for &lv in RIGAYA_LEVELS {
                changed |= ui
                    .selectable_value(level, lv.to_string(), lv)
                    .changed();
            }
        });
    changed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityPanelAction {
    None,
    ExtractHdr10Plus,
}

#[allow(dead_code)]
pub fn show_quality_panel(ui: &mut egui::Ui, p: &Palette, settings: &mut EncoderSettings) -> bool {
    show_quality_panel_ext(ui, p, settings, false, None).0
}

pub fn show_quality_panel_ext(
    ui: &mut egui::Ui,
    p: &Palette,
    settings: &mut EncoderSettings,
    has_hdr10_plus: bool,
    resize_dims: Option<((u32, u32), (u32, u32))>,
) -> (bool, QualityPanelAction) {
    let mut changed = false;
    let mut action = QualityPanelAction::None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            match settings {
                EncoderSettings::X265(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);

                    // Band 1: Left basic settings | Right CRF / Bitrate rows
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(120.0);
                                egui::Grid::new("x265_basic_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        egui::ComboBox::from_id_salt("x265_preset")
                                            .width(combo_w)
                                            .selected_text(&s.preset)
                                            .show_ui(ui, |ui| {
                                                for preset in [
                                                    "ultrafast",
                                                    "superfast",
                                                    "veryfast",
                                                    "faster",
                                                    "fast",
                                                    "medium",
                                                    "slow",
                                                    "slower",
                                                    "veryslow",
                                                    "placebo",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.preset,
                                                            preset.to_string(),
                                                            preset,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Tune").color(p.muted));
                                        egui::ComboBox::from_id_salt("x265_tune")
                                            .width(combo_w)
                                            .selected_text(&s.tune)
                                            .show_ui(ui, |ui| {
                                                for t in [
                                                    "default",
                                                    "psnr",
                                                    "ssim",
                                                    "grain",
                                                    "zerolatency",
                                                    "fastdecode",
                                                    "animation",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.tune,
                                                            t.to_string(),
                                                            t,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Profile").color(p.muted));
                                        egui::ComboBox::from_id_salt("x265_profile")
                                            .width(combo_w)
                                            .height(340.0)
                                            .selected_text(&s.profile)
                                            .show_ui(ui, |ui| {
                                                for pr in [
                                                    "default",
                                                    "main",
                                                    "main10",
                                                    "mainstillpicture",
                                                    "msp",
                                                    "main-intra",
                                                    "main10-intra",
                                                    "main444-8",
                                                    "main444-intra",
                                                    "main444-stillpicture",
                                                    "main422-10",
                                                    "main422-10-intra",
                                                    "main444-10",
                                                    "main444-10-intra",
                                                    "main12",
                                                    "main12-intra",
                                                    "main422-12",
                                                    "main422-12-intra",
                                                    "main444-12",
                                                    "main444-12-intra",
                                                    "main444-16-intra",
                                                    "main444-16-stillpicture",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.profile,
                                                            pr.to_string(),
                                                            pr,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Bit Depth").color(p.muted));
                                        egui::ComboBox::from_id_salt("x265_pix")
                                            .width(combo_w)
                                            .selected_text(pix_fmt_label(&s.pix_fmt))
                                            .show_ui(ui, |ui| {
                                                for &(lbl, pf) in X265_PIX_FMTS {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.pix_fmt,
                                                            pf.to_string(),
                                                            lbl,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("GOP").color(p.muted))
                                            .on_hover_text("Keyframe interval (-g). Leave empty for encoder default.");
                                        let mut gop_str = s.gop.map(|g| g.to_string()).unwrap_or_default();
                                        if ui
                                            .add_sized([combo_w, 22.0], egui::TextEdit::singleline(&mut gop_str).hint_text("auto"))
                                            .changed()
                                        {
                                            s.gop = gop_str.trim().parse::<i32>().ok().filter(|&v| v > 0);
                                            changed = true;
                                        }
                                        ui.end_row();
                                    });
                            },
                        );

                        ui.add_space(gap);

                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                ui.add_space(2.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "x265",
                                    "CRF",
                                    X265_CRFS,
                                    22.0,
                                    "3000k",
                                    &mut s.crf,
                                    &mut s.bitrate,
                                    Some(&mut s.bitrate_passes),
                                );
                            },
                        );
                    });

                    centered_divider(ui, p, "Advanced");

                    // Band 2: Left AQ/Threads/Muxing | Right HDR/B-frames/Params/HDR10+
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 155.0).max(115.0);
                                egui::Grid::new("x265_adv_left")
                                    .num_columns(2)
                                    .spacing([10.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("Adaptive Quantization").color(p.muted),
                                        );
                                        let aq_label = X265_AQ_MODES
                                            .iter()
                                            .find(|(v, _)| *v == s.aq_mode)
                                            .map(|(_, l)| *l)
                                            .unwrap_or("enabled + auto-variance");
                                        egui::ComboBox::from_id_salt("x265_aq_mode")
                                            .width(combo_w)
                                            .selected_text(aq_label)
                                            .show_ui(ui, |ui| {
                                                for &(val, lbl) in X265_AQ_MODES {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.aq_mode,
                                                            val,
                                                            lbl,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Frame Threads").color(p.muted));
                                        let ft_label = if s.frame_threads <= 0 {
                                            "Auto".to_string()
                                        } else {
                                            s.frame_threads.to_string()
                                        };
                                        egui::ComboBox::from_id_salt("x265_frame_threads")
                                            .width(combo_w)
                                            .selected_text(ft_label)
                                            .show_ui(ui, |ui| {
                                                changed |= ui
                                                    .selectable_value(
                                                        &mut s.frame_threads,
                                                        0,
                                                        "Auto",
                                                    )
                                                    .changed();
                                                for n in 1..=16 {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.frame_threads,
                                                            n,
                                                            n.to_string(),
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(
                                            RichText::new("Max Muxing Queue Size").color(p.muted),
                                        );
                                        egui::ComboBox::from_id_salt("x265_max_mux")
                                            .width(combo_w)
                                            .selected_text(&s.max_muxing_queue_size)
                                            .show_ui(ui, |ui| {
                                                for opt in [
                                                    "default", "1024", "2048", "4096", "8192",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.max_muxing_queue_size,
                                                            opt.to_string(),
                                                            opt,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                    });
                            },
                        );

                        ui.add_space(gap);

                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                ui.horizontal(|ui| {
                                    changed |= ui
                                        .checkbox(&mut s.hdr10, "Force HDR10 signaling")
                                        .changed();
                                    ui.add_space(8.0);
                                    changed |= ui
                                        .checkbox(&mut s.hdr10_opt, "HDR10 Optimizations")
                                        .changed();
                                    ui.add_space(8.0);
                                    changed |= ui
                                        .checkbox(&mut s.repeat_headers, "Repeat Headers")
                                        .changed();
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            egui::ComboBox::from_id_salt("x265_bframes")
                                                .width(62.0)
                                                .selected_text(format!("{}", s.bframes))
                                                .show_ui(ui, |ui| {
                                                    for b in 0..=16 {
                                                        changed |= ui
                                                            .selectable_value(
                                                                &mut s.bframes,
                                                                b,
                                                                format!("{b}"),
                                                            )
                                                            .changed();
                                                    }
                                                });
                                            ui.add_space(6.0);
                                            ui.label(
                                                RichText::new("Maximum B frames").color(p.muted),
                                            );
                                        },
                                    );
                                });

                                ui.add_space(4.0);

                                ui.horizontal(|ui| {
                                    changed |= ui
                                        .checkbox(&mut s.intra_refresh, "Intra-refresh")
                                        .changed();
                                    ui.add_space(8.0);
                                    changed |= ui
                                        .checkbox(&mut s.intra_smoothing, "Intra-Smoothing")
                                        .changed();
                                    ui.add_space(8.0);
                                    changed |= ui.checkbox(&mut s.lossless, "Lossless").changed();
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let ba_label = X265_B_ADAPT
                                                .iter()
                                                .find(|(v, _)| *v == s.b_adapt)
                                                .map(|(_, l)| *l)
                                                .unwrap_or("full");
                                            egui::ComboBox::from_id_salt("x265_badapt")
                                                .width(68.0)
                                                .selected_text(ba_label)
                                                .show_ui(ui, |ui| {
                                                    for &(val, lbl) in X265_B_ADAPT {
                                                        changed |= ui
                                                            .selectable_value(
                                                                &mut s.b_adapt,
                                                                val,
                                                                lbl,
                                                            )
                                                            .changed();
                                                    }
                                                });
                                            ui.add_space(6.0);
                                            ui.label(RichText::new("B Adapt").color(p.muted));
                                        },
                                    );
                                });

                                ui.add_space(4.0);

                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [145.0, 22.0],
                                        egui::Label::new(
                                            RichText::new("Additional x265 params").color(p.muted),
                                        ),
                                    );
                                    ui.add_space(4.0);
                                    let mut params_str = s.x265_params.join(":");
                                    let field_w = ui.available_width().max(120.0);
                                    if ui
                                        .add_sized(
                                            [field_w, 22.0],
                                            egui::TextEdit::singleline(&mut params_str)
                                                .hint_text("key=val:key2=val2"),
                                        )
                                        .changed()
                                    {
                                        s.x265_params = params_str
                                            .split(':')
                                            .map(str::trim)
                                            .filter(|part| !part.is_empty())
                                            .map(ToString::to_string)
                                            .collect();
                                        changed = true;
                                    }
                                });

                                ui.add_space(4.0);

                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [145.0, 22.0],
                                        egui::Label::new(
                                            RichText::new("HDR10+ Metadata").color(p.muted),
                                        ),
                                    );
                                    ui.add_space(4.0);
                                    let tail_w = 266.0;
                                    let field_w = (ui.available_width() - tail_w).max(100.0);
                                    changed |= ui
                                        .add_sized(
                                            [field_w, 22.0],
                                            egui::TextEdit::singleline(&mut s.hdr10plus_metadata),
                                        )
                                        .changed();
                                    if has_hdr10_plus && ui.small_button("Extract").on_hover_text("Extract HDR10+ metadata from source video").clicked() {
                                        action = QualityPanelAction::ExtractHdr10Plus;
                                    }
                                    if icon_text_button(
                                        ui,
                                        Icon::Folder,
                                        "Browse",
                                        p.muted,
                                        p.text,
                                        p.surface,
                                        egui::Stroke::new(1.0_f32, p.border),
                                        22.0,
                                        false,
                                        13.0,
                                    )
                                    .clicked()
                                    {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .add_filter("JSON", &["json"])
                                            .pick_file()
                                        {
                                            s.hdr10plus_metadata =
                                                path.to_string_lossy().to_string();
                                            changed = true;
                                        }
                                    }
                                    let (warn_rect, warn_resp) = ui.allocate_exact_size(
                                        egui::vec2(16.0, 16.0),
                                        egui::Sense::hover(),
                                    );
                                    paint_icon(ui.painter(), warn_rect, Icon::Warning, p.warning);
                                    warn_resp.on_hover_text(
                                        "Requires an FFmpeg build compiled with x265 ENABLE_HDR10_PLUS support.",
                                    );
                                    changed |= ui
                                        .checkbox(&mut s.dhdr10_opt, "HDR10+ Optimizations")
                                        .changed();
                                });
                            },
                        );
                    });

                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[
                            (
                                "FFMPEG HEVC / H.265 Encoding Guide",
                                "https://trac.ffmpeg.org/wiki/Encode/H.265",
                            ),
                            (
                                "CodeCalamity UHD HDR Encoding Guide",
                                "https://codecalamity.com/encoding-uhd-4k-hdr10-videos-with-ffmpeg",
                            ),
                            (
                                "HDR10+ Metadata Extraction",
                                "https://github.com/cdgriffith/FastFlix/wiki/HDR10-Plus-Metadata-Extraction",
                            ),
                        ],
                    );
                }

                EncoderSettings::X264(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(120.0);
                                egui::Grid::new("x264_basic_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        egui::ComboBox::from_id_salt("x264_preset")
                                            .width(combo_w)
                                            .selected_text(&s.preset)
                                            .show_ui(ui, |ui| {
                                                for preset in [
                                                    "ultrafast",
                                                    "superfast",
                                                    "veryfast",
                                                    "faster",
                                                    "fast",
                                                    "medium",
                                                    "slow",
                                                    "slower",
                                                    "veryslow",
                                                    "placebo",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.preset,
                                                            preset.to_string(),
                                                            preset,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Max Muxing Queue Size").color(p.muted));
                                        egui::ComboBox::from_id_salt("x264_max_mux")
                                            .width(combo_w)
                                            .selected_text(&s.max_muxing_queue_size)
                                            .show_ui(ui, |ui| {
                                                for opt in ["default", "1024", "2048", "4096", "8192"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.max_muxing_queue_size,
                                                            opt.to_string(),
                                                            opt,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Tune").color(p.muted));
                                        let mut tune_str =
                                            s.tune.clone().unwrap_or_else(|| "default".to_string());
                                        egui::ComboBox::from_id_salt("x264_tune")
                                            .width(combo_w)
                                            .selected_text(&tune_str)
                                            .show_ui(ui, |ui| {
                                                for t in [
                                                    "default",
                                                    "film",
                                                    "animation",
                                                    "grain",
                                                    "stillimage",
                                                    "psnr",
                                                    "ssim",
                                                    "zerolatency",
                                                    "fastdecode",
                                                ] {
                                                    if ui
                                                        .selectable_value(
                                                            &mut tune_str,
                                                            t.to_string(),
                                                            t,
                                                        )
                                                        .changed()
                                                    {
                                                        s.tune = if t == "default" {
                                                            None
                                                        } else {
                                                            Some(t.to_string())
                                                        };
                                                        changed = true;
                                                    }
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Profile").color(p.muted));
                                        egui::ComboBox::from_id_salt("x264_profile")
                                            .width(combo_w)
                                            .selected_text(&s.profile)
                                            .show_ui(ui, |ui| {
                                                for pr in [
                                                    "default", "baseline", "main", "high",
                                                    "high10", "high422", "high444",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.profile,
                                                            pr.to_string(),
                                                            pr,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(RichText::new("Bit Depth").color(p.muted));
                                        egui::ComboBox::from_id_salt("x264_pix")
                                            .width(combo_w)
                                            .selected_text(pix_fmt_label(&s.pix_fmt))
                                            .show_ui(ui, |ui| {
                                                for pf in [
                                                    "yuv420p",
                                                    "yuv420p10le",
                                                    "yuv422p",
                                                    "yuv444p",
                                                    "yuv422p10le",
                                                    "yuv444p10le",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.pix_fmt,
                                                            pf.to_string(),
                                                            pix_fmt_label(pf),
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                    });
                            },
                        );

                        ui.add_space(gap);

                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "x264",
                                    "CRF",
                                    X264_CRFS,
                                    23.0,
                                    "4000k",
                                    &mut s.crf,
                                    &mut s.bitrate,
                                    Some(&mut s.bitrate_passes),
                                );
                            },
                        );
                    });

                    centered_divider(ui, p, "Advanced");

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(120.0);
                                egui::Grid::new("x264_adv_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("AQ Mode").color(p.muted));
                                        egui::ComboBox::from_id_salt("x264_aq")
                                            .width(combo_w)
                                            .selected_text(&s.aq_mode)
                                            .show_ui(ui, |ui| {
                                                for aq in [
                                                    "default",
                                                    "none",
                                                    "variance",
                                                    "autovariance",
                                                    "autovariance-biased",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.aq_mode,
                                                            aq.to_string(),
                                                            aq,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Level").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.level),
                                            )
                                            .changed();
                                        ui.end_row();
                                        changed |= ui.checkbox(&mut s.lossless, "Lossless").changed();
                                        ui.label("");
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Psy-RD").color(p.muted));
                                    let mut psy = s.psy_rd.clone().unwrap_or_default();
                                    if ui
                                        .add_sized(
                                            [120.0, 22.0],
                                            egui::TextEdit::singleline(&mut psy)
                                                .hint_text("1.0:0.0"),
                                        )
                                        .changed()
                                    {
                                        s.psy_rd = if psy.trim().is_empty() {
                                            None
                                        } else {
                                            Some(psy)
                                        };
                                        changed = true;
                                    }
                                });
                            },
                        );
                    });

                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[(
                            "FFMPEG AVC / H.264 Encoding Guide",
                            "https://trac.ffmpeg.org/wiki/Encode/H.264",
                        )],
                    );
                }

                EncoderSettings::HevcNvenc(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 135.0).max(115.0);
                                egui::Grid::new("hevc_nvenc_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_preset")
                                            .width(combo_w)
                                            .selected_text(&s.preset)
                                            .show_ui(ui, |ui| {
                                                for preset in [
                                                    "slow", "medium", "fast", "p1", "p2", "p3",
                                                    "p4", "p5", "p6", "p7",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.preset,
                                                            preset.to_string(),
                                                            preset,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Max Muxing Queue Size").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_max_mux")
                                            .width(combo_w)
                                            .selected_text(&s.max_muxing_queue_size)
                                            .show_ui(ui, |ui| {
                                                for opt in ["default", "1024", "2048", "4096", "8192"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.max_muxing_queue_size,
                                                            opt.to_string(),
                                                            opt,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Tune").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_tune")
                                            .width(combo_w)
                                            .selected_text(&s.tune)
                                            .show_ui(ui, |ui| {
                                                for t in ["hq", "uhq", "ll", "ull", "lossless"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.tune,
                                                            t.to_string(),
                                                            t,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Profile").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_profile")
                                            .width(combo_w)
                                            .selected_text(&s.profile)
                                            .show_ui(ui, |ui| {
                                                for pr in ["main", "main10", "rext"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.profile,
                                                            pr.to_string(),
                                                            pr,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Bit Depth").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_pix")
                                            .width(combo_w)
                                            .selected_text(&s.pix_fmt)
                                            .show_ui(ui, |ui| {
                                                for (lbl, pf) in [
                                                    ("8-bit: yuv420p", "yuv420p"),
                                                    ("10-bit: p010le", "p010le"),
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.pix_fmt,
                                                            pf.to_string(),
                                                            lbl,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Tier").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_tier")
                                            .width(combo_w)
                                            .selected_text(&s.tier)
                                            .show_ui(ui, |ui| {
                                                for tier in ["main", "high"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.tier,
                                                            tier.to_string(),
                                                            tier,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Spatial AQ").color(p.muted));
                                        let mut sp_on = s.spatial_aq != 0;
                                        egui::ComboBox::from_id_salt("hevc_nvenc_spatial_aq")
                                            .width(combo_w)
                                            .selected_text(if sp_on { "on" } else { "off" })
                                            .show_ui(ui, |ui| {
                                                if ui.selectable_value(&mut sp_on, false, "off").changed() {
                                                    s.spatial_aq = 0;
                                                    changed = true;
                                                }
                                                if ui.selectable_value(&mut sp_on, true, "on").changed() {
                                                    s.spatial_aq = 1;
                                                    changed = true;
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Multipass").color(p.muted));
                                        egui::ComboBox::from_id_salt("hevc_nvenc_mp")
                                            .width(combo_w)
                                            .selected_text(&s.multipass)
                                            .show_ui(ui, |ui| {
                                                for mp in ["disabled", "qres", "fullres"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.multipass,
                                                            mp.to_string(),
                                                            mp,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "hevc_nvenc",
                                    "QP",
                                    NVENC_CRFS,
                                    24.0,
                                    "6000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                    None,
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("RC Lookahead").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.rc_lookahead).range(0..=64))
                                        .changed();
                                    ui.add_space(12.0);
                                    ui.label(RichText::new("GPU").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.gpu).range(-1..=8))
                                        .changed();
                                });
                                ui.add_space(4.0);
                                changed |= ui
                                    .checkbox(&mut s.hw_accel, "Hardware Decoding")
                                    .changed();
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Temporal AQ").color(p.muted));
                                    let mut t_on = s.temporal_aq != 0;
                                    egui::ComboBox::from_id_salt("hevc_nvenc_temporal_aq")
                                        .width(62.0)
                                        .selected_text(if t_on { "on" } else { "off" })
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_value(&mut t_on, false, "off").changed() {
                                                s.temporal_aq = 0;
                                                changed = true;
                                            }
                                            if ui.selectable_value(&mut t_on, true, "on").changed() {
                                                s.temporal_aq = 1;
                                                changed = true;
                                            }
                                        });
                                    ui.add_space(12.0);
                                    ui.label(RichText::new("AQ Strength").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.aq_strength).range(1..=15))
                                        .changed();
                                    ui.add_space(12.0);
                                    ui.label(RichText::new("CQ").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.cq).range(0..=51))
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui
                                        .checkbox(&mut s.weighted_pred, "Weighted Prediction")
                                        .changed();
                                });
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    changed |= ui
                                        .checkbox(&mut s.unidir_b, "Unidirectional B")
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui
                                        .checkbox(&mut s.no_scenecut, "No Scenecut")
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[],
                    );
                }

                EncoderSettings::Av1Nvenc(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 135.0).max(115.0);
                                egui::Grid::new("av1_nvenc_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        egui::ComboBox::from_id_salt("av1_nvenc_preset")
                                            .width(combo_w)
                                            .selected_text(&s.preset)
                                            .show_ui(ui, |ui| {
                                                for preset in
                                                    ["p1", "p2", "p3", "p4", "p5", "p6", "p7"]
                                                {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.preset,
                                                            preset.to_string(),
                                                            preset,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Tune").color(p.muted));
                                        egui::ComboBox::from_id_salt("av1_nvenc_tune")
                                            .width(combo_w)
                                            .selected_text(&s.tune)
                                            .show_ui(ui, |ui| {
                                                for t in ["hq", "uhq", "ll", "ull", "lossless"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.tune,
                                                            t.to_string(),
                                                            t,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Bit Depth").color(p.muted));
                                        egui::ComboBox::from_id_salt("av1_nvenc_pix")
                                            .width(combo_w)
                                            .selected_text(&s.pix_fmt)
                                            .show_ui(ui, |ui| {
                                                for (lbl, pf) in [
                                                    ("8-bit: yuv420p", "yuv420p"),
                                                    ("10-bit: p010le", "p010le"),
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.pix_fmt,
                                                            pf.to_string(),
                                                            lbl,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Multipass").color(p.muted));
                                        egui::ComboBox::from_id_salt("av1_nvenc_mp")
                                            .width(combo_w)
                                            .selected_text(&s.multipass)
                                            .show_ui(ui, |ui| {
                                                for mp in ["disabled", "qres", "fullres"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.multipass,
                                                            mp.to_string(),
                                                            mp,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Max Muxing Queue Size").color(p.muted));
                                        egui::ComboBox::from_id_salt("av1_nvenc_max_mux")
                                            .width(combo_w)
                                            .selected_text(&s.max_muxing_queue_size)
                                            .show_ui(ui, |ui| {
                                                for opt in ["default", "1024", "2048", "4096", "8192"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.max_muxing_queue_size,
                                                            opt.to_string(),
                                                            opt,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "av1_nvenc",
                                    "QP",
                                    NVENC_CRFS,
                                    26.0,
                                    "5000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                    None,
                                );
                                ui.add_space(6.0);
                                changed |= ui
                                    .checkbox(&mut s.hw_accel, "Hardware Decoding")
                                    .changed();
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("CQ").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.cq).range(0..=63))
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[],
                    );
                }

                EncoderSettings::SvtAv1(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 135.0).max(115.0);
                                egui::Grid::new("svt_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.speed),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Bit Depth").color(p.muted));
                                        egui::ComboBox::from_id_salt("svt_pix")
                                            .width(combo_w)
                                            .selected_text(pix_fmt_label(&s.pix_fmt))
                                            .show_ui(ui, |ui| {
                                                for pf in ["yuv420p", "yuv420p10le"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.pix_fmt,
                                                            pf.to_string(),
                                                            pix_fmt_label(pf),
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Tile Rows").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.tile_rows),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Tile Columns").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.tile_columns),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Scene Detection").color(p.muted));
                                        changed |= ui
                                            .checkbox(&mut s.scene_detection, "enabled")
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Sharpness").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.sharpness),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Fast Decode").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.fast_decode),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "svt_av1",
                                    "CRF",
                                    SVT_AV1_QPS,
                                    24.0,
                                    "3000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                    None,
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Film Grain").color(p.muted));
                                    changed |= ui
                                        .add(egui::Slider::new(&mut s.film_grain, 0..=50))
                                        .changed();
                                });
                                ui.horizontal_wrapped(|ui| {
                                    changed |= ui
                                        .checkbox(&mut s.film_grain_denoise, "Film Grain Denoise")
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui.checkbox(&mut s.lossless, "Lossless").changed();
                                    ui.add_space(12.0);
                                    changed |= ui
                                        .checkbox(&mut s.enable_variance_boost, "Variance Boost")
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui.checkbox(&mut s.enable_qm, "Enable QM").changed();
                                    ui.add_space(12.0);
                                    changed |= ui
                                        .checkbox(&mut s.single_pass, "Single Pass")
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[(
                            "SVT-AV1 Encoding Guide",
                            "https://gitlab.com/AOMediaCodec/SVT-AV1/-/blob/master/Docs/Ffmpeg.md",
                        )],
                    );
                }

                EncoderSettings::AomAv1(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("aom_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("CPU Used").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.cpu_used),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Usage").color(p.muted));
                                        egui::ComboBox::from_id_salt("aom_usage")
                                            .width(combo_w)
                                            .selected_text(&s.usage)
                                            .show_ui(ui, |ui| {
                                                for u in ["good", "realtime", "allintra"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.usage,
                                                            u.to_string(),
                                                            u,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "aom_av1",
                                    "CRF",
                                    AOM_CRFS,
                                    26.0,
                                    "2000k",
                                    &mut s.crf,
                                    &mut s.bitrate,
                                    None,
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Denoise Level").color(p.muted));
                                    changed |= ui
                                        .add(egui::Slider::new(&mut s.denoise_noise_level, 0..=50))
                                        .changed();
                                });
                                ui.horizontal(|ui| {
                                    changed |= ui.checkbox(&mut s.single_pass, "1-pass").changed();
                                    ui.add_space(16.0);
                                    changed |= ui.checkbox(&mut s.lossless, "Lossless").changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[(
                            "FFMPEG AV1 Encoding Guide",
                            "https://trac.ffmpeg.org/wiki/Encode/AV1",
                        )],
                    );
                }

                EncoderSettings::Rav1e(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 125.0).max(115.0);
                                egui::Grid::new("rav1e_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Speed").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.speed),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Tune").color(p.muted));
                                        egui::ComboBox::from_id_salt("rav1e_tune")
                                            .width(combo_w)
                                            .selected_text(&s.tune)
                                            .show_ui(ui, |ui| {
                                                for t in ["default", "Psychovisual", "Psnr"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.tune,
                                                            t.to_string(),
                                                            t,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Scene Detection").color(p.muted));
                                        changed |= ui
                                            .checkbox(&mut s.scene_detection, "enabled")
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_crf_bitrate_modes(
                                    ui,
                                    p,
                                    "rav1e",
                                    "QP",
                                    RAV1E_QPS,
                                    80.0,
                                    "3000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                    None,
                                );
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Photon Noise").color(p.muted));
                                    changed |= ui
                                        .add(egui::Slider::new(&mut s.photon_noise, 0..=64))
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        Some(&mut s.extra_both_passes),
                        &[(
                            "rav1e github",
                            "https://github.com/xiph/rav1e/blob/master/README.md",
                        )],
                    );
                }

                EncoderSettings::VaapiH264(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("vaapi_h264_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("RC Mode").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.rc_mode),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_opt_i32_modes(
                                    ui,
                                    p,
                                    "vaapi_h264",
                                    "QP",
                                    NVENC_CRFS,
                                    23,
                                    "4000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                );
                            },
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Device").color(p.muted));
                        changed |= ui
                            .add_sized(
                                [160.0, 22.0],
                                egui::TextEdit::singleline(&mut s.vaapi_device),
                            )
                            .changed();
                        ui.add_space(12.0);
                        ui.label(RichText::new("Async Depth").color(p.muted));
                        changed |= ui
                            .add(egui::DragValue::new(&mut s.async_depth).range(1..=16))
                            .changed();
                        ui.add_space(12.0);
                        changed |= ui.checkbox(&mut s.low_power, "Low Power").changed();
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        None,
                        &[(
                            "VAAPI FFmpeg encoding",
                            "https://trac.ffmpeg.org/wiki/Hardware/VAAPI",
                        )],
                    );
                }

                EncoderSettings::VaapiHevc(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("vaapi_hevc_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("RC Mode").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.rc_mode),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Bit Depth").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.bit_depth),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_opt_i32_modes(
                                    ui,
                                    p,
                                    "vaapi_hevc",
                                    "QP",
                                    NVENC_CRFS,
                                    24,
                                    "4000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                );
                            },
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Device").color(p.muted));
                        changed |= ui
                            .add_sized(
                                [160.0, 22.0],
                                egui::TextEdit::singleline(&mut s.vaapi_device),
                            )
                            .changed();
                        ui.add_space(12.0);
                        changed |= ui.checkbox(&mut s.low_power, "Low Power").changed();
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        None,
                        &[(
                            "VAAPI FFmpeg encoding",
                            "https://trac.ffmpeg.org/wiki/Hardware/VAAPI",
                        )],
                    );
                }

                EncoderSettings::VaapiMpeg2(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("vaapi_mpeg2_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("RC Mode").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.rc_mode),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_opt_i32_modes(
                                    ui,
                                    p,
                                    "vaapi_mpeg2",
                                    "QP",
                                    NVENC_CRFS,
                                    12,
                                    "4000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                );
                            },
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Device").color(p.muted));
                        changed |= ui
                            .add_sized(
                                [160.0, 22.0],
                                egui::TextEdit::singleline(&mut s.vaapi_device),
                            )
                            .changed();
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        None,
                        &[(
                            "VAAPI FFmpeg encoding",
                            "https://trac.ffmpeg.org/wiki/Hardware/VAAPI",
                        )],
                    );
                }

                EncoderSettings::VaapiVp9(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("vaapi_vp9_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("RC Mode").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.rc_mode),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_opt_i32_modes(
                                    ui,
                                    p,
                                    "vaapi_vp9",
                                    "QP",
                                    VP9_CRFS,
                                    26,
                                    "4000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                );
                            },
                        );
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Device").color(p.muted));
                        changed |= ui
                            .add_sized(
                                [160.0, 22.0],
                                egui::TextEdit::singleline(&mut s.vaapi_device),
                            )
                            .changed();
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        None,
                        &[(
                            "VAAPI FFmpeg encoding",
                            "https://trac.ffmpeg.org/wiki/Hardware/VAAPI",
                        )],
                    );
                }

                EncoderSettings::H264VideoToolbox(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= ui
                                    .checkbox(&mut s.allow_sw, "Allow Software Encoding")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut s.require_sw, "Require Software Encoding")
                                    .changed();
                                changed |= ui.checkbox(&mut s.realtime, "Realtime").changed();
                                changed |= ui
                                    .checkbox(&mut s.frames_before, "Frames Before")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut s.frames_after, "Frames After")
                                    .changed();
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_opt_i32_modes(
                                    ui,
                                    p,
                                    "h264_vt",
                                    "Q",
                                    VP9_CRFS,
                                    60,
                                    "4000k",
                                    &mut s.q,
                                    &mut s.bitrate,
                                );
                                ui.add_space(6.0);
                                changed |= ui
                                    .checkbox(&mut s.constant_bit_rate, "Constant Bit Rate")
                                    .changed();
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::HevcVideoToolbox(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= ui
                                    .checkbox(&mut s.allow_sw, "Allow Software Encoding")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut s.require_sw, "Require Software Encoding")
                                    .changed();
                                changed |= ui.checkbox(&mut s.realtime, "Realtime").changed();
                                changed |= ui
                                    .checkbox(&mut s.frames_before, "Frames Before")
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut s.frames_after, "Frames After")
                                    .changed();
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_opt_i32_modes(
                                    ui,
                                    p,
                                    "hevc_vt",
                                    "Q",
                                    VP9_CRFS,
                                    60,
                                    "4000k",
                                    &mut s.q,
                                    &mut s.bitrate,
                                );
                                ui.add_space(6.0);
                                changed |= ui
                                    .checkbox(&mut s.constant_bit_rate, "Constant Bit Rate")
                                    .changed();
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::Vp9(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 125.0).max(115.0);
                                egui::Grid::new("vp9_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Speed").color(p.muted));
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut s.speed).range(0..=5))
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Quality").color(p.muted));
                                        egui::ComboBox::from_id_salt("vp9_quality")
                                            .width(combo_w)
                                            .selected_text(&s.quality)
                                            .show_ui(ui, |ui| {
                                                for q in ["realtime", "good", "best"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.quality,
                                                            q.to_string(),
                                                            q,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Profile").color(p.muted));
                                        changed |= ui
                                            .add(egui::DragValue::new(&mut s.profile).range(0..=3))
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Tile Columns").color(p.muted));
                                        changed |= ui
                                            .add(
                                                egui::DragValue::new(&mut s.tile_columns)
                                                    .range(-1..=6),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Tile Rows").color(p.muted));
                                        changed |= ui
                                            .add(
                                                egui::DragValue::new(&mut s.tile_rows)
                                                    .range(-1..=2),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                                changed |= show_i32_modes(
                                    ui,
                                    p,
                                    "vp9",
                                    "CRF",
                                    VP9_CRFS,
                                    "1800k",
                                    &mut s.crf,
                                    &mut s.bitrate,
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    changed |= ui
                                        .checkbox(&mut s.single_pass, "Single Pass")
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui
                                        .checkbox(&mut s.row_mt, "Row multithreading")
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui
                                        .checkbox(&mut s.fast_first_pass, "Fast First Pass")
                                        .changed();
                                    ui.add_space(12.0);
                                    changed |= ui.checkbox(&mut s.lossless, "Lossless").changed();
                                });
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Lag in Frames").color(p.muted));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut s.lag_in_frames)
                                                .range(0..=25),
                                        )
                                        .changed();
                                    ui.add_space(12.0);
                                    ui.label(RichText::new("Auto Alt Ref").color(p.muted));
                                    changed |= ui
                                        .add(
                                            egui::DragValue::new(&mut s.auto_alt_ref).range(0..=6),
                                        )
                                        .changed();
                                    ui.add_space(12.0);
                                    ui.label(RichText::new("Threads").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.threads).range(0..=32))
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        None,
                        &[
                            (
                                "FFMPEG VP9 Encoding Guide",
                                "https://trac.ffmpeg.org/wiki/Encode/VP9",
                            ),
                            (
                                "Google's VP9 HDR Encoding Guide",
                                "https://developers.google.com/media/vp9/hdr-encoding/",
                            ),
                        ],
                    );
                }

                EncoderSettings::Vvc(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("vvc_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        egui::ComboBox::from_id_salt("vvc_preset")
                                            .width(combo_w)
                                            .selected_text(&s.preset)
                                            .show_ui(ui, |ui| {
                                                for pr in [
                                                    "faster", "fast", "medium", "slow", "slower",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.preset,
                                                            pr.to_string(),
                                                            pr,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("Tier").color(p.muted));
                                        egui::ComboBox::from_id_salt("vvc_tier")
                                            .width(combo_w)
                                            .selected_text(&s.tier)
                                            .show_ui(ui, |ui| {
                                                for t in ["main", "high"] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.tier,
                                                            t.to_string(),
                                                            t,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(RichText::new("IDC Level").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.level),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                changed |= show_i32_modes(
                                    ui,
                                    p,
                                    "vvc",
                                    "QP",
                                    VVC_QPS,
                                    "3000k",
                                    &mut s.qp,
                                    &mut s.bitrate,
                                );
                            },
                        );
                    });

                    centered_divider(ui, p, "Advanced");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Period").color(p.muted));
                        changed |= ui
                            .add(egui::DragValue::new(&mut s.period).range(0..=1000))
                            .changed();
                        ui.add_space(14.0);
                        ui.label(RichText::new("Threads").color(p.muted));
                        changed |= ui
                            .add(egui::DragValue::new(&mut s.threads).range(0..=64))
                            .changed();
                        ui.add_space(14.0);
                        changed |= ui.checkbox(&mut s.ifp, "Intra Period (IFP)").changed();
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::SvtAv1Avif(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 115.0).max(115.0);
                                egui::Grid::new("avif_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Preset").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.speed),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("Tune").color(p.muted));
                                        changed |= ui
                                            .add_sized(
                                                [combo_w, 22.0],
                                                egui::TextEdit::singleline(&mut s.tune),
                                            )
                                            .changed();
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("CRF").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.crf).range(0..=63))
                                        .changed();
                                    ui.add_space(16.0);
                                    ui.label(RichText::new("Film Grain").color(p.muted));
                                    changed |= ui
                                        .add(egui::DragValue::new(&mut s.film_grain).range(0..=50))
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(
                        ui,
                        p,
                        &mut s.extra,
                        None,
                        &[(
                            "SVT-AV1 Encoding Guide",
                            "https://gitlab.com/AOMediaCodec/SVT-AV1/-/blob/master/Docs/Ffmpeg.md",
                        )],
                    );
                }

                EncoderSettings::Gif(s) => {
                    egui::Grid::new("gif_grid")
                        .num_columns(2)
                        .spacing([14.0, 7.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Dither").color(p.muted));
                            changed |= ui
                                .add_sized(
                                    [180.0, 22.0],
                                    egui::TextEdit::singleline(&mut s.dither),
                                )
                                .changed();
                            ui.end_row();
                            ui.label(RichText::new("FPS").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.fps).range(1..=60))
                                .changed();
                            ui.end_row();
                            ui.label(RichText::new("Max Colors").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.max_colors).range(2..=256))
                                .changed();
                            ui.end_row();
                            ui.label(RichText::new("Statistics Mode").color(p.muted));
                            egui::ComboBox::from_id_salt("gif_stats_mode")
                                .width(120.0)
                                .selected_text(&s.stats_mode)
                                .show_ui(ui, |ui| {
                                    for m in ["full", "diff", "single"] {
                                        changed |= ui
                                            .selectable_value(&mut s.stats_mode, m.to_string(), m)
                                            .changed();
                                    }
                                });
                            ui.end_row();
                            ui.label(RichText::new("Max Width").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.max_width).range(64..=3840))
                                .changed();
                            ui.end_row();
                        });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::Gifski(s) => {
                    egui::Grid::new("gifski_grid")
                        .num_columns(2)
                        .spacing([14.0, 7.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("FPS").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.fps).range(1..=50))
                                .changed();
                            ui.end_row();
                            ui.label(RichText::new("Quality").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.quality).range(1..=100))
                                .changed();
                            ui.end_row();
                            ui.label(RichText::new("Max Width").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.max_width).range(64..=3840))
                                .changed();
                            ui.end_row();
                        });
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut s.fast, "Fast Mode").changed();
                        ui.add_space(12.0);
                        changed |= ui.checkbox(&mut s.once, "Play Once").changed();
                        ui.add_space(12.0);
                        changed |= ui.checkbox(&mut s.extra_quality, "Extra").changed();
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::Webp(s) => {
                    let (left_w, right_w, gap) = two_col_widths(ui);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let combo_w = (left_w - 135.0).max(115.0);
                                egui::Grid::new("webp_left")
                                    .num_columns(2)
                                    .spacing([12.0, 7.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("lossless").color(p.muted));
                                        changed |= ui.checkbox(&mut s.lossless, "yes").changed();
                                        ui.end_row();
                                        ui.label(RichText::new("compression level").color(p.muted));
                                        changed |= ui
                                            .add(
                                                egui::DragValue::new(&mut s.compression)
                                                    .range(0..=6),
                                            )
                                            .changed();
                                        ui.end_row();
                                        ui.label(RichText::new("preset").color(p.muted));
                                        egui::ComboBox::from_id_salt("webp_preset")
                                            .width(combo_w)
                                            .selected_text(&s.preset)
                                            .show_ui(ui, |ui| {
                                                for pr in [
                                                    "none", "default", "picture", "photo",
                                                    "drawing", "icon", "text",
                                                ] {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.preset,
                                                            pr.to_string(),
                                                            pr,
                                                        )
                                                        .changed();
                                                }
                                            });
                                        ui.end_row();
                                    });
                            },
                        );
                        ui.add_space(gap);
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("qscale / Quality").color(p.muted));
                                    changed |= ui
                                        .add(egui::Slider::new(&mut s.quality, 0..=100))
                                        .changed();
                                });
                            },
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::Modify(s) => {
                    ui.vertical(|ui| {
                        changed |= ui
                            .checkbox(&mut s.strip_metadata, "Strip Metadata")
                            .changed();
                        ui.add_space(4.0);
                        changed |= ui.checkbox(&mut s.faststart, "MP4 +faststart").changed();
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [130.0, 22.0],
                                egui::Label::new(
                                    RichText::new("Add Audio Track:").color(p.muted),
                                ),
                            );
                            changed |= ui
                                .add_sized(
                                    [280.0, 22.0],
                                    egui::TextEdit::singleline(&mut s.add_audio_track)
                                        .hint_text("Optional audio file path"),
                                )
                                .changed();
                            if ui.button("Browse").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter(
                                        "Audio",
                                        &["aac", "m4a", "ac3", "eac3", "flac", "opus", "ogg", "mp3", "wav", "mka"],
                                    )
                                    .pick_file()
                                {
                                    s.add_audio_track = path.to_string_lossy().to_string();
                                    changed = true;
                                }
                            }
                            if !s.add_audio_track.is_empty() && ui.small_button("Clear").clicked() {
                                s.add_audio_track.clear();
                                changed = true;
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [130.0, 22.0],
                                egui::Label::new(
                                    RichText::new("Add Subtitle Track:").color(p.muted),
                                ),
                            );
                            changed |= ui
                                .add_sized(
                                    [280.0, 22.0],
                                    egui::TextEdit::singleline(&mut s.add_subtitle_track)
                                        .hint_text("Optional subtitle file path"),
                                )
                                .changed();
                            if ui.button("Browse").clicked() {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Subtitles", &["srt", "ass", "ssa", "vtt", "sub", "sup"])
                                    .pick_file()
                                {
                                    s.add_subtitle_track = path.to_string_lossy().to_string();
                                    changed = true;
                                }
                            }
                            if !s.add_subtitle_track.is_empty() && ui.small_button("Clear").clicked() {
                                s.add_subtitle_track.clear();
                                changed = true;
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Note: start and end time will be ignored")
                                .color(p.muted),
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }

                EncoderSettings::NVEncCHevc(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "NVEncC", "hevc", resize_dims);
                }
                EncoderSettings::NVEncCAvc(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "NVEncC", "h264", resize_dims);
                }
                EncoderSettings::NVEncCAv1(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "NVEncC", "av1", resize_dims);
                }
                EncoderSettings::QSVEncCHevc(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "QSVEncC", "hevc", resize_dims);
                }
                EncoderSettings::QSVEncCAvc(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "QSVEncC", "h264", resize_dims);
                }
                EncoderSettings::QSVEncCAv1(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "QSVEncC", "av1", resize_dims);
                }
                EncoderSettings::VCEEncCHevc(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "VCEEncC", "hevc", resize_dims);
                }
                EncoderSettings::VCEEncCAvc(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "VCEEncC", "h264", resize_dims);
                }
                EncoderSettings::VCEEncCAv1(s) => {
                    changed |= show_rigaya_panel(ui, p, s, "VCEEncC", "av1", resize_dims);
                }

                EncoderSettings::Copy(s) => {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("This will just copy the video track as is.")
                                .color(p.muted),
                        );
                        ui.label(
                            RichText::new("No crop, scale, nor any other filters will be applied.")
                                .color(p.muted),
                        );
                        ui.label(
                            RichText::new(
                                "Rotation and flip will be set as display metadata for supported containers (MP4, MOV, MKV).",
                            )
                            .color(p.muted),
                        );
                    });
                    changed |= show_custom_ffmpeg_footer(ui, p, &mut s.extra, None, &[]);
                }
            }
        });
    });

    (changed, action)
}

fn show_rigaya_panel(
    ui: &mut egui::Ui,
    p: &Palette,
    s: &mut RigayaSettings,
    family: &str,
    codec: &str,
    resize_dims: Option<((u32, u32), (u32, u32))>,
) -> bool {
    let mut changed = false;
    let id_prefix = format!("rigaya_{family}_{codec}");
    let is_nvenc = family == "NVEncC";
    let is_qsv = family == "QSVEncC";
    let is_vce = family == "VCEEncC";
    let is_hevc = codec == "hevc";
    let is_avc = codec == "h264";
    let is_av1 = codec == "av1";

    let presets: &[&str] = match family {
        "NVEncC" => &[
            "default",
            "performance",
            "quality",
            "P1",
            "P2",
            "P3",
            "P4",
            "P5",
            "P6",
            "P7",
        ],
        "QSVEncC" => &[
            "best", "higher", "high", "balanced", "fast", "faster", "fastest",
        ],
        _ if is_av1 => &["balanced", "fast", "slow", "slower"],
        _ => &["balanced", "fast", "slow"],
    };
    let profiles: &[&str] = match codec {
        "hevc" => &["auto", "main", "main10", "main444"],
        "h264" => &["auto", "baseline", "main", "high", "high10", "high422", "high444"],
        _ => &["auto", "main", "high"],
    };
    let (custom_title, docs_label, docs_url) = match family {
        "NVEncC" => (
            "Custom NVEncC options",
            "NVEncC Options",
            "https://github.com/rigaya/NVEnc/blob/master/NVEncC_Options.en.md",
        ),
        "QSVEncC" => (
            "Custom QSVEncC options",
            "QSVEncC Options",
            "https://github.com/rigaya/QSVEnc/blob/master/QSVEncC_Options.en.md",
        ),
        _ => (
            "Custom VCEEncC options",
            "VCEEncC Options",
            "https://github.com/rigaya/VCEEnc/blob/master/VCEEncC_Options.en.md",
        ),
    };

    let (left_w, right_w, gap) = two_col_widths(ui);

    // Band 1: Left basic options | Right CQP / Bitrate mode selector (matching FastFlix)
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        ui.allocate_ui_with_layout(
            egui::vec2(left_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let combo_w = (left_w - 135.0).max(115.0);
                egui::Grid::new(format!("{id_prefix}_basic_left"))
                    .num_columns(2)
                    .spacing([10.0, 7.0])
                    .show(ui, |ui| {
                        // Row 0: Preset (all rigaya encoders)
                        ui.label(RichText::new("Preset").color(p.muted));
                        egui::ComboBox::from_id_salt(format!("{id_prefix}_preset"))
                            .width(combo_w)
                            .selected_text(&s.preset)
                            .show_ui(ui, |ui| {
                                for &pr in presets {
                                    changed |= ui
                                        .selectable_value(&mut s.preset, pr.to_string(), pr)
                                        .changed();
                                }
                            });
                        ui.end_row();

                        if is_nvenc {
                            // Row 1: Profile + Tier (HEVC) or Profile (AVC/AV1)
                            ui.label(RichText::new("Profile").color(p.muted));
                            if is_hevc {
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt(format!("{id_prefix}_profile"))
                                        .width(74.0)
                                        .selected_text(&s.profile)
                                        .show_ui(ui, |ui| {
                                            for &pr in profiles {
                                                changed |= ui
                                                    .selectable_value(
                                                        &mut s.profile,
                                                        pr.to_string(),
                                                        pr,
                                                    )
                                                    .changed();
                                            }
                                        });
                                    ui.add_space(6.0);
                                    ui.label(RichText::new("Tier").color(p.muted));
                                    egui::ComboBox::from_id_salt(format!("{id_prefix}_tier"))
                                        .width(64.0)
                                        .selected_text(&s.tier)
                                        .show_ui(ui, |ui| {
                                            for t in ["main", "high"] {
                                                changed |= ui
                                                    .selectable_value(
                                                        &mut s.tier,
                                                        t.to_string(),
                                                        t,
                                                    )
                                                    .changed();
                                            }
                                        });
                                });
                            } else {
                                egui::ComboBox::from_id_salt(format!("{id_prefix}_profile"))
                                    .width(combo_w)
                                    .selected_text(&s.profile)
                                    .show_ui(ui, |ui| {
                                        for &pr in profiles {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut s.profile,
                                                    pr.to_string(),
                                                    pr,
                                                )
                                                .changed();
                                        }
                                    });
                            }
                            ui.end_row();

                            // Row 2: Multipass
                            ui.label(RichText::new("Multipass").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_mp"))
                                .width(combo_w)
                                .selected_text(&s.multipass)
                                .show_ui(ui, |ui| {
                                    for mp in ["none", "2pass-quarter", "2pass-full"] {
                                        changed |= ui
                                            .selectable_value(
                                                &mut s.multipass,
                                                mp.to_string(),
                                                mp,
                                            )
                                            .changed();
                                    }
                                });
                            ui.end_row();

                            // Row 3: Lookahead
                            ui.label(RichText::new("Lookahead").color(p.muted));
                            let la_disp = if s.lookahead == 0 {
                                "off".to_string()
                            } else {
                                s.lookahead.to_string()
                            };
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_lookahead"))
                                .width(combo_w)
                                .selected_text(la_disp)
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(&mut s.lookahead, 0, "off")
                                        .changed();
                                    for n in 1..=32u16 {
                                        changed |= ui
                                            .selectable_value(&mut s.lookahead, n, n.to_string())
                                            .changed();
                                    }
                                });
                            ui.end_row();
                        } else if is_qsv {
                            // QSVEncC: Profile (AVC only), Tune, QP Mode, Lookahead
                            if is_avc {
                                ui.label(RichText::new("Profile").color(p.muted));
                                egui::ComboBox::from_id_salt(format!("{id_prefix}_profile"))
                                    .width(combo_w)
                                    .selected_text(&s.profile)
                                    .show_ui(ui, |ui| {
                                        for &pr in profiles {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut s.profile,
                                                    pr.to_string(),
                                                    pr,
                                                )
                                                .changed();
                                        }
                                    });
                                ui.end_row();
                            }

                            ui.label(RichText::new("Tune").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_tune"))
                                .width(combo_w)
                                .selected_text(&s.tune)
                                .show_ui(ui, |ui| {
                                    for t in [
                                        "default",
                                        "psnr",
                                        "ssim",
                                        "ms_ssim",
                                        "vmaf",
                                        "perceptual",
                                    ] {
                                        changed |= ui
                                            .selectable_value(&mut s.tune, t.to_string(), t)
                                            .changed();
                                    }
                                });
                            ui.end_row();

                            ui.label(RichText::new("QP Mode").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_rc"))
                                .width(combo_w)
                                .selected_text(&s.rc_mode)
                                .show_ui(ui, |ui| {
                                    for rc in ["cqp", "vbr", "qvbr"] {
                                        changed |= ui
                                            .selectable_value(&mut s.rc_mode, rc.to_string(), rc)
                                            .changed();
                                    }
                                });
                            ui.end_row();

                            ui.label(RichText::new("Lookahead").color(p.muted));
                            let la_disp = if s.lookahead == 0 {
                                "off".to_string()
                            } else {
                                s.lookahead.to_string()
                            };
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_lookahead"))
                                .width(combo_w)
                                .selected_text(la_disp)
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(&mut s.lookahead, 0, "off")
                                        .changed();
                                    for n in 10..=99u16 {
                                        changed |= ui
                                            .selectable_value(&mut s.lookahead, n, n.to_string())
                                            .changed();
                                    }
                                });
                            ui.end_row();
                        } else if is_vce {
                            // VCEEncC: Tier (HEVC) / Profile (AVC), MV Precision (HEVC/AVC), Output Depth
                            if is_hevc {
                                ui.label(RichText::new("Tier").color(p.muted));
                                egui::ComboBox::from_id_salt(format!("{id_prefix}_tier"))
                                    .width(combo_w)
                                    .selected_text(&s.tier)
                                    .show_ui(ui, |ui| {
                                        for t in ["main", "high"] {
                                            changed |= ui
                                                .selectable_value(&mut s.tier, t.to_string(), t)
                                                .changed();
                                        }
                                    });
                                ui.end_row();
                            } else if is_avc {
                                ui.label(RichText::new("Profile").color(p.muted));
                                egui::ComboBox::from_id_salt(format!("{id_prefix}_profile"))
                                    .width(combo_w)
                                    .selected_text(&s.profile)
                                    .show_ui(ui, |ui| {
                                        for &pr in profiles {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut s.profile,
                                                    pr.to_string(),
                                                    pr,
                                                )
                                                .changed();
                                        }
                                    });
                                ui.end_row();
                            }

                            if !is_av1 {
                                ui.label(RichText::new("Motion vector accuracy").color(p.muted));
                                egui::ComboBox::from_id_salt(format!("{id_prefix}_mv"))
                                    .width(combo_w)
                                    .selected_text(&s.mv_precision)
                                    .show_ui(ui, |ui| {
                                        for mv in ["auto", "Q-pel", "half-pel", "full-pel"] {
                                            changed |= ui
                                                .selectable_value(
                                                    &mut s.mv_precision,
                                                    mv.to_string(),
                                                    mv,
                                                )
                                                .changed();
                                        }
                                    });
                                ui.end_row();
                            }

                            ui.label(RichText::new("Output Depth").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_depth"))
                                .width(combo_w)
                                .selected_text(format!("{}-bit", s.output_depth))
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(&mut s.output_depth, 8, "8-bit")
                                        .changed();
                                    changed |= ui
                                        .selectable_value(&mut s.output_depth, 10, "10-bit")
                                        .changed();
                                });
                            ui.end_row();
                        }
                    });
            },
        );

        ui.add_space(gap);

        ui.allocate_ui_with_layout(
            egui::vec2(right_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                ui.add_space(2.0);
                changed |= show_rigaya_modes(ui, p, &id_prefix, s);
            },
        );
    });

    // Divider: ────── Advanced ──────
    centered_divider(ui, p, "Advanced");

    let bitrate_mode = s.bitrate.is_some() || s.rc_mode == "vbr" || s.rc_mode == "qvbr";

    // Band 2: Advanced options (matching FastFlix exact structure)
    if is_nvenc {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            // Left column: AQ, AQ Strength, Motion vector accuracy, Device, Tune
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let combo_w = (left_w - 155.0).max(110.0);
                    egui::Grid::new(format!("{id_prefix}_adv_left"))
                        .num_columns(2)
                        .spacing([10.0, 7.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Adaptive Quantization").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_aq"))
                                .width(combo_w)
                                .selected_text(&s.aq)
                                .show_ui(ui, |ui| {
                                    for aq in ["off", "spatial", "temporal", "both"] {
                                        changed |= ui
                                            .selectable_value(&mut s.aq, aq.to_string(), aq)
                                            .changed();
                                    }
                                });
                            ui.end_row();

                            ui.label(RichText::new("AQ Strength").color(p.muted));
                            let aq_str_disp = if s.aq_strength == 0 {
                                "Auto".to_string()
                            } else {
                                s.aq_strength.to_string()
                            };
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_aq_str"))
                                .width(combo_w)
                                .selected_text(aq_str_disp)
                                .show_ui(ui, |ui| {
                                    changed |= ui
                                        .selectable_value(&mut s.aq_strength, 0, "Auto")
                                        .changed();
                                    for n in 1..=15u8 {
                                        changed |= ui
                                            .selectable_value(
                                                &mut s.aq_strength,
                                                n,
                                                n.to_string(),
                                            )
                                            .changed();
                                    }
                                });
                            ui.end_row();

                            ui.label(RichText::new("Motion vector accuracy").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_mv"))
                                .width(combo_w)
                                .selected_text(&s.mv_precision)
                                .show_ui(ui, |ui| {
                                    for mv in ["auto", "Q-pel", "half-pel", "full-pel"] {
                                        changed |= ui
                                            .selectable_value(
                                                &mut s.mv_precision,
                                                mv.to_string(),
                                                mv,
                                            )
                                            .changed();
                                    }
                                });
                            ui.end_row();

                            ui.label(RichText::new("Device").color(p.muted));
                            changed |= ui
                                .add(egui::DragValue::new(&mut s.device).range(0..=7))
                                .changed();
                            ui.end_row();

                            ui.label(RichText::new("Tune").color(p.muted));
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_tune"))
                                .width(combo_w)
                                .selected_text(&s.tune)
                                .show_ui(ui, |ui| {
                                    let tunes: &[&str] = if is_av1 {
                                        &["default", "hq", "uhq", "ll", "ull"]
                                    } else if is_avc {
                                        &["default", "hq", "ll", "ull", "lossless"]
                                    } else {
                                        &["default", "hq", "uhq", "ll", "ull", "lossless"]
                                    };
                                    for &t in tunes {
                                        if ui
                                            .selectable_value(&mut s.tune, t.to_string(), t)
                                            .changed()
                                        {
                                            if is_hevc
                                                && t == "uhq"
                                                && s.b_frames.is_some_and(|bf| bf < 4)
                                            {
                                                s.b_frames = Some(5);
                                            }
                                            changed = true;
                                        }
                                    }
                                });
                            ui.end_row();
                        });
                },
            );

            ui.add_space(gap);

            // Right column: qp_line, advanced, even_more, parallel/split
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);

                    // Row 1: VBR Target | Init Q | Min Q | Max Q | QVBR Quality
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("VBR Target").color(p.muted));
                        let mut vbr_s = s.vbr_target.clone().unwrap_or_default();
                        if ui
                            .add_sized(
                                [64.0, 22.0],
                                egui::TextEdit::singleline(&mut vbr_s).hint_text("Auto"),
                            )
                            .changed()
                        {
                            let t = vbr_s.trim();
                            s.vbr_target = if t.is_empty() {
                                None
                            } else {
                                Some(t.to_string())
                            };
                            changed = true;
                        }
                        ui.add_space(8.0);
                        changed |= show_ipb_q_group(
                            ui,
                            p,
                            &format!("{id_prefix}_initq"),
                            "Init Q",
                            &mut s.init_q,
                            bitrate_mode,
                        );
                        ui.add_space(8.0);
                        changed |= show_ipb_q_group(
                            ui,
                            p,
                            &format!("{id_prefix}_minq"),
                            "Min Q",
                            &mut s.min_q,
                            bitrate_mode,
                        );
                        ui.add_space(8.0);
                        changed |= show_ipb_q_group(
                            ui,
                            p,
                            &format!("{id_prefix}_maxq"),
                            "Max Q",
                            &mut s.max_q,
                            bitrate_mode,
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new("QVBR Quality").color(p.muted));
                        let qvbr_disp = s
                            .qvbr_quality
                            .map(|v| format!("{}", v as i32))
                            .unwrap_or_else(|| "off".to_string());
                        egui::ComboBox::from_id_salt(format!("{id_prefix}_qvbr"))
                            .width(56.0)
                            .selected_text(qvbr_disp)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(s.qvbr_quality.is_none(), "off")
                                    .clicked()
                                {
                                    s.qvbr_quality = None;
                                    if s.rc_mode == "qvbr" {
                                        s.rc_mode = "cqp".to_string();
                                    }
                                    changed = true;
                                }
                                for q in 1..=51 {
                                    let qf = q as f32;
                                    if ui
                                        .selectable_label(
                                            s.qvbr_quality == Some(qf),
                                            q.to_string(),
                                        )
                                        .clicked()
                                    {
                                        s.qvbr_quality = Some(qf);
                                        if s.rc_mode == "cqp" {
                                            s.rc_mode = "qvbr".to_string();
                                        }
                                        changed = true;
                                    }
                                }
                            });
                    });

                    ui.add_space(4.0);

                    // Row 2: 10-bit | Ref Frames | B Frames | Level | B Ref Mode
                    ui.horizontal_wrapped(|ui| {
                        if !is_avc {
                            let mut ten_bit = s.output_depth == 10;
                            if ui.checkbox(&mut ten_bit, "10-bit").changed() {
                                s.output_depth = if ten_bit { 10 } else { 8 };
                                changed = true;
                            }
                            ui.add_space(12.0);
                        }
                        changed |= show_opt_u8_combo(
                            ui,
                            p,
                            &format!("{id_prefix}_ref"),
                            "Ref Frames",
                            &mut s.ref_frames,
                            6,
                        );
                        ui.add_space(12.0);
                        changed |= show_opt_u8_combo(
                            ui,
                            p,
                            &format!("{id_prefix}_bframes"),
                            "B Frames",
                            &mut s.b_frames,
                            5,
                        );
                        ui.add_space(12.0);
                        changed |= show_rigaya_level_combo(
                            ui,
                            p,
                            &format!("{id_prefix}_level"),
                            &mut s.level,
                        );
                        ui.add_space(12.0);
                        ui.label(RichText::new("B Ref Mode").color(p.muted));
                        egui::ComboBox::from_id_salt(format!("{id_prefix}_bref"))
                            .width(74.0)
                            .selected_text(&s.b_ref_mode)
                            .show_ui(ui, |ui| {
                                for br in ["disabled", "each", "middle"] {
                                    changed |= ui
                                        .selectable_value(&mut s.b_ref_mode, br.to_string(), br)
                                        .changed();
                                }
                            });
                    });

                    ui.add_space(4.0);

                    // Row 3: Decoder | Metrics
                    ui.horizontal(|ui| {
                        changed |= ui
                            .checkbox(&mut s.hw_decode, "HW Decode (--avhw)")
                            .changed();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            changed |= ui
                                .checkbox(&mut s.metrics, "Metrics (PSNR/SSIM)")
                                .changed();
                        });
                    });

                    // Row 4: Dual NVENC / Parallel Encoding (HEVC, AV1 & AVC)
                    if is_hevc || is_av1 || is_avc {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Dual NVENC").color(p.muted));
                            let options: &[(&str, &str)] = if is_hevc || is_av1 {
                                &[
                                    ("split", "Split Frame (auto_forced)"),
                                    ("parallel", "Parallel Chunks (--parallel auto)"),
                                    ("auto", "Auto (--split-enc auto)"),
                                    ("none", "Off"),
                                ]
                            } else {
                                &[
                                    ("parallel", "Parallel Chunks (--parallel auto)"),
                                    ("none", "Off"),
                                ]
                            };
                            let current_label = options
                                .iter()
                                .find(|(val, _)| *val == s.split_mode.as_str())
                                .map(|(_, lbl)| *lbl)
                                .unwrap_or_else(|| {
                                    if is_hevc || is_av1 {
                                        "Split Frame (auto_forced)"
                                    } else {
                                        "Off"
                                    }
                                });
                            egui::ComboBox::from_id_salt(format!("{id_prefix}_split_mode"))
                                .width(205.0)
                                .selected_text(current_label)
                                .show_ui(ui, |ui| {
                                    for &(val, lbl) in options {
                                        if ui
                                            .selectable_value(
                                                &mut s.split_mode,
                                                val.to_string(),
                                                lbl,
                                            )
                                            .changed()
                                        {
                                            s.split_enc = s.split_mode != "none";
                                            changed = true;
                                        }
                                    }
                                })
                                .response
                                .on_hover_text("Split Frame uses native hardware Dual NVENC with zero merge overhead (fastest for HEVC/AV1). Parallel Chunks splits the file and remuxes at the end (best for H.264/AVC).");
                        });
                    }
                },
            );
        });
        if is_hevc && s.tune == "uhq" {
            let is_cqp_active = s.rc_mode == "cqp"
                || (s.rc_mode != "vbr" && s.rc_mode != "qvbr" && s.bitrate.is_none());
            let low_bframes = s.b_frames.is_some_and(|bf| bf < 4);
            if is_cqp_active || low_bframes {
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(p.warning_bg)
                    .stroke(egui::Stroke::new(1.0_f32, p.warning))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        let msg = if is_cqp_active && low_bframes {
                            "Warning: --tune uhq is incompatible with CQP (omitted) and requires B Frames >= 4 (clamped to 4)."
                        } else if is_cqp_active {
                            "Warning: --tune uhq is incompatible with CQP mode and will be omitted. Switch to Bitrate or QVBR."
                        } else {
                            "Warning: --tune uhq on HEVC requires B Frames >= 4 (optimal: 5) or Auto; values < 4 are clamped."
                        };
                        ui.label(RichText::new(msg).color(p.warning).size(12.0));
                    });
            }
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Resize / RTX VSR:").color(p.muted));
            let resize_options = [
                ("auto", "Auto (Default)"),
                ("ngx-vsr", "RTX VSR (NGX Driver)"),
                ("nvvfx-superres", "RTX VSR (NVVFX SDK)"),
                ("spline36", "Spline36"),
                ("lanczos3", "Lanczos3"),
                ("bicubic", "Bicubic"),
            ];
            let current_resize_label = resize_options
                .iter()
                .find(|(val, _)| *val == s.vpp_resize_algo.as_str())
                .map(|(_, lbl)| *lbl)
                .unwrap_or("Auto (Default)");
            egui::ComboBox::from_id_salt(format!("{id_prefix}_vpp_resize"))
                .width(190.0)
                .selected_text(current_resize_label)
                .show_ui(ui, |ui| {
                    for &(val, lbl) in &resize_options {
                        if ui
                            .selectable_value(&mut s.vpp_resize_algo, val.to_string(), lbl)
                            .changed()
                        {
                            changed = true;
                        }
                    }
                })
                .response
                .on_hover_text("Applies when changing output resolution. RTX VSR (NGX Driver) works directly with NVIDIA drivers (no extra SDK required).");
            if s.vpp_resize_algo == "ngx-vsr" {
                ui.add_space(10.0);
                ui.label(RichText::new("Quality:").color(p.muted));
                egui::ComboBox::from_id_salt(format!("{id_prefix}_vsr_quality"))
                    .width(64.0)
                    .selected_text(s.vsr_quality.to_string())
                    .show_ui(ui, |ui| {
                        for q in 1u8..=4 {
                            if ui
                                .selectable_value(&mut s.vsr_quality, q, q.to_string())
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
            } else if s.vpp_resize_algo == "nvvfx-superres" {
                ui.add_space(10.0);
                ui.label(RichText::new("Mode:").color(p.muted));
                let mode_label = if s.superres_mode == 0 {
                    "0 (Conservative)"
                } else {
                    "1 (Aggressive)"
                };
                egui::ComboBox::from_id_salt(format!("{id_prefix}_superres_mode"))
                    .width(130.0)
                    .selected_text(mode_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut s.superres_mode, 0, "0 (Conservative)")
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .selectable_value(&mut s.superres_mode, 1, "1 (Aggressive)")
                            .changed()
                        {
                            changed = true;
                        }
                    });
                ui.add_space(10.0);
                ui.label(RichText::new("Strength:").color(p.muted));
                if ui
                    .add(
                        egui::DragValue::new(&mut s.superres_strength)
                            .range(0.0..=1.0)
                            .speed(0.05)
                            .fixed_decimals(2),
                    )
                    .changed()
                {
                    changed = true;
                }
            }
        });
        if matches!(s.vpp_resize_algo.as_str(), "ngx-vsr" | "nvvfx-superres") {
            if let Some(((in_w, in_h), (ow, oh))) = resize_dims {
                if in_w > 0 && in_h > 0 && ow <= in_w && oh <= in_h {
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(p.warning_bg)
                        .stroke(egui::Stroke::new(1.0_f32, p.warning))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Warning: RTX VSR is an upscaler and will fall back to Spline36 for downscaling ({in_w}x{in_h} -> {ow}x{oh})."
                                ))
                                .color(p.warning)
                                .size(12.0),
                            );
                        });
                }
            }
        }
    } else if is_qsv {
        // QSVEncC Advanced band
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .checkbox(&mut s.hw_decode, "HW Decode (--avhw)")
                .changed();
            ui.add_space(14.0);
            changed |= show_ipb_q_group(
                ui,
                p,
                &format!("{id_prefix}_minq"),
                "Min Q",
                &mut s.min_q,
                bitrate_mode,
            );
            ui.add_space(14.0);
            changed |= show_ipb_q_group(
                ui,
                p,
                &format!("{id_prefix}_maxq"),
                "Max Q",
                &mut s.max_q,
                bitrate_mode,
            );
            ui.add_space(14.0);
            ui.label(RichText::new("QVBR Quality").color(p.muted));
            let qvbr_disp = s
                .qvbr_quality
                .map(|v| format!("{}", v as i32))
                .unwrap_or_else(|| "off".to_string());
            egui::ComboBox::from_id_salt(format!("{id_prefix}_qvbr"))
                .width(56.0)
                .selected_text(qvbr_disp)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(s.qvbr_quality.is_none(), "off")
                        .clicked()
                    {
                        s.qvbr_quality = None;
                        changed = true;
                    }
                    for q in 1..=51 {
                        let qf = q as f32;
                        if ui
                            .selectable_label(s.qvbr_quality == Some(qf), q.to_string())
                            .clicked()
                        {
                            s.qvbr_quality = Some(qf);
                            changed = true;
                        }
                    }
                });
        });

        ui.add_space(4.0);

        ui.horizontal_wrapped(|ui| {
            let mut ten_bit = s.output_depth == 10;
            if ui.checkbox(&mut ten_bit, "10-bit").changed() {
                s.output_depth = if ten_bit { 10 } else { 8 };
                changed = true;
            }
            ui.add_space(14.0);
            changed |= show_opt_u8_combo(
                ui,
                p,
                &format!("{id_prefix}_ref"),
                "Ref Frames",
                &mut s.ref_frames,
                6,
            );
            ui.add_space(14.0);
            changed |= show_opt_u8_combo(
                ui,
                p,
                &format!("{id_prefix}_bframes"),
                "B Frames",
                &mut s.b_frames,
                6,
            );
            ui.add_space(14.0);
            changed |= show_rigaya_level_combo(ui, p, &format!("{id_prefix}_level"), &mut s.level);
            ui.add_space(14.0);
            changed |= ui
                .checkbox(&mut s.metrics, "Metrics (PSNR/SSIM)")
                .changed();
        });
    } else {
        // VCEEncC Advanced band
        ui.horizontal_wrapped(|ui| {
            changed |= show_single_q_combo(
                ui,
                p,
                &format!("{id_prefix}_minq"),
                "Min Q",
                &mut s.min_q,
                bitrate_mode,
            );
            ui.add_space(12.0);
            changed |= show_single_q_combo(
                ui,
                p,
                &format!("{id_prefix}_maxq"),
                "Max Q",
                &mut s.max_q,
                bitrate_mode,
            );
            ui.add_space(12.0);
            changed |= show_opt_u8_combo(
                ui,
                p,
                &format!("{id_prefix}_ref"),
                "Ref Frames",
                &mut s.ref_frames,
                16,
            );
            ui.add_space(12.0);
            changed |= show_opt_u8_combo(
                ui,
                p,
                &format!("{id_prefix}_bframes"),
                "B Frames",
                &mut s.b_frames,
                2,
            );
            ui.add_space(12.0);
            changed |= show_rigaya_level_combo(ui, p, &format!("{id_prefix}_level"), &mut s.level);
            ui.add_space(12.0);
            changed |= ui
                .checkbox(&mut s.hw_decode, "HW Decode (--avhw)")
                .changed();
            ui.add_space(12.0);
            changed |= ui
                .checkbox(&mut s.metrics, "Metrics (PSNR/SSIM)")
                .changed();
        });

        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Device").color(p.muted));
            changed |= ui
                .add(egui::DragValue::new(&mut s.device).range(0..=7))
                .changed();
        });
    }

    changed |= show_custom_footer(
        ui,
        p,
        custom_title,
        &mut s.extra,
        None,
        &[(docs_label, docs_url)],
    );
    changed
}
