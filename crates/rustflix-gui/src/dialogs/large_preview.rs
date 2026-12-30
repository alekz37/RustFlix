use eframe::egui::{self, Color32, CornerRadius, CursorIcon, Rect, RichText, Stroke};
use rustflix_core::time::number_to_time;

use crate::theme::Palette;
use crate::ui_helpers::{primary_button, secondary_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropEdge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Default)]
pub struct LargePreviewState {
    pub open: bool,
    pub preview_mode: bool,
    pub crop_top: u32,
    pub crop_right: u32,
    pub crop_bottom: u32,
    pub crop_left: u32,
    pub rotate: u8,
    pub h_flip: bool,
    pub v_flip: bool,
    pub dragging_edge: Option<CropEdge>,
}

pub enum LargePreviewAction {
    None,
    Save {
        crop_top: u32,
        crop_right: u32,
        crop_bottom: u32,
        crop_left: u32,
        rotate: u8,
        h_flip: bool,
        v_flip: bool,
    },
    SetStartTime(f64),
    SetEndTime(f64),
    ScrubPreview(f64),
}

fn toggle_btn(ui: &mut egui::Ui, p: &Palette, active: bool, label: &str) -> egui::Response {
    let (fill, text_color, stroke) = if active {
        (p.accent, Color32::WHITE, Stroke::new(1.0_f32, p.accent))
    } else {
        (p.surface, p.text, Stroke::new(1.0_f32, p.border))
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(text_color))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(0.0, 26.0)),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn show_large_preview_dialog(
    ctx: &egui::Context,
    p: &Palette,
    state: &mut LargePreviewState,
    texture: Option<&egui::TextureHandle>,
    title: &str,
    video_w: u32,
    video_h: u32,
    duration: f64,
    preview_timestamp: &mut f64,
) -> LargePreviewAction {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        state.dragging_edge = None;
        return LargePreviewAction::None;
    }

    let vw = video_w.max(1);
    let vh = video_h.max(1);
    let screen = ctx.screen_rect();
    let mut still_open = state.open;
    let mut action = LargePreviewAction::None;
    let mut close_clicked = false;
    let mut save_clicked = false;

    egui::Window::new(format!("Visual Crop & Preview — {title}"))
        .open(&mut still_open)
        .collapsible(false)
        .resizable(true)
        .default_size([
            (screen.width() * 0.92).max(760.0),
            (screen.height() * 0.88).max(460.0),
        ])
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // ── Top Toolbar ───────────────────────────────────────────────────────
            let cropped_w = vw
                .saturating_sub(state.crop_left.saturating_add(state.crop_right))
                .max(1);
            let cropped_h = vh
                .saturating_sub(state.crop_top.saturating_add(state.crop_bottom))
                .max(1);
            let (out_w, out_h) = if state.rotate == 1 || state.rotate == 3 {
                (cropped_h, cropped_w)
            } else {
                (cropped_w, cropped_h)
            };

            let deg = match state.rotate {
                1 => "90°",
                2 => "180°",
                3 => "270°",
                _ => "0°",
            };

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);

                if secondary_button(ui, p, "Reset")
                    .on_hover_text("Reset crop, rotation, and flip")
                    .clicked()
                {
                    state.crop_top = 0;
                    state.crop_right = 0;
                    state.crop_bottom = 0;
                    state.crop_left = 0;
                    state.rotate = 0;
                    state.h_flip = false;
                    state.v_flip = false;
                }

                if toggle_btn(ui, p, !state.preview_mode, "Crop").clicked() {
                    state.preview_mode = false;
                }
                if toggle_btn(ui, p, state.preview_mode, "Preview").clicked() {
                    state.preview_mode = true;
                }

                if toggle_btn(ui, p, state.rotate != 0, deg)
                    .on_hover_text("Rotate 90° clockwise")
                    .clicked()
                {
                    state.rotate = (state.rotate + 1) % 4;
                }

                if toggle_btn(ui, p, state.h_flip, "H Flip").clicked() {
                    state.h_flip = !state.h_flip;
                }
                if toggle_btn(ui, p, state.v_flip, "V Flip").clicked() {
                    state.v_flip = !state.v_flip;
                }

                if secondary_button(ui, p, "Set Start Time").clicked() {
                    action = LargePreviewAction::SetStartTime(*preview_timestamp);
                }
                if secondary_button(ui, p, "Set End Time").clicked() {
                    action = LargePreviewAction::SetEndTime(*preview_timestamp);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, p, "Close").clicked() {
                        close_clicked = true;
                    }
                    if primary_button(ui, p, "Save").clicked() {
                        save_clicked = true;
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{vw}x{vh} → {out_w}x{out_h}"))
                            .monospace()
                            .size(12.5)
                            .color(p.muted),
                    );
                });
            });

            ui.add_space(6.0);

            // ── Center Canvas ─────────────────────────────────────────────────────
            let bottom_bar_h = 34.0;
            let avail_h = (ui.available_height() - bottom_bar_h - 6.0).max(160.0);
            let avail_w = ui.available_width().max(320.0);
            let (canvas_rect, canvas_resp) =
                ui.allocate_exact_size(egui::vec2(avail_w, avail_h), egui::Sense::click_and_drag());

            ui.painter().rect_filled(
                canvas_rect,
                CornerRadius::same(4),
                Color32::from_rgb(20, 22, 26),
            );

            if let Some(tex) = texture {
                let l_frac = (state.crop_left as f32 / vw as f32).clamp(0.0, 0.49);
                let r_frac = (state.crop_right as f32 / vw as f32).clamp(0.0, 0.49);
                let t_frac = (state.crop_top as f32 / vh as f32).clamp(0.0, 0.49);
                let b_frac = (state.crop_bottom as f32 / vh as f32).clamp(0.0, 0.49);

                if !state.preview_mode {
                    // Crop mode: full frame + dimmed margins + draggable handles
                    let tex_size = tex.size_vec2();
                    let scale =
                        (avail_w / tex_size.x.max(1.0)).min(avail_h / tex_size.y.max(1.0));
                    let draw_rect = Rect::from_center_size(canvas_rect.center(), tex_size * scale);

                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );

                    let inner = Rect::from_min_max(
                        egui::pos2(
                            draw_rect.left() + draw_rect.width() * l_frac,
                            draw_rect.top() + draw_rect.height() * t_frac,
                        ),
                        egui::pos2(
                            draw_rect.right() - draw_rect.width() * r_frac,
                            draw_rect.bottom() - draw_rect.height() * b_frac,
                        ),
                    );

                    // Handle mouse dragging on crop corners (oblique) and edges
                    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
                    let hover_pos = ui.input(|i| i.pointer.hover_pos());
                    let corner_tol = 12.0_f32;
                    let hit_tol = 10.0_f32;

                    let detect_edge = |pos: egui::Pos2| -> Option<CropEdge> {
                        if pos.distance(inner.left_top()) <= corner_tol {
                            Some(CropEdge::TopLeft)
                        } else if pos.distance(inner.right_top()) <= corner_tol {
                            Some(CropEdge::TopRight)
                        } else if pos.distance(inner.left_bottom()) <= corner_tol {
                            Some(CropEdge::BottomLeft)
                        } else if pos.distance(inner.right_bottom()) <= corner_tol {
                            Some(CropEdge::BottomRight)
                        } else {
                            let in_x = pos.x >= inner.left() - hit_tol
                                && pos.x <= inner.right() + hit_tol;
                            let in_y = pos.y >= inner.top() - hit_tol
                                && pos.y <= inner.bottom() + hit_tol;
                            if in_x && (pos.y - inner.top()).abs() <= hit_tol {
                                Some(CropEdge::Top)
                            } else if in_x && (pos.y - inner.bottom()).abs() <= hit_tol {
                                Some(CropEdge::Bottom)
                            } else if in_y && (pos.x - inner.left()).abs() <= hit_tol {
                                Some(CropEdge::Left)
                            } else if in_y && (pos.x - inner.right()).abs() <= hit_tol {
                                Some(CropEdge::Right)
                            } else {
                                None
                            }
                        }
                    };

                    if canvas_resp.drag_started() {
                        if let Some(pos) = pointer_pos {
                            state.dragging_edge = detect_edge(pos);
                        }
                    }
                    if canvas_resp.drag_stopped() {
                        state.dragging_edge = None;
                    }

                    let apply_top = |state: &mut LargePreviewState, y: f32| {
                        let frac = ((y - draw_rect.top()) / draw_rect.height().max(1.0))
                            .clamp(0.0, 1.0);
                        let max_top = vh.saturating_sub(state.crop_bottom + 16);
                        state.crop_top = ((frac * vh as f32).round() as u32).min(max_top) & !1;
                    };
                    let apply_bottom = |state: &mut LargePreviewState, y: f32| {
                        let frac = ((draw_rect.bottom() - y) / draw_rect.height().max(1.0))
                            .clamp(0.0, 1.0);
                        let max_bot = vh.saturating_sub(state.crop_top + 16);
                        state.crop_bottom = ((frac * vh as f32).round() as u32).min(max_bot) & !1;
                    };
                    let apply_left = |state: &mut LargePreviewState, x: f32| {
                        let frac = ((x - draw_rect.left()) / draw_rect.width().max(1.0))
                            .clamp(0.0, 1.0);
                        let max_left = vw.saturating_sub(state.crop_right + 16);
                        state.crop_left = ((frac * vw as f32).round() as u32).min(max_left) & !1;
                    };
                    let apply_right = |state: &mut LargePreviewState, x: f32| {
                        let frac = ((draw_rect.right() - x) / draw_rect.width().max(1.0))
                            .clamp(0.0, 1.0);
                        let max_right = vw.saturating_sub(state.crop_left + 16);
                        state.crop_right = ((frac * vw as f32).round() as u32).min(max_right) & !1;
                    };

                    if let Some(edge) = state.dragging_edge {
                        if let Some(pos) = pointer_pos {
                            match edge {
                                CropEdge::Top => {
                                    apply_top(state, pos.y);
                                    ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                                }
                                CropEdge::Bottom => {
                                    apply_bottom(state, pos.y);
                                    ctx.set_cursor_icon(CursorIcon::ResizeVertical);
                                }
                                CropEdge::Left => {
                                    apply_left(state, pos.x);
                                    ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                                }
                                CropEdge::Right => {
                                    apply_right(state, pos.x);
                                    ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
                                }
                                CropEdge::TopLeft => {
                                    apply_top(state, pos.y);
                                    apply_left(state, pos.x);
                                    ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                                }
                                CropEdge::TopRight => {
                                    apply_top(state, pos.y);
                                    apply_right(state, pos.x);
                                    ctx.set_cursor_icon(CursorIcon::ResizeNeSw);
                                }
                                CropEdge::BottomLeft => {
                                    apply_bottom(state, pos.y);
                                    apply_left(state, pos.x);
                                    ctx.set_cursor_icon(CursorIcon::ResizeNeSw);
                                }
                                CropEdge::BottomRight => {
                                    apply_bottom(state, pos.y);
                                    apply_right(state, pos.x);
                                    ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                                }
                            }
                        }
                    } else if let Some(pos) = hover_pos {
                        if let Some(edge) = detect_edge(pos) {
                            ctx.set_cursor_icon(match edge {
                                CropEdge::Top | CropEdge::Bottom => CursorIcon::ResizeVertical,
                                CropEdge::Left | CropEdge::Right => CursorIcon::ResizeHorizontal,
                                CropEdge::TopLeft | CropEdge::BottomRight => {
                                    CursorIcon::ResizeNwSe
                                }
                                CropEdge::TopRight | CropEdge::BottomLeft => {
                                    CursorIcon::ResizeNeSw
                                }
                            });
                        }
                    }

                    // Dimmed mask outside crop box
                    let shade = Color32::from_rgba_unmultiplied(0, 0, 0, 145);
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            draw_rect.min,
                            egui::pos2(draw_rect.right(), inner.top()),
                        ),
                        CornerRadius::ZERO,
                        shade,
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            egui::pos2(draw_rect.left(), inner.bottom()),
                            draw_rect.max,
                        ),
                        CornerRadius::ZERO,
                        shade,
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            egui::pos2(draw_rect.left(), inner.top()),
                            egui::pos2(inner.left(), inner.bottom()),
                        ),
                        CornerRadius::ZERO,
                        shade,
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            egui::pos2(inner.right(), inner.top()),
                            egui::pos2(draw_rect.right(), inner.bottom()),
                        ),
                        CornerRadius::ZERO,
                        shade,
                    );

                    // Crisp blue crop rectangle + 8 handles (4 edges + 4 oblique corners)
                    ui.painter().rect_stroke(
                        inner,
                        CornerRadius::ZERO,
                        Stroke::new(2.0_f32, p.accent),
                        egui::StrokeKind::Inside,
                    );
                    let hs = egui::vec2(8.0, 8.0);
                    for center in [
                        egui::pos2(inner.center().x, inner.top()),
                        egui::pos2(inner.center().x, inner.bottom()),
                        egui::pos2(inner.left(), inner.center().y),
                        egui::pos2(inner.right(), inner.center().y),
                        inner.left_top(),
                        inner.right_top(),
                        inner.left_bottom(),
                        inner.right_bottom(),
                    ] {
                        ui.painter().rect_filled(
                            Rect::from_center_size(center, hs),
                            CornerRadius::same(1),
                            p.accent,
                        );
                    }
                } else {
                    // Preview mode: show cropped + flipped UV region
                    let u0 = if state.h_flip { 1.0 - r_frac } else { l_frac };
                    let u1 = if state.h_flip { l_frac } else { 1.0 - r_frac };
                    let v0 = if state.v_flip { 1.0 - b_frac } else { t_frac };
                    let v1 = if state.v_flip { t_frac } else { 1.0 - b_frac };

                    let scale =
                        (avail_w / cropped_w as f32).min(avail_h / cropped_h as f32);
                    let draw_rect = Rect::from_center_size(
                        canvas_rect.center(),
                        egui::vec2(cropped_w as f32 * scale, cropped_h as f32 * scale),
                    );
                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(u1, v1)),
                        Color32::WHITE,
                    );

                    if state.rotate != 0 {
                        let badge_rect = Rect::from_min_size(
                            canvas_rect.left_top() + egui::vec2(10.0, 10.0),
                            egui::vec2(96.0, 22.0),
                        );
                        ui.painter().rect_filled(
                            badge_rect,
                            CornerRadius::same(4),
                            Color32::from_black_alpha(170),
                        );
                        ui.painter().text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("Rotate: {deg}"),
                            egui::FontId::proportional(11.5),
                            Color32::WHITE,
                        );
                    }
                }
            } else {
                ui.painter().text(
                    canvas_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "No preview frame available.",
                    egui::FontId::proportional(14.0),
                    p.muted,
                );
            }

            ui.add_space(6.0);

            // ── Bottom Slider + Timestamp Bar ─────────────────────────────────────
            ui.horizontal(|ui| {
                let max_dur = duration.max(0.1);
                let time_w = 68.0;
                let slider_w = (ui.available_width() - time_w - 8.0).max(120.0);
                ui.spacing_mut().slider_width = slider_w;
                let slider_resp = ui.add(
                    egui::Slider::new(preview_timestamp, 0.0..=max_dur).show_value(false),
                );
                if slider_resp.drag_stopped() {
                    action = LargePreviewAction::ScrubPreview(*preview_timestamp);
                }
                ui.add_sized(
                    [time_w, 22.0],
                    egui::Label::new(
                        RichText::new(number_to_time(*preview_timestamp))
                            .monospace()
                            .size(12.0)
                            .color(p.text),
                    ),
                );
            });
        });

    if save_clicked {
        action = LargePreviewAction::Save {
            crop_top: state.crop_top,
            crop_right: state.crop_right,
            crop_bottom: state.crop_bottom,
            crop_left: state.crop_left,
            rotate: state.rotate,
            h_flip: state.h_flip,
            v_flip: state.v_flip,
        };
        still_open = false;
        state.dragging_edge = None;
    } else if close_clicked {
        still_open = false;
        state.dragging_edge = None;
    }

    state.open = still_open;
    action
}
