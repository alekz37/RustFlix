use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::theme::Palette;

pub fn card_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(10))
}

pub fn subtle_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(10, 7))
}

pub fn section_header(ui: &mut egui::Ui, p: &Palette, title: &str) {
    ui.label(RichText::new(title).size(13.5).strong().color(p.text));
    ui.add_space(2.0);
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    let font_id = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id, fg);
    let desired = egui::vec2(galley.size().x + 16.0, galley.size().y + 6.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), bg);
        let pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, fg);
    }
}

pub fn primary_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
        .fill(p.accent)
        .stroke(Stroke::new(1.0_f32, p.accent))
        .corner_radius(CornerRadius::same(5))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn secondary_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).color(p.text))
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(5))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn danger_button(ui: &mut egui::Ui, p: &Palette, label: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
        .fill(p.danger)
        .stroke(Stroke::new(1.0_f32, p.danger))
        .corner_radius(CornerRadius::same(5))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add(btn)
}

pub fn centered_divider(ui: &mut egui::Ui, p: &Palette, label: &str) {
    ui.add_space(6.0);
    let desired = egui::vec2(ui.available_width(), 18.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let y = rect.center().y;
    let font_id = egui::FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_id, p.muted);
    let text_w = galley.size().x;
    let pad = 10.0;
    let cx = rect.center().x;
    let stroke = Stroke::new(1.0_f32, p.border);
    if cx - text_w * 0.5 - pad > rect.left() {
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(cx - text_w * 0.5 - pad, y)],
            stroke,
        );
    }
    if cx + text_w * 0.5 + pad < rect.right() {
        ui.painter().line_segment(
            [egui::pos2(cx + text_w * 0.5 + pad, y), egui::pos2(rect.right(), y)],
            stroke,
        );
    }
    ui.painter().galley(
        egui::pos2(cx - text_w * 0.5, y - galley.size().y * 0.5),
        galley,
        p.muted,
    );
    ui.add_space(4.0);
}

pub fn sub_tab_button(
    ui: &mut egui::Ui,
    p: &Palette,
    selected: bool,
    label: &str,
) -> egui::Response {
    let text_color = if selected { p.text } else { p.muted };
    let text = RichText::new(label).size(12.0).color(text_color);
    let text = if selected { text.strong() } else { text };

    let btn = egui::Button::new(text)
        .fill(if selected {
            p.card
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4))
        .min_size(egui::vec2(0.0, 24.0));

    let resp = ui.add(btn);
    if selected {
        let rect = resp.rect;
        let underline = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 3.0, rect.bottom() - 2.0),
            egui::pos2(rect.right() - 3.0, rect.bottom()),
        );
        ui.painter()
            .rect_filled(underline, CornerRadius::same(1), p.accent);
    }
    resp
}

pub fn tab_button(
    ui: &mut egui::Ui,
    p: &Palette,
    selected: bool,
    label: &str,
    badge: Option<usize>,
) -> egui::Response {
    let display = match badge {
        Some(n) if n > 0 => format!("{label} ({n})"),
        _ => label.to_string(),
    };
    let text_color = if selected { p.text } else { p.muted };
    let icon = crate::icons::icon_for_tab(label);
    let icon_size = 14.0;
    let icon_gap = if icon.is_some() { 5.0 } else { 0.0 };
    let pad_x = 10.0;

    let galley = ui.painter().layout_no_wrap(
        display,
        egui::FontId::proportional(13.0),
        text_color,
    );
    let total_w = pad_x
        + if icon.is_some() {
            icon_size + icon_gap
        } else {
            0.0
        }
        + galley.size().x
        + pad_x;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(total_w, 28.0), egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let bg = if selected {
            p.card
        } else if resp.hovered() {
            p.surface
        } else {
            Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), bg);

        let mut x = rect.left() + pad_x;
        if let Some(ic) = icon {
            let icon_color = if selected { p.accent } else { p.muted };
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(x + icon_size * 0.5, rect.center().y),
                egui::vec2(icon_size, icon_size),
            );
            crate::icons::paint_icon(ui.painter(), icon_rect, ic, icon_color);
            x += icon_size + icon_gap;
        }

        ui.painter().galley(
            egui::pos2(x, rect.center().y - galley.size().y * 0.5),
            galley,
            text_color,
        );

        if selected {
            let underline = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 4.0, rect.bottom() - 2.0),
                egui::pos2(rect.right() - 4.0, rect.bottom()),
            );
            ui.painter()
                .rect_filled(underline, CornerRadius::same(1), p.accent);
        }
    }
    resp
}
