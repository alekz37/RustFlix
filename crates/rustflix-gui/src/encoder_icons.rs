use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui::{
    self, Align2, Color32, ColorImage, Context, CornerRadius, FontId, Pos2, Rect, Stroke,
    TextureHandle, TextureOptions, Vec2,
};

use crate::icons::{paint_icon, Icon};

pub const DROPDOWN_ICON_W: f32 = 38.0;
pub const DROPDOWN_ICON_H: f32 = 24.0;
pub const BUTTON_ICON_W: f32 = 30.0;
pub const BUTTON_ICON_H: f32 = 18.0;

fn icon_bytes_for_encoder(name: &str) -> Option<(&'static str, &'static [u8])> {
    match name {
        "HEVC (x265)" => Some(("icon_x265", include_bytes!("../assets/encoders/icon_x265.png"))),
        "AVC (x264)" => Some(("icon_x264", include_bytes!("../assets/encoders/icon_x264.png"))),
        "HEVC (NVENC)" | "AV1 (NVENC)" => Some((
            "icon_nvenc",
            include_bytes!("../assets/encoders/icon_nvenc.png"),
        )),
        "HEVC (NVEncC)" | "AVC (NVEncC)" | "AV1 (NVEncC)" | "NVEncC HEVC" | "NVEncC AVC"
        | "NVEncC AV1" => Some((
            "icon_nvencc",
            include_bytes!("../assets/encoders/icon_nvencc.png"),
        )),
        "HEVC (QSVEncC)" | "AVC (QSVEncC)" | "AV1 (QSVEncC)" | "QSVEncC HEVC" | "QSVEncC AVC"
        | "QSVEncC AV1" => Some((
            "icon_qsvencc",
            include_bytes!("../assets/encoders/icon_qsvencc.png"),
        )),
        "HEVC (VCEEncC)" | "AVC (VCEEncC)" | "AV1 (VCEEncC)" | "VCEEncC HEVC" | "VCEEncC AVC"
        | "VCEEncC AV1" => Some((
            "icon_vceencc",
            include_bytes!("../assets/encoders/icon_vceencc.png"),
        )),
        "HEVC (Video Toolbox)" => Some((
            "icon_hevc_toolbox",
            include_bytes!("../assets/encoders/icon_hevc_toolbox.png"),
        )),
        "H264 (Video Toolbox)" => Some((
            "icon_h264_toolbox",
            include_bytes!("../assets/encoders/icon_h264_toolbox.png"),
        )),
        "AV1 (AOM)" => Some((
            "icon_av1_aom",
            include_bytes!("../assets/encoders/icon_av1_aom.png"),
        )),
        "AV1 (rav1e)" => Some((
            "icon_rav1e",
            include_bytes!("../assets/encoders/icon_rav1e.png"),
        )),
        "AV1 (SVT AV1)" | "AVIF (SVT AV1)" => Some((
            "icon_svt_av1",
            include_bytes!("../assets/encoders/icon_svt_av1.png"),
        )),
        "VAAPI HEVC" | "VAAPI H264" | "VAAPI MPEG2" | "VAAPI VP9" => Some((
            "icon_vaapi",
            include_bytes!("../assets/encoders/icon_vaapi.png"),
        )),
        "VP9" => Some(("icon_vp9", include_bytes!("../assets/encoders/icon_vp9.png"))),
        "VVC" => Some(("icon_vvc", include_bytes!("../assets/encoders/icon_vvc.png"))),
        "GIF" => Some(("icon_gif", include_bytes!("../assets/encoders/icon_gif.png"))),
        "GIF (gifski)" | "Gifski" => Some((
            "icon_gifski",
            include_bytes!("../assets/encoders/icon_gifski.png"),
        )),
        "WebP" => Some((
            "icon_webp",
            include_bytes!("../assets/encoders/icon_webp.png"),
        )),
        _ => None,
    }
}

fn load_icon_texture(ctx: &Context, key: &'static str, bytes: &'static [u8]) -> Option<TextureHandle> {
    static CACHE: OnceLock<Mutex<HashMap<&'static str, TextureHandle>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(handle) = guard.get(key) {
            return Some(handle.clone());
        }
    }

    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for (x, y, px) in img.enumerate_pixels() {
        if px[3] > 8 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    let color_image = if min_x <= max_x && min_y <= max_y {
        let cw = max_x - min_x + 1;
        let ch = max_y - min_y + 1;
        let cropped = image::imageops::crop_imm(&img, min_x, min_y, cw, ch).to_image();
        ColorImage::from_rgba_unmultiplied([cw as usize, ch as usize], cropped.as_raw())
    } else {
        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw())
    };
    let handle = ctx.load_texture(format!("encoder_icon_{key}"), color_image, TextureOptions::LINEAR);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, handle.clone());
    }
    Some(handle)
}

fn fit_rect(outer: Rect, tex_size: Vec2) -> Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
        return outer;
    }
    let scale = (outer.width() / tex_size.x).min(outer.height() / tex_size.y);
    let fitted = tex_size * scale;
    Rect::from_center_size(outer.center(), fitted)
}

fn paint_copy_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let side = rect.width().min(rect.height()) * 0.85;
    let sq = Rect::from_center_size(rect.center(), Vec2::splat(side));
    let stroke = Stroke::new(1.3_f32, color);
    let back = Rect::from_min_max(
        Pos2::new(sq.left() + side * 0.14, sq.top() + side * 0.08),
        Pos2::new(sq.left() + side * 0.68, sq.top() + side * 0.72),
    );
    let front = Rect::from_min_max(
        Pos2::new(sq.left() + side * 0.34, sq.top() + side * 0.28),
        Pos2::new(sq.left() + side * 0.88, sq.top() + side * 0.92),
    );
    painter.rect_stroke(back, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
    painter.rect_filled(front, CornerRadius::same(2), Color32::from_rgba_unmultiplied(0, 0, 0, 0));
    painter.rect_stroke(front, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
}

/// Paint the original brand logo icon for an encoder inside `rect`, preserving aspect ratio.
pub fn paint_encoder_icon(
    ctx: &Context,
    painter: &egui::Painter,
    rect: Rect,
    name: &str,
    fg: Color32,
) {
    if let Some((key, bytes)) = icon_bytes_for_encoder(name) {
        if let Some(tex) = load_icon_texture(ctx, key, bytes) {
            let draw_rect = fit_rect(rect, tex.size_vec2());
            painter.image(
                tex.id(),
                draw_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            return;
        }
    }

    match name {
        "Modify" => {
            let sq = Rect::from_center_size(rect.center(), Vec2::splat(rect.height().min(20.0)));
            paint_icon(painter, sq, Icon::Advanced, fg);
        }
        "Copy" => {
            paint_copy_icon(painter, rect, fg);
        }
        _ => {
            let pill = Rect::from_center_size(rect.center(), Vec2::new(34.0, 17.0));
            painter.rect(
                pill,
                CornerRadius::same(4),
                Color32::from_rgb(76, 86, 102),
                Stroke::new(0.5_f32, Color32::from_white_alpha(38)),
                egui::StrokeKind::Inside,
            );
            painter.text(
                pill.center() + Vec2::new(0.0, 0.2),
                Align2::CENTER_CENTER,
                "ENC",
                FontId::proportional(9.5),
                Color32::WHITE,
            );
        }
    }
}
