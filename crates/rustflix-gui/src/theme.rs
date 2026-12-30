use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Stroke, TextStyle, Visuals};
use rustflix_core::Theme;

/// Clean, restrained color palette shared across all RustFlix UI components.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub surface: Color32,
    pub input: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub success: Color32,
    pub success_bg: Color32,
    pub warning: Color32,
    pub warning_bg: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub info_bg: Color32,
}

impl Palette {
    pub fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Onyx => Self {
                bg: Color32::from_rgb(0x14, 0x18, 0x1d),
                card: Color32::from_rgb(0x1b, 0x21, 0x28),
                surface: Color32::from_rgb(0x22, 0x2a, 0x33),
                input: Color32::from_rgb(0x16, 0x1c, 0x22),
                border: Color32::from_rgb(0x2c, 0x35, 0x40),
                accent: Color32::from_rgb(0x3b, 0x82, 0xf6),
                accent_hover: Color32::from_rgb(0x60, 0xa5, 0xfa),
                text: Color32::from_rgb(0xe6, 0xed, 0xf3),
                muted: Color32::from_rgb(0x8b, 0x98, 0xa5),
                success: Color32::from_rgb(0x22, 0xc5, 0x5e),
                success_bg: Color32::from_rgb(0x16, 0x33, 0x24),
                warning: Color32::from_rgb(0xf5, 0x9e, 0x0b),
                warning_bg: Color32::from_rgb(0x3a, 0x2c, 0x12),
                danger: Color32::from_rgb(0xef, 0x44, 0x44),
                danger_bg: Color32::from_rgb(0x3a, 0x19, 0x1b),
                info_bg: Color32::from_rgb(0x1a, 0x2a, 0x3f),
            },
            Theme::Dark => Self {
                // Refined Slate Charcoal: high-contrast dark studio theme distinct from Onyx
                bg: Color32::from_rgb(0x11, 0x13, 0x18),
                card: Color32::from_rgb(0x18, 0x1c, 0x24),
                surface: Color32::from_rgb(0x22, 0x27, 0x33),
                input: Color32::from_rgb(0x13, 0x16, 0x1d),
                border: Color32::from_rgb(0x30, 0x37, 0x46),
                accent: Color32::from_rgb(0x63, 0x66, 0xf1),
                accent_hover: Color32::from_rgb(0x81, 0x8c, 0xf8),
                text: Color32::from_rgb(0xf1, 0xf5, 0xf9),
                muted: Color32::from_rgb(0x94, 0xa3, 0xb8),
                success: Color32::from_rgb(0x22, 0xc5, 0x5e),
                success_bg: Color32::from_rgb(0x13, 0x31, 0x23),
                warning: Color32::from_rgb(0xf5, 0x9e, 0x0b),
                warning_bg: Color32::from_rgb(0x36, 0x28, 0x10),
                danger: Color32::from_rgb(0xf4, 0x3f, 0x5e),
                danger_bg: Color32::from_rgb(0x3a, 0x17, 0x22),
                info_bg: Color32::from_rgb(0x1e, 0x22, 0x44),
            },
            Theme::Light => Self {
                // Daylight: crisp cool-gray canvas with white cards and dark slate text
                bg: Color32::from_rgb(0xee, 0xf2, 0xf6),
                card: Color32::from_rgb(0xff, 0xff, 0xff),
                surface: Color32::from_rgb(0xe2, 0xe8, 0xf0),
                input: Color32::from_rgb(0xff, 0xff, 0xff),
                border: Color32::from_rgb(0xcb, 0xd5, 0xe1),
                accent: Color32::from_rgb(0x25, 0x63, 0xeb),
                accent_hover: Color32::from_rgb(0x1d, 0x4e, 0xd8),
                text: Color32::from_rgb(0x0f, 0x17, 0x2a),
                muted: Color32::from_rgb(0x47, 0x55, 0x69),
                success: Color32::from_rgb(0x15, 0x80, 0x3d),
                success_bg: Color32::from_rgb(0xdc, 0xfc, 0xe7),
                warning: Color32::from_rgb(0xb4, 0x53, 0x09),
                warning_bg: Color32::from_rgb(0xfe, 0xf3, 0xc7),
                danger: Color32::from_rgb(0xb9, 0x1c, 0x1c),
                danger_bg: Color32::from_rgb(0xfe, 0xe2, 0xe2),
                info_bg: Color32::from_rgb(0xdb, 0xea, 0xfe),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let p = Palette::for_theme(theme);
    let egui_theme = if matches!(theme, Theme::Light) {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    };
    ctx.set_theme(egui_theme);

    let mut visuals = if matches!(theme, Theme::Light) {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = p.bg;
    visuals.window_fill = p.card;
    visuals.extreme_bg_color = p.input;
    visuals.faint_bg_color = p.surface;
    visuals.override_text_color = Some(p.text);
    visuals.selection.bg_fill = p.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.window_corner_radius = CornerRadius::same(6);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border);
    visuals.menu_corner_radius = CornerRadius::same(6);

    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(5);

    visuals.widgets.inactive.bg_fill = p.input;
    visuals.widgets.inactive.weak_bg_fill = p.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    let hover_bg = if matches!(theme, Theme::Light) {
        Color32::from_rgb(0xd8, 0xe2, 0xee)
    } else {
        p.surface
    };
    visuals.widgets.hovered.bg_fill = hover_bg;
    visuals.widgets.hovered.weak_bg_fill = hover_bg;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.open.bg_fill = p.surface;
    visuals.widgets.open.weak_bg_fill = p.surface;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.open.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.weak_bg_fill = p.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_hover);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    let mut style = (*ctx.style_of(egui_theme)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = Margin::same(14);
    style.spacing.combo_height = 240.0;
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(16.5));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(13.5));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(13.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(12.5));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.5));
    ctx.set_style_of(egui_theme, style);
}

/// Register system CJK fallback fonts so Chinese (中文) and Japanese (日本語)
/// render cleanly instead of tofu boxes (`□□`).
pub fn install_cjk_fallback_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates: &[(&str, &str)] = &[
        #[cfg(windows)]
        ("cjk_msyh", "C:\\Windows\\Fonts\\msyh.ttc"),
        #[cfg(windows)]
        ("cjk_yugothic", "C:\\Windows\\Fonts\\YuGothR.ttc"),
        #[cfg(windows)]
        ("cjk_msgothic", "C:\\Windows\\Fonts\\msgothic.ttc"),
        #[cfg(windows)]
        ("cjk_simsun", "C:\\Windows\\Fonts\\simsun.ttc"),
        #[cfg(target_os = "macos")]
        ("cjk_pingfang", "/System/Library/Fonts/PingFang.ttc"),
        #[cfg(target_os = "macos")]
        (
            "cjk_hiragino",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
        ),
        #[cfg(target_os = "linux")]
        (
            "cjk_noto_sc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ),
        #[cfg(target_os = "linux")]
        (
            "cjk_noto_jp",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        ),
    ];

    let mut loaded = Vec::new();
    for &(name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            loaded.push(name.to_owned());
        }
    }

    if !loaded.is_empty() {
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            fam.extend(loaded.iter().cloned());
        }
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            fam.extend(loaded);
        }
        ctx.set_fonts(fonts);
    }
}
