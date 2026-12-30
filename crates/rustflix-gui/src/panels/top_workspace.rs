use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke};
use rustflix_core::config::{Config, EnvironmentInfo};
use rustflix_core::encoders::{available_encoders, descriptor_for, required_external_tool};
use rustflix_core::models::encoders::EncoderSettings;
use rustflix_core::models::video::{ResolutionMethod, Video};
use rustflix_core::time::number_to_time;
use rustflix_core::tools::ToolId;

fn is_external_tool_installed(config: &Config, tool: ToolId) -> bool {
    match tool {
        ToolId::Ffmpeg => config.ffmpeg.as_ref().map(|p| p.exists()).unwrap_or(false),
        ToolId::Ffprobe => config.ffprobe.as_ref().map(|p| p.exists()).unwrap_or(false),
        ToolId::Hdr10PlusTool => config
            .hdr10plus_parser
            .as_ref()
            .map(|p| p.exists())
            .unwrap_or(false),
        ToolId::NVEncC => config.nvencc.as_ref().map(|p| p.exists()).unwrap_or(false),
        ToolId::QSVEncC => config.qsvencc.as_ref().map(|p| p.exists()).unwrap_or(false),
        ToolId::VCEEncC => config.vceencc.as_ref().map(|p| p.exists()).unwrap_or(false),
        ToolId::Gifski => config.gifski.as_ref().map(|p| p.exists()).unwrap_or(false),
    }
}

use crate::encoder_icons::{
    paint_encoder_icon, BUTTON_ICON_H, BUTTON_ICON_W, DROPDOWN_ICON_H, DROPDOWN_ICON_W,
};
use crate::icons::{icon_button, icon_text_button, Icon};
use crate::theme::Palette;
use crate::ui_helpers::{card_frame, pill_badge, sub_tab_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopOptionsTab {
    Size,
    StartEndTime,
    Crop,
    Options,
}

pub enum TopWorkspaceAction {
    None,
    OpenSource,
    ClearSource,
    OpenProfiles,
    BrowseOutputDir,
    ApplyProfile(String),
    AddToQueue,
    Convert,
    PauseEncode,
    ResumeEncode,
    CancelEncode,
    RunAutoCrop,
    OpenVisualCrop,
    OpenLargePreview,
    RefreshPreview,
    EncoderChanged(String),
}

#[allow(clippy::too_many_arguments)]
pub fn show_top_workspace(
    ui: &mut egui::Ui,
    palette: &Palette,
    config: &mut Config,
    env: &EnvironmentInfo,
    current_video: &mut Option<Video>,
    draft_encoder: &mut EncoderSettings,
    top_options_tab: &mut TopOptionsTab,
    output_dir_input: &mut String,
    output_stem_input: &mut String,
    output_ext: &mut String,
    start_time_input: &mut String,
    end_time_input: &mut String,
    crop_top: &mut u32,
    crop_right: &mut u32,
    crop_bottom: &mut u32,
    crop_left: &mut u32,
    res_custom_input: &mut String,
    preview_timestamp: &mut f64,
    preview_texture: Option<&egui::TextureHandle>,
    currently_encoding: bool,
    encode_paused: bool,
    filename_truncated: bool,
) -> (TopWorkspaceAction, bool) {
    let mut action = TopWorkspaceAction::None;
    let mut dirty = false;

    let total_w = ui.available_width();
    let gap = 10.0;
    let center_w = (total_w * 0.31).clamp(260.0, 380.0);
    let right_w = (total_w * 0.29).clamp(260.0, 360.0);
    let left_w = (total_w - center_w - right_w - gap * 2.0).max(340.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // ============================================================
        // Column 1 (Left): Top toolbar + Source / Folder / Filename
        // ============================================================
        ui.allocate_ui_with_layout(
            egui::vec2(left_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);

                // Row 1: Source button, Encoder combo (with icons), Profile combo, New Profile '+'
                ui.horizontal(|ui| {
                    let bar_h = 28.0;
                    ui.spacing_mut().interact_size.y = bar_h;
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if icon_text_button(
                        ui,
                        Icon::Source,
                        "Source",
                        palette.accent,
                        palette.text,
                        palette.surface,
                        Stroke::new(1.0_f32, palette.border),
                        bar_h,
                        false,
                        14.0,
                    )
                    .clicked()
                    {
                        action = TopWorkspaceAction::OpenSource;
                    }

                    let encoders = available_encoders(env);
                    let current_name = current_video
                        .as_ref()
                        .map(|v| v.video_settings.video_encoder_settings.name())
                        .unwrap_or_else(|| draft_encoder.name());
                    let enc_w = (left_w * 0.38).clamp(165.0, 200.0);
                    let sel_label = format!("         {current_name}");
                    let combo_resp = egui::ComboBox::from_id_salt("main_encoder_combo")
                        .width(enc_w)
                        .height(420.0)
                        .selected_text(sel_label)
                        .show_ui(ui, |ui| {
                            ui.set_min_width(enc_w.max(190.0));
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 1.0);
                            let not_installed_w = ui
                                .painter()
                                .layout_no_wrap(
                                    "(not installed)".to_string(),
                                    egui::FontId::proportional(11.0),
                                    palette.warning,
                                )
                                .size()
                                .x;
                            let mut max_row_w: f32 = 185.0;
                            for enc in &encoders {
                                let name_w = ui
                                    .painter()
                                    .layout_no_wrap(
                                        enc.name.to_string(),
                                        egui::FontId::proportional(13.0),
                                        palette.text,
                                    )
                                    .size()
                                    .x;
                                let missing_tool = required_external_tool(enc.name)
                                    .is_some_and(|t| !is_external_tool_installed(config, t));
                                let w = 6.0
                                    + DROPDOWN_ICON_W
                                    + 7.0
                                    + name_w
                                    + if missing_tool {
                                        5.0 + not_installed_w
                                    } else {
                                        0.0
                                    }
                                    + 12.0;
                                if w > max_row_w {
                                    max_row_w = w;
                                }
                            }
                            for enc in encoders {
                                let is_sel = enc.name == current_name;
                                let row_w = ui.available_width().max(max_row_w);
                                let (row_rect, row_resp) = ui.allocate_exact_size(
                                    egui::vec2(row_w, 30.0),
                                    egui::Sense::click(),
                                );
                                if ui.is_rect_visible(row_rect) {
                                    let bg = if is_sel {
                                        palette.accent
                                    } else if row_resp.hovered() {
                                        palette.surface
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    if bg != Color32::TRANSPARENT {
                                        ui.painter().rect_filled(
                                            row_rect,
                                            CornerRadius::same(4),
                                            bg,
                                        );
                                    }
                                    let icon_rect = egui::Rect::from_center_size(
                                        egui::pos2(
                                            row_rect.left() + 6.0 + DROPDOWN_ICON_W * 0.5,
                                            row_rect.center().y,
                                        ),
                                        egui::vec2(DROPDOWN_ICON_W, DROPDOWN_ICON_H),
                                    );
                                    let fg = if is_sel { Color32::WHITE } else { palette.text };
                                    paint_encoder_icon(
                                        ui.ctx(),
                                        ui.painter(),
                                        icon_rect,
                                        enc.name,
                                        fg,
                                    );
                                    let missing_tool = required_external_tool(enc.name)
                                        .is_some_and(|t| !is_external_tool_installed(config, t));
                                    let text_pos =
                                        egui::pos2(icon_rect.right() + 7.0, row_rect.center().y);
                                    let name_galley = ui.painter().layout_no_wrap(
                                        enc.name.to_string(),
                                        egui::FontId::proportional(13.0),
                                        fg,
                                    );
                                    let name_w = name_galley.size().x;
                                    ui.painter().galley(
                                        egui::pos2(
                                            text_pos.x,
                                            text_pos.y - name_galley.size().y * 0.5,
                                        ),
                                        name_galley,
                                        fg,
                                    );
                                    if missing_tool {
                                        let warn_fg = if is_sel {
                                            Color32::from_rgb(255, 224, 150)
                                        } else {
                                            palette.warning
                                        };
                                        ui.painter().text(
                                            egui::pos2(text_pos.x + name_w + 5.0, text_pos.y),
                                            egui::Align2::LEFT_CENTER,
                                            "(not installed)",
                                            egui::FontId::proportional(11.0),
                                            warn_fg,
                                        );
                                    }
                                }
                                if row_resp.clicked() {
                                    action =
                                        TopWorkspaceAction::EncoderChanged(enc.name.to_string());
                                    dirty = true;
                                    ui.close_menu();
                                }
                            }
                        });
                    let sel_icon_rect = egui::Rect::from_center_size(
                        egui::pos2(
                            combo_resp.response.rect.left() + 6.0 + BUTTON_ICON_W * 0.5,
                            combo_resp.response.rect.center().y,
                        ),
                        egui::vec2(BUTTON_ICON_W, BUTTON_ICON_H),
                    );
                    paint_encoder_icon(
                        ui.ctx(),
                        ui.painter(),
                        sel_icon_rect,
                        current_name,
                        palette.text,
                    );

                    let profile_names: Vec<String> = config.profiles.keys().cloned().collect();
                    let prof_w = (left_w - 78.0 - enc_w - 28.0 - 24.0).clamp(120.0, 210.0);
                    egui::ComboBox::from_id_salt("main_profile_combo")
                        .width(prof_w)
                        .height(240.0)
                        .selected_text(&config.selected_profile)
                        .show_ui(ui, |ui| {
                            for name in &profile_names {
                                if ui
                                    .selectable_value(
                                        &mut config.selected_profile,
                                        name.clone(),
                                        name,
                                    )
                                    .changed()
                                {
                                    action = TopWorkspaceAction::ApplyProfile(name.clone());
                                }
                            }
                        });

                    if icon_button(
                        ui,
                        Icon::NewProfile,
                        "New / Manage Profiles",
                        egui::vec2(bar_h, bar_h),
                        palette.text,
                        palette.surface,
                        Stroke::new(1.0_f32, palette.border),
                    )
                    .clicked()
                    {
                        action = TopWorkspaceAction::OpenProfiles;
                    }
                });

                ui.add_space(4.0);

                // Aligned Source / Folder / Filename form (no outer card clutter)
                let label_w = 64.0;
                let row_h = 26.0;

                // Source row
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [label_w, row_h],
                        egui::Label::new(RichText::new("Source").color(palette.muted)),
                    );
                    let source_text = current_video
                        .as_ref()
                        .map(|v| v.source.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let mut source_display = source_text.clone();
                    let clear_btn_w = 26.0;
                    let field_w = (ui.available_width() - clear_btn_w - 6.0).max(80.0);
                    ui.add_sized(
                        [field_w, row_h],
                        egui::TextEdit::singleline(&mut source_display)
                            .interactive(false)
                            .hint_text("Drop a video file here or click Source"),
                    )
                    .on_hover_text(if source_text.is_empty() {
                        "No video loaded"
                    } else {
                        source_text.as_str()
                    });
                    if ui
                        .add_enabled_ui(current_video.is_some(), |ui| {
                            icon_button(
                                ui,
                                Icon::Clear,
                                "Clear Current Video",
                                egui::vec2(clear_btn_w, row_h),
                                palette.muted,
                                palette.surface,
                                Stroke::new(1.0_f32, palette.border),
                            )
                        })
                        .inner
                        .clicked()
                    {
                        action = TopWorkspaceAction::ClearSource;
                    }
                });

                // Folder row
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [label_w, row_h],
                        egui::Label::new(RichText::new("Folder").color(palette.muted)),
                    );
                    let browse_w = 78.0;
                    let field_w = (ui.available_width() - browse_w - 6.0).max(80.0);
                    if ui
                        .add_sized(
                            [field_w, row_h],
                            egui::TextEdit::singleline(output_dir_input).hint_text("Output folder"),
                        )
                        .changed()
                    {
                        dirty = true;
                    }
                    if icon_text_button(
                        ui,
                        Icon::Folder,
                        "Browse",
                        palette.muted,
                        palette.text,
                        palette.surface,
                        Stroke::new(1.0_f32, palette.border),
                        row_h,
                        false,
                        13.5,
                    )
                    .clicked()
                    {
                        action = TopWorkspaceAction::BrowseOutputDir;
                    }
                });

                // Filename row
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [label_w, row_h],
                        egui::Label::new(RichText::new("Filename").color(palette.muted)),
                    );
                    let ext_w = 72.0;
                    let field_w = (ui.available_width() - ext_w - 6.0).max(80.0);
                    if ui
                        .add_sized(
                            [field_w, row_h],
                            egui::TextEdit::singleline(output_stem_input).hint_text("Output filename"),
                        )
                        .changed()
                    {
                        dirty = true;
                    }

                    let active_enc_name = current_video
                        .as_ref()
                        .map(|v| v.video_settings.video_encoder_settings.name())
                        .unwrap_or_else(|| draft_encoder.name());
                    let allowed_exts: &[&str] = descriptor_for(active_enc_name)
                        .map(|d| d.video_extensions)
                        .unwrap_or(&[".mkv", ".mp4", ".mov", ".m4v", ".webm"]);
                    egui::ComboBox::from_id_salt("output_ext_combo")
                        .width(ext_w)
                        .height(200.0)
                        .selected_text(output_ext.as_str())
                        .show_ui(ui, |ui| {
                            for &ext in allowed_exts {
                                if ui
                                    .selectable_value(output_ext, ext.to_string(), ext)
                                    .changed()
                                {
                                    dirty = true;
                                }
                            }
                        });
                });

                if filename_truncated {
                    ui.label(
                        RichText::new(
                            "Filename was shortened to stay within the 250-character path limit.",
                        )
                        .size(11.0)
                        .color(palette.warning),
                    );
                }

                // Video Info badges & multi-track selector when loaded
                if let Some(ref mut v) = current_video {
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_sized(
                            [label_w, 18.0],
                            egui::Label::new(RichText::new("Video Info").size(11.5).color(palette.muted)),
                        );
                        if let Some(stream) = v.current_video_stream() {
                            if let Some(codec) = stream
                                .get("codec_name")
                                .and_then(serde_json::Value::as_str)
                            {
                                pill_badge(ui, &codec.to_uppercase(), palette.text, palette.surface);
                            }
                            if let Some(bd) = stream
                                .get("bit_depth")
                                .and_then(serde_json::Value::as_u64)
                            {
                                pill_badge(ui, &format!("{bd}-bit"), palette.text, palette.surface);
                            }
                        }
                        if let Some(chroma) = v.chroma_subsampling() {
                            pill_badge(ui, chroma, palette.text, palette.surface);
                        }
                        if let Some(fps) = v.fps_display() {
                            pill_badge(ui, &fps, palette.text, palette.surface);
                        }
                        let hdr = v.hdr_type();
                        if hdr != "SDR" {
                            pill_badge(ui, hdr, palette.success, palette.success_bg);
                        }
                        if let Some(ref il) = v.interlaced {
                            pill_badge(
                                ui,
                                &format!("Interlaced ({})", il.to_uppercase()),
                                palette.warning,
                                palette.warning_bg,
                            );
                        }
                    });

                    if v.streams.video.len() > 1 {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [label_w, 22.0],
                                egui::Label::new(RichText::new("Track").color(palette.muted)),
                            );
                            let current_idx = v.video_settings.selected_track;
                            egui::ComboBox::from_id_salt("video_track_combo")
                                .selected_text(format!("Track #{current_idx}"))
                                .show_ui(ui, |ui| {
                                    for s in &v.streams.video {
                                        let idx = s
                                            .get("index")
                                            .and_then(serde_json::Value::as_u64)
                                            .unwrap_or(0)
                                            as usize;
                                        let codec = s
                                            .get("codec_name")
                                            .and_then(serde_json::Value::as_str)
                                            .unwrap_or("video");
                                        let label = format!("{idx}: {codec}");
                                        if ui
                                            .selectable_value(
                                                &mut v.video_settings.selected_track,
                                                idx,
                                                label,
                                            )
                                            .changed()
                                        {
                                            dirty = true;
                                        }
                                    }
                                });
                        });
                    }
                }
            },
        );

        ui.add_space(gap);

        // ============================================================
        // Column 2 (Center): Video Preview with integrated bottom bar
        // ============================================================
        ui.allocate_ui_with_layout(
            egui::vec2(center_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                let view_w = center_w;
                let view_h = (view_w * 9.0 / 16.0).clamp(155.0, 188.0);
                let (rect, _resp) =
                    ui.allocate_exact_size(egui::vec2(view_w, view_h), egui::Sense::hover());

                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), palette.input);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::same(6),
                    Stroke::new(1.0_f32, palette.border),
                    egui::StrokeKind::Inside,
                );

                if let Some(tex) = preview_texture {
                    let tex_size = tex.size_vec2();
                    let scale = (view_w / tex_size.x.max(1.0)).min(view_h / tex_size.y.max(1.0));
                    let draw_size = tex_size * scale;
                    let draw_rect = egui::Rect::from_center_size(rect.center(), draw_size);
                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );

                    // Overlay crop preview rectangle when margins are non-zero.
                    if let Some(ref v) = current_video {
                        let vw = v.width().max(1) as f32;
                        let vh = v.height().max(1) as f32;
                        if *crop_top > 0 || *crop_right > 0 || *crop_bottom > 0 || *crop_left > 0 {
                            let l = (*crop_left as f32 / vw).clamp(0.0, 0.95);
                            let r = (*crop_right as f32 / vw).clamp(0.0, 0.95);
                            let t = (*crop_top as f32 / vh).clamp(0.0, 0.95);
                            let b = (*crop_bottom as f32 / vh).clamp(0.0, 0.95);
                            let inner = egui::Rect::from_min_max(
                                egui::pos2(
                                    draw_rect.left() + draw_rect.width() * l,
                                    draw_rect.top() + draw_rect.height() * t,
                                ),
                                egui::pos2(
                                    draw_rect.right() - draw_rect.width() * r,
                                    draw_rect.bottom() - draw_rect.height() * b,
                                ),
                            );
                            ui.painter().rect_stroke(
                                inner,
                                CornerRadius::ZERO,
                                Stroke::new(1.5_f32, palette.accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                } else {
                    let ffmpeg_missing = !env.ffmpeg_found || !env.ffprobe_found;
                    let (placeholder, color) = if ffmpeg_missing && current_video.is_some() {
                        (
                            "FFmpeg/FFprobe not found\nInstall from 'Install FFmpeg & Tools' below",
                            palette.warning,
                        )
                    } else if ffmpeg_missing {
                        (
                            "No video loaded\n(FFmpeg/FFprobe missing for preview)",
                            palette.warning,
                        )
                    } else if current_video.is_some() {
                        ("No preview rendered yet", palette.muted)
                    } else {
                        ("No video loaded", palette.muted)
                    };
                    ui.painter().text(
                        rect.center() - egui::vec2(0.0, 14.0),
                        egui::Align2::CENTER_CENTER,
                        placeholder,
                        egui::FontId::proportional(12.0),
                        color,
                    );
                }

                // Integrated translucent fullscreen / enlarge button (top-right corner)
                if preview_texture.is_some() {
                    let btn_size = egui::vec2(26.0, 26.0);
                    let btn_rect = egui::Rect::from_min_size(
                        egui::pos2(rect.right() - btn_size.x - 6.0, rect.top() + 6.0),
                        btn_size,
                    );
                    let btn_resp = ui.interact(
                        btn_rect,
                        ui.id().with("preview_expand_btn"),
                        egui::Sense::click(),
                    );
                    let bg = if btn_resp.hovered() {
                        Color32::from_black_alpha(205)
                    } else {
                        Color32::from_black_alpha(145)
                    };
                    ui.painter()
                        .rect_filled(btn_rect, CornerRadius::same(5), bg);
                    // Draw crisp expand-corners vector icon
                    let s = Stroke::new(1.6_f32, Color32::WHITE);
                    let p = btn_rect.shrink(6.0);
                    let arm = 4.5_f32;
                    // Top-left corner
                    ui.painter()
                        .line_segment([p.left_top(), egui::pos2(p.left() + arm, p.top())], s);
                    ui.painter()
                        .line_segment([p.left_top(), egui::pos2(p.left(), p.top() + arm)], s);
                    // Top-right corner
                    ui.painter()
                        .line_segment([p.right_top(), egui::pos2(p.right() - arm, p.top())], s);
                    ui.painter()
                        .line_segment([p.right_top(), egui::pos2(p.right(), p.top() + arm)], s);
                    // Bottom-left corner
                    ui.painter().line_segment(
                        [p.left_bottom(), egui::pos2(p.left() + arm, p.bottom())],
                        s,
                    );
                    ui.painter().line_segment(
                        [p.left_bottom(), egui::pos2(p.left(), p.bottom() - arm)],
                        s,
                    );
                    // Bottom-right corner
                    ui.painter().line_segment(
                        [p.right_bottom(), egui::pos2(p.right() - arm, p.bottom())],
                        s,
                    );
                    ui.painter().line_segment(
                        [p.right_bottom(), egui::pos2(p.right(), p.bottom() - arm)],
                        s,
                    );
                    if btn_resp
                        .on_hover_text("Enlarge Preview / Fullscreen")
                        .clicked()
                    {
                        action = TopWorkspaceAction::OpenLargePreview;
                    }
                }

                // Integrated translucent bottom slider + timestamp bar
                let bar_h = 30.0;
                let bar_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 1.0, rect.bottom() - bar_h - 1.0),
                    egui::pos2(rect.right() - 1.0, rect.bottom() - 1.0),
                );
                ui.painter().rect_filled(
                    bar_rect,
                    CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 5,
                        se: 5,
                    },
                    Color32::from_black_alpha(155),
                );

                let max_dur = current_video
                    .as_ref()
                    .map(|v| v.duration)
                    .unwrap_or(0.0)
                    .max(0.1);
                let time_label_w = 58.0;
                let slider_rect = egui::Rect::from_min_max(
                    egui::pos2(bar_rect.left() + 10.0, bar_rect.top() + 3.0),
                    egui::pos2(bar_rect.right() - time_label_w - 8.0, bar_rect.bottom() - 3.0),
                );
                let slider_resp = ui.put(
                    slider_rect,
                    egui::Slider::new(preview_timestamp, 0.0..=max_dur).show_value(false),
                );
                if slider_resp.drag_stopped() && current_video.is_some() {
                    action = TopWorkspaceAction::RefreshPreview;
                }
                ui.painter().text(
                    egui::pos2(bar_rect.right() - 10.0, bar_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    number_to_time(*preview_timestamp),
                    egui::FontId::monospace(11.5),
                    Color32::WHITE,
                );
            },
        );

        ui.add_space(gap);

        // ============================================================
        // Column 3 (Right): Add to Queue / Convert + Options Tabs
        // ============================================================
        ui.allocate_ui_with_layout(
            egui::vec2(right_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);

                // Row 1: Right-aligned action buttons
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if currently_encoding {
                        if icon_text_button(
                            ui,
                            Icon::Cancel,
                            "Cancel",
                            Color32::WHITE,
                            Color32::WHITE,
                            palette.danger,
                            Stroke::new(1.0_f32, palette.danger),
                            28.0,
                            true,
                            13.5,
                        )
                        .clicked()
                        {
                            action = TopWorkspaceAction::CancelEncode;
                        }
                        if encode_paused {
                            if icon_text_button(
                                ui,
                                Icon::Convert,
                                "Resume",
                                Color32::WHITE,
                                Color32::WHITE,
                                palette.success,
                                Stroke::new(1.0_f32, palette.success),
                                28.0,
                                true,
                                13.0,
                            )
                            .on_hover_text("Resume the paused encoding job")
                            .clicked()
                            {
                                action = TopWorkspaceAction::ResumeEncode;
                            }
                        } else if icon_text_button(
                            ui,
                            Icon::Pause,
                            "Pause",
                            Color32::WHITE,
                            Color32::WHITE,
                            palette.warning,
                            Stroke::new(1.0_f32, palette.warning),
                            28.0,
                            true,
                            13.0,
                        )
                        .on_hover_text(
                            "Pause encoding (freezes immediately; saved as Paused if you close the app)",
                        )
                        .clicked()
                        {
                            action = TopWorkspaceAction::PauseEncode;
                        }
                    } else if icon_text_button(
                        ui,
                        Icon::Convert,
                        "Convert",
                        Color32::WHITE,
                        Color32::WHITE,
                        palette.accent,
                        Stroke::new(1.0_f32, palette.accent),
                        28.0,
                        true,
                        13.0,
                    )
                    .clicked()
                    {
                        action = TopWorkspaceAction::Convert;
                    }
                    if icon_text_button(
                        ui,
                        Icon::AddToQueue,
                        "Add to Queue",
                        palette.text,
                        palette.text,
                        palette.surface,
                        Stroke::new(1.0_f32, palette.border),
                        28.0,
                        false,
                        14.0,
                    )
                    .clicked()
                    {
                        action = TopWorkspaceAction::AddToQueue;
                    }
                });

                ui.add_space(2.0);

                // Options tab bar: Size | Start/End Time | Crop | Options
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (tab, label) in [
                        (TopOptionsTab::Size, "Size"),
                        (TopOptionsTab::StartEndTime, "Start/End Time"),
                        (TopOptionsTab::Crop, "Crop"),
                        (TopOptionsTab::Options, "Options"),
                    ] {
                        if sub_tab_button(ui, palette, *top_options_tab == tab, label).clicked() {
                            *top_options_tab = tab;
                        }
                    }
                });

                let has_video = current_video.is_some();

                card_frame(palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(104.0);

                    match *top_options_tab {
                        TopOptionsTab::Size => {
                            let res_method = current_video
                                .as_ref()
                                .map(|v| v.video_settings.resolution_method)
                                .unwrap_or(ResolutionMethod::Auto);
                            let mut method_edit = res_method;
                            ui.add_enabled_ui(has_video, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [66.0, 22.0],
                                        egui::Label::new(
                                            RichText::new("Resolution").color(palette.muted),
                                        ),
                                    );
                                    egui::ComboBox::from_id_salt("scale_method_combo")
                                        .width(92.0)
                                        .selected_text(method_edit.as_str())
                                        .show_ui(ui, |ui| {
                                            for m in [
                                                ResolutionMethod::Auto,
                                                ResolutionMethod::Width,
                                                ResolutionMethod::Height,
                                                ResolutionMethod::LongEdge,
                                                ResolutionMethod::Custom,
                                            ] {
                                                if ui
                                                    .selectable_value(&mut method_edit, m, m.as_str())
                                                    .changed()
                                                {
                                                    if let Some(ref mut v) = current_video {
                                                        v.video_settings.resolution_method = m;
                                                    }
                                                    dirty = true;
                                                }
                                            }
                                        });

                                    let custom_enabled =
                                        has_video && method_edit != ResolutionMethod::Auto;
                                    let resp = ui.add_enabled(
                                        custom_enabled,
                                        egui::TextEdit::singleline(res_custom_input)
                                            .desired_width(ui.available_width().max(56.0))
                                            .hint_text("Auto"),
                                    );
                                    if resp.changed() {
                                        dirty = true;
                                    }
                                });

                                ui.add_space(4.0);

                                let mut rot_val = current_video
                                    .as_ref()
                                    .map(|v| v.video_settings.rotate)
                                    .unwrap_or(0);
                                let rot_label = match rot_val {
                                    1 => "90° CW",
                                    2 => "180°",
                                    3 => "90° CCW",
                                    _ => "0°",
                                };
                                let mut flip_idx = current_video
                                    .as_ref()
                                    .map(|v| {
                                        match (
                                            v.video_settings.vertical_flip,
                                            v.video_settings.horizontal_flip,
                                        ) {
                                            (true, true) => 3,
                                            (true, false) => 1,
                                            (false, true) => 2,
                                            _ => 0,
                                        }
                                    })
                                    .unwrap_or(0);
                                let flip_label = match flip_idx {
                                    1 => "Vertical",
                                    2 => "Horizontal",
                                    3 => "Both",
                                    _ => "No Flip",
                                };

                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Rotate").color(palette.muted));
                                    egui::ComboBox::from_id_salt("rotate_combo")
                                        .width(68.0)
                                        .selected_text(rot_label)
                                        .show_ui(ui, |ui| {
                                            for (val, lbl) in [
                                                (0, "0°"),
                                                (1, "90° CW"),
                                                (2, "180°"),
                                                (3, "90° CCW"),
                                            ] {
                                                if ui
                                                    .selectable_value(&mut rot_val, val, lbl)
                                                    .changed()
                                                {
                                                    if let Some(ref mut v) = current_video {
                                                        v.video_settings.rotate = val;
                                                    }
                                                    dirty = true;
                                                }
                                            }
                                        });

                                    ui.add_space(6.0);
                                    ui.label(RichText::new("Flip").color(palette.muted));
                                    egui::ComboBox::from_id_salt("flip_combo")
                                        .width(84.0)
                                        .selected_text(flip_label)
                                        .show_ui(ui, |ui| {
                                            for (idx, lbl) in [
                                                (0, "No Flip"),
                                                (1, "Vertical"),
                                                (2, "Horizontal"),
                                                (3, "Both"),
                                            ] {
                                                if ui
                                                    .selectable_value(&mut flip_idx, idx, lbl)
                                                    .changed()
                                                {
                                                    if let Some(ref mut v) = current_video {
                                                        v.video_settings.vertical_flip =
                                                            idx == 1 || idx == 3;
                                                        v.video_settings.horizontal_flip =
                                                            idx == 2 || idx == 3;
                                                    }
                                                    dirty = true;
                                                }
                                            }
                                        });
                                });
                            });

                            if let Some(ref v) = current_video {
                                ui.add_space(4.0);
                                let src_dims = format!("{}x{}", v.width(), v.height());
                                let out_dims = match v.output_dimensions() {
                                    Some((w, h)) => format!("{w}x{h}"),
                                    None => format!("{}x{}", v.cropped_width(), v.cropped_height()),
                                };
                                ui.label(
                                    RichText::new(format!("{src_dims} -> {out_dims}"))
                                        .size(11.5)
                                        .color(palette.muted),
                                );
                            }
                        }

                        TopOptionsTab::StartEndTime => {
                            ui.add_enabled_ui(has_video, |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        if ui
                                            .add_sized([74.0, 24.0], egui::Button::new("Reset"))
                                            .on_hover_text("Reset start and end times")
                                            .clicked()
                                        {
                                            *start_time_input = number_to_time(0.0);
                                            let dur = current_video
                                                .as_ref()
                                                .map(|v| v.duration)
                                                .unwrap_or(0.0);
                                            *end_time_input = number_to_time(dur);
                                            dirty = true;
                                        }

                                        let mut fast_seek = current_video
                                            .as_ref()
                                            .map(|v| v.video_settings.fast_seek)
                                            .unwrap_or(true);
                                        let seek_label = if fast_seek { "Fast" } else { "Exact" };
                                        ui.spacing_mut().interact_size.y = 24.0;
                                        egui::ComboBox::from_id_salt("seek_mode_combo")
                                            .width(74.0)
                                            .selected_text(seek_label)
                                            .show_ui(ui, |ui| {
                                                for (val, lbl) in [(true, "Fast"), (false, "Exact")]
                                                {
                                                    if ui
                                                        .selectable_value(&mut fast_seek, val, lbl)
                                                        .changed()
                                                    {
                                                        if let Some(ref mut v) = current_video {
                                                            v.video_settings.fast_seek = val;
                                                        }
                                                        dirty = true;
                                                    }
                                                }
                                            });
                                    });

                                    ui.add_space(6.0);

                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                        ui.horizontal(|ui| {
                                            ui.add_sized(
                                                [38.0, 24.0],
                                                egui::Label::new(
                                                    RichText::new("Start").color(palette.muted),
                                                ),
                                            );
                                            dirty |= ui
                                                .add_sized(
                                                    [104.0, 24.0],
                                                    egui::TextEdit::singleline(start_time_input),
                                                )
                                                .changed();
                                            if ui
                                                .add_sized([40.0, 24.0], egui::Button::new("Set"))
                                                .on_hover_text(
                                                    "Set start time from preview position",
                                                )
                                                .clicked()
                                            {
                                                *start_time_input =
                                                    number_to_time(*preview_timestamp);
                                                dirty = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_sized(
                                                [38.0, 24.0],
                                                egui::Label::new(
                                                    RichText::new("End").color(palette.muted),
                                                ),
                                            );
                                            dirty |= ui
                                                .add_sized(
                                                    [104.0, 24.0],
                                                    egui::TextEdit::singleline(end_time_input),
                                                )
                                                .changed();
                                            if ui
                                                .add_sized([40.0, 24.0], egui::Button::new("Set"))
                                                .on_hover_text("Set end time from preview position")
                                                .clicked()
                                            {
                                                *end_time_input =
                                                    number_to_time(*preview_timestamp);
                                                dirty = true;
                                            }
                                        });
                                    });
                                });
                            });
                        }

                        TopOptionsTab::Crop => {
                            ui.add_enabled_ui(has_video, |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        let btn_w = 88.0;
                                        let btn_h = 24.0;
                                        if ui
                                            .add_sized([btn_w, btn_h], egui::Button::new("Auto"))
                                            .clicked()
                                        {
                                            action = TopWorkspaceAction::RunAutoCrop;
                                        }
                                        if ui
                                            .add_sized([btn_w, btn_h], egui::Button::new("Reset"))
                                            .clicked()
                                        {
                                            *crop_top = 0;
                                            *crop_right = 0;
                                            *crop_bottom = 0;
                                            *crop_left = 0;
                                            dirty = true;
                                        }
                                        if ui
                                            .add_sized(
                                                [btn_w, btn_h],
                                                egui::Button::new("Visual Crop").wrap_mode(egui::TextWrapMode::Extend),
                                            )
                                            .clicked()
                                        {
                                            action = TopWorkspaceAction::OpenVisualCrop;
                                        }
                                    });

                                    ui.add_space(6.0);

                                    // Symmetric FastFlix cross layout: Top centered, Left/Right middle, Bottom centered
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                        let avail_w = ui.available_width();
                                        let drag_w = 48.0;

                                        // Top (centered)
                                        ui.horizontal(|ui| {
                                            let pair_w = 34.0 + 6.0 + drag_w;
                                            ui.add_space(((avail_w - pair_w) * 0.5).max(0.0));
                                            ui.add_sized(
                                                [34.0, 24.0],
                                                egui::Label::new(
                                                    RichText::new("Top")
                                                        .size(12.0)
                                                        .color(palette.muted),
                                                ),
                                            );
                                            dirty |= ui
                                                .add_sized(
                                                    [drag_w, 24.0],
                                                    egui::DragValue::new(crop_top).speed(2),
                                                )
                                                .changed();
                                        });

                                        // Left & Right (spread symmetrically)
                                        ui.horizontal(|ui| {
                                            let two_pairs_w = (32.0 + 6.0 + drag_w) + 12.0 + (34.0 + 6.0 + drag_w);
                                            ui.add_space(((avail_w - two_pairs_w) * 0.5).max(0.0));
                                            ui.add_sized(
                                                [32.0, 24.0],
                                                egui::Label::new(
                                                    RichText::new("Left")
                                                        .size(12.0)
                                                        .color(palette.muted),
                                                ),
                                            );
                                            dirty |= ui
                                                .add_sized(
                                                    [drag_w, 24.0],
                                                    egui::DragValue::new(crop_left).speed(2),
                                                )
                                                .changed();
                                            ui.add_space(12.0);
                                            ui.add_sized(
                                                [34.0, 24.0],
                                                egui::Label::new(
                                                    RichText::new("Right")
                                                        .size(12.0)
                                                        .color(palette.muted),
                                                ),
                                            );
                                            dirty |= ui
                                                .add_sized(
                                                    [drag_w, 24.0],
                                                    egui::DragValue::new(crop_right).speed(2),
                                                )
                                                .changed();
                                        });

                                        // Bottom (centered)
                                        ui.horizontal(|ui| {
                                            let pair_w = 46.0 + 6.0 + drag_w;
                                            ui.add_space(((avail_w - pair_w) * 0.5).max(0.0));
                                            ui.add_sized(
                                                [46.0, 24.0],
                                                egui::Label::new(
                                                    RichText::new("Bottom")
                                                        .size(12.0)
                                                        .color(palette.muted),
                                                ),
                                            );
                                            dirty |= ui
                                                .add_sized(
                                                    [drag_w, 24.0],
                                                    egui::DragValue::new(crop_bottom).speed(2),
                                                )
                                                .changed();
                                        });
                                    });
                                });
                            });
                        }

                        TopOptionsTab::Options => {
                            ui.add_enabled_ui(has_video, |ui| {
                                let mut rm_meta = current_video
                                    .as_ref()
                                    .map(|v| v.video_settings.remove_metadata)
                                    .unwrap_or(true);
                                let mut copy_ch = current_video
                                    .as_ref()
                                    .map(|v| v.video_settings.copy_chapters)
                                    .unwrap_or(true);
                                let mut deint = current_video
                                    .as_ref()
                                    .map(|v| v.video_settings.deinterlace)
                                    .unwrap_or(false);
                                let mut rm_hdr = current_video
                                    .as_ref()
                                    .map(|v| v.video_settings.remove_hdr)
                                    .unwrap_or(false);

                                if ui.checkbox(&mut rm_meta, "Remove Metadata").changed() {
                                    if let Some(ref mut v) = current_video {
                                        v.video_settings.remove_metadata = rm_meta;
                                    }
                                    dirty = true;
                                }
                                if ui.checkbox(&mut copy_ch, "Copy Chapters").changed() {
                                    if let Some(ref mut v) = current_video {
                                        v.video_settings.copy_chapters = copy_ch;
                                    }
                                    dirty = true;
                                }
                                if ui.checkbox(&mut deint, "Deinterlace").changed() {
                                    if let Some(ref mut v) = current_video {
                                        v.video_settings.deinterlace = deint;
                                    }
                                    dirty = true;
                                }
                                if ui.checkbox(&mut rm_hdr, "Remove HDR").changed() {
                                    if let Some(ref mut v) = current_video {
                                        v.video_settings.remove_hdr = rm_hdr;
                                    }
                                    dirty = true;
                                }
                            });
                        }
                    }
                });
            },
        );
    });

    (action, dirty)
}

pub fn compose_output_path(dir: &str, stem: &str, ext: &str) -> Option<PathBuf> {
    let clean_stem = stem.trim();
    if clean_stem.is_empty() {
        return None;
    }
    let clean_ext = if ext.starts_with('.') {
        ext.to_string()
    } else {
        format!(".{ext}")
    };
    let folder = if dir.trim().is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(dir.trim())
    };
    Some(folder.join(format!("{clean_stem}{clean_ext}")))
}
