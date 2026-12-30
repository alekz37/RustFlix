use eframe::egui;
use rustflix_core::models::video::Video;

use crate::theme::Palette;
use crate::ui_helpers::{card_frame, section_header};

pub fn show_advanced_panel(ui: &mut egui::Ui, p: &Palette, video: &mut Video) -> bool {
    let mut changed = false;
    let vs = &mut video.video_settings;

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame(p).show(ui, |ui| {
            section_header(ui, p, "Metadata, Rate & Muxing");
            egui::Grid::new("adv_meta_grid")
                .num_columns(4)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Video Title");
                    changed |= ui.text_edit_singleline(&mut vs.video_title).changed();
                    ui.label("Track Title");
                    changed |= ui.text_edit_singleline(&mut vs.video_track_title).changed();
                    ui.end_row();

                    ui.label("Source FPS");
                    changed |= opt_text_field(ui, &mut vs.source_fps, "auto");
                    ui.label("Output FPS");
                    changed |= opt_text_field(ui, &mut vs.output_fps, "same");
                    ui.end_row();

                    ui.label("VSync / fps_mode");
                    let mut vsync_str = vs.vsync.clone().unwrap_or_else(|| "default".to_string());
                    egui::ComboBox::from_id_salt("adv_vsync")
                        .selected_text(&vsync_str)
                        .show_ui(ui, |ui| {
                            for mode in ["default", "passthrough", "cfr", "vfr", "drop"] {
                                if ui
                                    .selectable_value(&mut vsync_str, mode.to_string(), mode)
                                    .changed()
                                {
                                    vs.vsync = if mode == "default" {
                                        None
                                    } else {
                                        Some(mode.to_string())
                                    };
                                    changed = true;
                                }
                            }
                        });
                    ui.label("GOP Length");
                    changed |= opt_u32_field(ui, &mut vs.gop_length, "auto");
                    ui.end_row();

                    ui.label("VBV Maxrate (k)");
                    changed |= opt_u32_field(ui, &mut vs.maxrate, "none");
                    ui.label("VBV Bufsize (k)");
                    changed |= opt_u32_field(ui, &mut vs.bufsize, "none");
                    ui.end_row();

                    ui.label("Faststart");
                    changed |= ui
                        .checkbox(&mut vs.faststart, "+faststart (MP4/MOV)")
                        .changed();
                    ui.label("Strict Interleave");
                    let si_label = match vs.strict_interleave {
                        None => "Auto",
                        Some(true) => "Force On",
                        Some(false) => "Force Off",
                    };
                    egui::ComboBox::from_id_salt("adv_interleave")
                        .selected_text(si_label)
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(&mut vs.strict_interleave, None, "Auto")
                                .changed();
                            changed |= ui
                                .selectable_value(&mut vs.strict_interleave, Some(true), "Force On")
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut vs.strict_interleave,
                                    Some(false),
                                    "Force Off",
                                )
                                .changed();
                        });
                    ui.end_row();
                });
        });

        ui.add_space(6.0);

        card_frame(p).show(ui, |ui| {
            section_header(ui, p, "Video Filters & Restoration");
            egui::Grid::new("adv_filter_grid")
                .num_columns(4)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Deinterlace Filter");
                    egui::ComboBox::from_id_salt("adv_deinterlace")
                        .selected_text(&vs.deinterlace_filter)
                        .show_ui(ui, |ui| {
                            for df in ["yadif", "bwdif", "w3fdif", "estdif", "mcdeint"] {
                                changed |= ui
                                    .selectable_value(
                                        &mut vs.deinterlace_filter,
                                        df.to_string(),
                                        df,
                                    )
                                    .changed();
                            }
                        });
                    ui.label("Tone Map");
                    egui::ComboBox::from_id_salt("adv_tonemap")
                        .selected_text(&vs.tone_map)
                        .show_ui(ui, |ui| {
                            for tm in ["hable", "reinhard", "mobius", "clip", "linear", "gamma"] {
                                changed |= ui
                                    .selectable_value(&mut vs.tone_map, tm.to_string(), tm)
                                    .changed();
                            }
                        });
                    ui.end_row();

                    ui.label("Speed (PTS)");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut vs.video_speed)
                                .speed(0.05)
                                .range(0.1..=10.0),
                        )
                        .changed();
                    ui.label("Reverse");
                    changed |= ui
                        .checkbox(&mut vs.reverse_video, "Video & Audio")
                        .changed();
                    ui.end_row();

                    ui.label("Denoise");
                    changed |= opt_text_field(ui, &mut vs.denoise, "none");
                    ui.label("Deblock");
                    changed |= opt_text_field(ui, &mut vs.deblock, "none");
                    ui.end_row();

                    ui.label("Deblock Size");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut vs.deblock_size)
                                .speed(1.0)
                                .range(4..=64),
                        )
                        .changed();
                    ui.label("Deflicker");
                    changed |= opt_text_field(ui, &mut vs.deflicker, "none");
                    ui.end_row();

                    ui.label("Sharpen (cas)");
                    changed |= opt_text_field(ui, &mut vs.sharpen, "none");
                    ui.label("Unsharp Mask");
                    changed |= opt_text_field(ui, &mut vs.unsharp, "none");
                    ui.end_row();

                    ui.label("Pad Aspect");
                    changed |= opt_text_field(ui, &mut vs.pad_aspect, "none");
                    ui.label("Pad Color");
                    changed |= ui.text_edit_singleline(&mut vs.pad_color).changed();
                    ui.end_row();

                    ui.label("Custom Filters");
                    changed |= opt_text_field(ui, &mut vs.custom_filters, "e.g. eq=gamma=1.1");
                    ui.end_row();
                });
        });

        ui.add_space(6.0);

        card_frame(p).show(ui, |ui| {
            section_header(ui, p, "Color Grading & Colorimetry");
            egui::Grid::new("adv_color_grid")
                .num_columns(4)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Brightness");
                    changed |= opt_text_field(ui, &mut vs.brightness, "0");
                    ui.label("Contrast");
                    changed |= opt_text_field(ui, &mut vs.contrast, "1");
                    ui.end_row();

                    ui.label("Saturation");
                    changed |= opt_text_field(ui, &mut vs.saturation, "1");
                    ui.label("Gamma");
                    changed |= opt_text_field(ui, &mut vs.gamma, "1");
                    ui.end_row();

                    ui.label("Hue");
                    changed |= opt_text_field(ui, &mut vs.hue, "0");
                    ui.label("Vibrance");
                    changed |= opt_text_field(ui, &mut vs.vibrance, "0");
                    ui.end_row();

                    ui.label("Color Temperature");
                    changed |= opt_text_field(ui, &mut vs.color_temperature, "6500");
                    ui.label("Curves Preset");
                    changed |= opt_text_field(ui, &mut vs.curves_preset, "none");
                    ui.end_row();

                    ui.label("Colorbalance");
                    changed |= opt_text_field(ui, &mut vs.colorbalance, "none");
                    ui.label("Color Primaries");
                    changed |= opt_text_field(ui, &mut vs.color_primaries, "auto");
                    ui.end_row();

                    ui.label("Color Transfer");
                    changed |= opt_text_field(ui, &mut vs.color_transfer, "auto");
                    ui.label("Color Space");
                    changed |= opt_text_field(ui, &mut vs.color_space, "auto");
                    ui.end_row();

                    ui.label("LUT3D");
                    ui.horizontal(|ui| {
                        changed |= opt_text_field(ui, &mut vs.lut3d_path, ".cube / .3dl");
                        if ui.small_button("...").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("LUT", &["cube", "3dl"])
                                .pick_file()
                            {
                                vs.lut3d_path = Some(path.to_string_lossy().to_string());
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                });
        });
    });

    changed
}

fn opt_text_field(ui: &mut egui::Ui, value: &mut Option<String>, hint: &str) -> bool {
    let mut text = value.clone().unwrap_or_default();
    if ui
        .add_sized(
            [120.0, 21.0],
            egui::TextEdit::singleline(&mut text).hint_text(hint),
        )
        .changed()
    {
        *value = if text.trim().is_empty() {
            None
        } else {
            Some(text)
        };
        true
    } else {
        false
    }
}

fn opt_u32_field(ui: &mut egui::Ui, value: &mut Option<u32>, hint: &str) -> bool {
    let mut text = value.map(|v| v.to_string()).unwrap_or_default();
    if ui
        .add_sized(
            [120.0, 21.0],
            egui::TextEdit::singleline(&mut text).hint_text(hint),
        )
        .changed()
    {
        *value = text.trim().parse::<u32>().ok().filter(|&v| v > 0);
        true
    } else {
        false
    }
}
