use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Stroke};

use crate::theme::Palette;
use crate::ui_helpers::primary_button;

#[allow(clippy::too_many_arguments)]
pub fn show_crop_editor(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    video_w: u32,
    video_h: u32,
    crop_top: &mut u32,
    crop_right: &mut u32,
    crop_bottom: &mut u32,
    crop_left: &mut u32,
    preview_texture: Option<&egui::TextureHandle>,
) -> bool {
    let mut changed = false;
    let mut still_open = *open;
    let vw = video_w.max(1);
    let vh = video_h.max(1);

    let mut close_clicked = false;

    egui::Window::new("Visual Crop Editor")
        .open(&mut still_open)
        .resizable(true)
        .default_width(620.0)
        .show(ctx, |ui| {
            let canvas_w = ui.available_width().max(320.0);
            let aspect = (vh as f32) / (vw as f32);
            let canvas_h = (canvas_w * aspect).clamp(180.0, 400.0);
            let (rect, _resp) =
                ui.allocate_exact_size(egui::vec2(canvas_w, canvas_h), egui::Sense::hover());

            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), p.input);

            let draw_rect = if let Some(tex) = preview_texture {
                let ts = tex.size_vec2();
                let s = (canvas_w / ts.x.max(1.0)).min(canvas_h / ts.y.max(1.0));
                let r = Rect::from_center_size(rect.center(), ts * s);
                ui.painter().image(
                    tex.id(),
                    r,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                r
            } else {
                let s = (canvas_w / vw as f32).min(canvas_h / vh as f32);
                let r =
                    Rect::from_center_size(rect.center(), egui::vec2(vw as f32 * s, vh as f32 * s));
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, p.border),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{vw}x{vh}"),
                    egui::FontId::proportional(14.0),
                    p.muted,
                );
                r
            };

            let l_frac = (*crop_left as f32 / vw as f32).clamp(0.0, 0.49);
            let r_frac = (*crop_right as f32 / vw as f32).clamp(0.0, 0.49);
            let t_frac = (*crop_top as f32 / vh as f32).clamp(0.0, 0.49);
            let b_frac = (*crop_bottom as f32 / vh as f32).clamp(0.0, 0.49);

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

            let shade = Color32::from_rgba_unmultiplied(0, 0, 0, 150);
            ui.painter().rect_filled(
                Rect::from_min_max(draw_rect.min, egui::pos2(draw_rect.right(), inner.top())),
                CornerRadius::ZERO,
                shade,
            );
            ui.painter().rect_filled(
                Rect::from_min_max(egui::pos2(draw_rect.left(), inner.bottom()), draw_rect.max),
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
            ui.painter().rect_stroke(
                inner,
                CornerRadius::ZERO,
                Stroke::new(2.0_f32, p.accent),
                egui::StrokeKind::Inside,
            );

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .add(egui::Slider::new(crop_top, 0..=vh / 2).text("Top"))
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(crop_bottom, 0..=vh / 2).text("Bottom"))
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(crop_left, 0..=vw / 2).text("Left"))
                    .changed();
                changed |= ui
                    .add(egui::Slider::new(crop_right, 0..=vw / 2).text("Right"))
                    .changed();
            });

            let cw = vw.saturating_sub(crop_left.saturating_add(*crop_right));
            let ch = vh.saturating_sub(crop_top.saturating_add(*crop_bottom));
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Result: {cw}x{ch}")).strong());
                if ui.button("Reset").clicked() {
                    *crop_top = 0;
                    *crop_right = 0;
                    *crop_bottom = 0;
                    *crop_left = 0;
                    changed = true;
                }
                if primary_button(ui, p, "Done").clicked() {
                    close_clicked = true;
                }
            });
        });

    if close_clicked {
        still_open = false;
    }
    *open = still_open;
    changed
}
