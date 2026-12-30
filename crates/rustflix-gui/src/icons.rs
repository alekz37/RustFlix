use std::f32::consts::TAU;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Source,
    NewProfile,
    Folder,
    Clear,
    AddToQueue,
    Convert,
    Pause,
    Cancel,
    Quality,
    Audio,
    Subtitles,
    Data,
    Cover,
    Advanced,
    SourceDetails,
    RawCommands,
    Status,
    Queue,
    Warning,
    #[allow(dead_code)]
    Refresh,
    ArrowUp,
    ArrowDown,
}

/// Map a bottom workspace tab label to its corresponding vector icon.
pub fn icon_for_tab(label: &str) -> Option<Icon> {
    match label {
        "Quality" => Some(Icon::Quality),
        "Audio" => Some(Icon::Audio),
        "Subtitles" => Some(Icon::Subtitles),
        "Data" => Some(Icon::Data),
        "Cover" => Some(Icon::Cover),
        "Advanced" => Some(Icon::Advanced),
        "Source Details" => Some(Icon::SourceDetails),
        "Raw Commands" => Some(Icon::RawCommands),
        "Encoding Status" | "Status" => Some(Icon::Status),
        "Encoding Queue" | "Queue" => Some(Icon::Queue),
        "Debug" => Some(Icon::SourceDetails),
        _ => None,
    }
}

/// Draw a crisp, minimal anti-aliased vector icon inside `rect` using normalized coordinates.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    if side <= 1.0 {
        return;
    }
    let sq = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let pt = |x: f32, y: f32| -> Pos2 {
        Pos2::new(sq.left() + x * side, sq.top() + y * side)
    };
    let sw = (side * 0.11).clamp(1.15, 2.0);
    let stroke = Stroke::new(sw, color);
    let thin_stroke = Stroke::new((sw * 0.85).max(1.0), color);

    match icon {
        Icon::Source => {
            // Rounded film/video frame with play triangle inside.
            let frame = Rect::from_min_max(pt(0.08, 0.16), pt(0.92, 0.84));
            painter.rect_stroke(
                frame,
                CornerRadius::same((side * 0.14).round() as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            // Film reel / play triangle
            let tri = vec![pt(0.42, 0.34), pt(0.42, 0.66), pt(0.68, 0.50)];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }

        Icon::NewProfile => {
            // Crisp plus sign.
            let r = 0.28;
            painter.line_segment([pt(0.50 - r, 0.50), pt(0.50 + r, 0.50)], stroke);
            painter.line_segment([pt(0.50, 0.50 - r), pt(0.50, 0.50 + r)], stroke);
        }

        Icon::Folder => {
            // Classic folder outline with top-left tab.
            let pts = vec![
                pt(0.10, 0.24),
                pt(0.40, 0.24),
                pt(0.48, 0.34),
                pt(0.90, 0.34),
                pt(0.90, 0.80),
                pt(0.10, 0.80),
                pt(0.10, 0.24),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }

        Icon::Clear => {
            // Clean diagonal X.
            let m = 0.25;
            painter.line_segment([pt(m, m), pt(1.0 - m, 1.0 - m)], stroke);
            painter.line_segment([pt(1.0 - m, m), pt(m, 1.0 - m)], stroke);
        }

        Icon::AddToQueue => {
            // Three list bars + plus on bottom-right.
            painter.line_segment([pt(0.12, 0.26), pt(0.76, 0.26)], stroke);
            painter.line_segment([pt(0.12, 0.50), pt(0.60, 0.50)], stroke);
            painter.line_segment([pt(0.12, 0.74), pt(0.46, 0.74)], stroke);
            // Plus
            painter.line_segment([pt(0.73, 0.56), pt(0.73, 0.88)], stroke);
            painter.line_segment([pt(0.57, 0.72), pt(0.89, 0.72)], stroke);
        }

        Icon::Convert => {
            // Solid play triangle.
            let tri = vec![pt(0.24, 0.16), pt(0.24, 0.84), pt(0.84, 0.50)];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }

        Icon::Pause => {
            let bar_w = (side * 0.22).max(2.0);
            let left_bar = Rect::from_min_max(pt(0.20, 0.16), pt(0.20 + bar_w / side, 0.84));
            let right_bar = Rect::from_min_max(pt(0.80 - bar_w / side, 0.16), pt(0.80, 0.84));
            let r = CornerRadius::same((side * 0.08).round() as u8);
            painter.rect_filled(left_bar, r, color);
            painter.rect_filled(right_bar, r, color);
        }
        Icon::Cancel => {
            // Circle with X inside.
            let center = pt(0.50, 0.50);
            let radius = side * 0.40;
            painter.circle_stroke(center, radius, stroke);
            let d = 0.17;
            painter.line_segment([pt(0.50 - d, 0.50 - d), pt(0.50 + d, 0.50 + d)], thin_stroke);
            painter.line_segment([pt(0.50 + d, 0.50 - d), pt(0.50 - d, 0.50 + d)], thin_stroke);
        }

        Icon::Quality => {
            // Two horizontal equalizer/slider tracks with knobs.
            painter.line_segment([pt(0.12, 0.34), pt(0.30, 0.34)], stroke);
            painter.circle_stroke(pt(0.42, 0.34), side * 0.11, stroke);
            painter.line_segment([pt(0.54, 0.34), pt(0.88, 0.34)], stroke);

            painter.line_segment([pt(0.12, 0.68), pt(0.50, 0.68)], stroke);
            painter.circle_stroke(pt(0.62, 0.68), side * 0.11, stroke);
            painter.line_segment([pt(0.74, 0.68), pt(0.88, 0.68)], stroke);
        }

        Icon::Audio => {
            // Speaker cone.
            let cone = vec![
                pt(0.14, 0.40),
                pt(0.30, 0.40),
                pt(0.48, 0.22),
                pt(0.48, 0.78),
                pt(0.30, 0.60),
                pt(0.14, 0.60),
            ];
            painter.add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));
            // Sound wave arcs.
            paint_arc(painter, pt(0.50, 0.50), side * 0.19, -0.75, 0.75, thin_stroke);
            paint_arc(painter, pt(0.50, 0.50), side * 0.34, -0.78, 0.78, thin_stroke);
        }

        Icon::Subtitles => {
            // Speech/caption box with two subtitle lines.
            let box_rect = Rect::from_min_max(pt(0.10, 0.20), pt(0.90, 0.80));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same((side * 0.12).round() as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(0.24, 0.48), pt(0.54, 0.48)], thin_stroke);
            painter.line_segment([pt(0.62, 0.48), pt(0.76, 0.48)], thin_stroke);
            painter.line_segment([pt(0.24, 0.64), pt(0.40, 0.64)], thin_stroke);
            painter.line_segment([pt(0.48, 0.64), pt(0.76, 0.64)], thin_stroke);
        }

        Icon::Data => {
            // Database stack (3 horizontal elliptical arcs + sides).
            paint_ellipse_stroke(painter, pt(0.50, 0.26), side * 0.34, side * 0.11, thin_stroke);
            painter.line_segment([pt(0.16, 0.26), pt(0.16, 0.74)], stroke);
            painter.line_segment([pt(0.84, 0.26), pt(0.84, 0.74)], stroke);
            paint_half_ellipse_bottom(painter, pt(0.50, 0.50), side * 0.34, side * 0.11, thin_stroke);
            paint_half_ellipse_bottom(painter, pt(0.50, 0.74), side * 0.34, side * 0.11, thin_stroke);
        }

        Icon::Cover => {
            // Framed image with mountains and sun dot.
            let frame = Rect::from_min_max(pt(0.10, 0.16), pt(0.90, 0.84));
            painter.rect_stroke(
                frame,
                CornerRadius::same((side * 0.12).round() as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(pt(0.32, 0.37), side * 0.08, color);
            let mtn = vec![
                pt(0.20, 0.74),
                pt(0.44, 0.48),
                pt(0.60, 0.63),
                pt(0.72, 0.50),
                pt(0.82, 0.74),
            ];
            painter.add(egui::Shape::line(mtn, thin_stroke));
        }

        Icon::Advanced => {
            // Minimal gear / cog.
            let center = pt(0.50, 0.50);
            let outer_r = side * 0.40;
            let inner_r = side * 0.29;
            let teeth = 8;
            for i in 0..teeth {
                let ang = (i as f32) * TAU / (teeth as f32);
                let p1 = Pos2::new(center.x + ang.cos() * inner_r, center.y + ang.sin() * inner_r);
                let p2 = Pos2::new(center.x + ang.cos() * outer_r, center.y + ang.sin() * outer_r);
                painter.line_segment([p1, p2], Stroke::new((sw * 1.35).clamp(1.6, 2.8), color));
            }
            painter.circle_stroke(center, side * 0.24, stroke);
        }

        Icon::SourceDetails => {
            // Info circle with 'i'.
            painter.circle_stroke(pt(0.50, 0.50), side * 0.40, stroke);
            painter.circle_filled(pt(0.50, 0.31), (side * 0.065).max(1.0), color);
            painter.line_segment([pt(0.50, 0.45), pt(0.50, 0.72)], stroke);
        }

        Icon::RawCommands => {
            // Terminal window chevron `>_`.
            let frame = Rect::from_min_max(pt(0.10, 0.18), pt(0.90, 0.82));
            painter.rect_stroke(
                frame,
                CornerRadius::same((side * 0.12).round() as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            let chev = vec![pt(0.26, 0.38), pt(0.42, 0.50), pt(0.26, 0.62)];
            painter.add(egui::Shape::line(chev, thin_stroke));
            painter.line_segment([pt(0.50, 0.62), pt(0.74, 0.62)], thin_stroke);
        }

        Icon::Status => {
            // Activity / pulse waveform.
            let wave = vec![
                pt(0.08, 0.54),
                pt(0.28, 0.54),
                pt(0.40, 0.22),
                pt(0.56, 0.78),
                pt(0.68, 0.44),
                pt(0.76, 0.54),
                pt(0.92, 0.54),
            ];
            painter.add(egui::Shape::line(wave, stroke));
        }

        Icon::Queue => {
            // Three bulleted list lines.
            for y in [0.28, 0.50, 0.72] {
                painter.circle_filled(pt(0.18, y), (side * 0.065).max(1.0), color);
                painter.line_segment([pt(0.32, y), pt(0.88, y)], stroke);
            }
        }

        Icon::Warning => {
            // Crisp warning triangle with exclamation mark.
            let tri = vec![
                pt(0.50, 0.12),
                pt(0.92, 0.86),
                pt(0.08, 0.86),
                pt(0.50, 0.12),
            ];
            painter.add(egui::Shape::line(tri, stroke));
            painter.line_segment([pt(0.50, 0.38), pt(0.50, 0.62)], stroke);
            painter.circle_filled(pt(0.50, 0.74), (side * 0.06).max(0.95), color);
        }

        Icon::Refresh => {
            // Circular arrow arc with arrowhead.
            let center = pt(0.50, 0.50);
            let r = side * 0.34;
            paint_arc(painter, center, r, 0.35, TAU - 0.55, stroke);
            let tip = pt(0.79, 0.30);
            let head = vec![tip, pt(0.82, 0.12), pt(0.62, 0.25)];
            painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
        }

        Icon::ArrowUp => {
            let tri = vec![pt(0.50, 0.24), pt(0.18, 0.72), pt(0.82, 0.72)];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }

        Icon::ArrowDown => {
            let tri = vec![pt(0.50, 0.76), pt(0.18, 0.28), pt(0.82, 0.28)];
            painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
        }
    }
}

fn paint_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    stroke: Stroke,
) {
    let steps = 16;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_angle + (end_angle - start_angle) * t;
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(egui::Shape::line(pts, stroke));
}

fn paint_ellipse_stroke(
    painter: &egui::Painter,
    center: Pos2,
    rx: f32,
    ry: f32,
    stroke: Stroke,
) {
    let steps = 20;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * TAU;
        pts.push(Pos2::new(center.x + a.cos() * rx, center.y + a.sin() * ry));
    }
    painter.add(egui::Shape::line(pts, stroke));
}

fn paint_half_ellipse_bottom(
    painter: &egui::Painter,
    center: Pos2,
    rx: f32,
    ry: f32,
    stroke: Stroke,
) {
    let steps = 12;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::PI;
        pts.push(Pos2::new(center.x + a.cos() * rx, center.y + a.sin() * ry));
    }
    painter.add(egui::Shape::line(pts, stroke));
}

/// Compact square icon-only button with hover highlight and tooltip.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    size: Vec2,
    color: Color32,
    fill: Color32,
    stroke: Stroke,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&resp);
        let bg = if resp.hovered() && ui.is_enabled() {
            visuals.bg_fill
        } else {
            fill
        };
        let fg = if ui.is_enabled() {
            color
        } else {
            color.gamma_multiply(0.45)
        };
        ui.painter()
            .rect(rect, CornerRadius::same(5), bg, stroke, egui::StrokeKind::Inside);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size.x.min(size.y) * 0.56));
        paint_icon(ui.painter(), icon_rect, icon, fg);
    }
    resp.on_hover_text(tooltip)
}

/// Styled button containing a crisp vector icon on the left followed by a text label.
#[allow(clippy::too_many_arguments)]
pub fn icon_text_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    icon_color: Color32,
    text_color: Color32,
    fill: Color32,
    stroke: Stroke,
    min_h: f32,
    strong: bool,
    icon_size: f32,
) -> egui::Response {
    let font_id = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font_id,
        text_color,
    );
    let _ = strong;
    let pad_x = 10.0;
    let gap = 6.0;
    let w = pad_x + icon_size + gap + galley.size().x + pad_x;
    let h = min_h.max(galley.size().y + 10.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if resp.is_pointer_button_down_on() {
            fill.gamma_multiply(0.86)
        } else if resp.hovered() && ui.is_enabled() {
            Color32::from_rgba_unmultiplied(
                fill.r().saturating_add(16),
                fill.g().saturating_add(16),
                fill.b().saturating_add(16),
                fill.a(),
            )
        } else {
            fill
        };
        let fg_icon = if ui.is_enabled() {
            icon_color
        } else {
            icon_color.gamma_multiply(0.45)
        };
        let fg_text = if ui.is_enabled() {
            text_color
        } else {
            text_color.gamma_multiply(0.45)
        };
        ui.painter()
            .rect(rect, CornerRadius::same(5), bg, stroke, egui::StrokeKind::Inside);
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + pad_x + icon_size * 0.5, rect.center().y),
            Vec2::splat(icon_size),
        );
        paint_icon(ui.painter(), icon_rect, icon, fg_icon);
        let text_pos = Pos2::new(
            rect.left() + pad_x + icon_size + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg_text);
    }
    resp
}
