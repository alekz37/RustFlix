use std::path::Path;

use eframe::egui::{self, RichText};

use crate::theme::Palette;
use crate::ui_helpers::danger_button;

pub fn show_about_modal(ctx: &egui::Context, p: &Palette, open: &mut bool) {
    let mut still_open = *open;
    egui::Window::new("About RustFlix")
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .default_width(360.0)
        .show(ctx, |ui| {
            ui.heading("RustFlix");
            ui.label(
                RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(p.muted),
            );
            ui.add_space(4.0);
            ui.label("Native Rust video encoding GUI built with egui/eframe.");
            ui.label(
                RichText::new("Zero Tauri • Zero WebView2 • MIT License")
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to("GitHub", "https://github.com/alekz37/RustFlix");
                ui.label("|");
                ui.hyperlink_to("Issues", "https://github.com/alekz37/RustFlix/issues");
                ui.label("|");
                ui.hyperlink_to("FastFlix Wiki", "https://github.com/cdgriffith/FastFlix/wiki");
                ui.label("|");
                ui.hyperlink_to(
                    "Build Licenses",
                    "https://github.com/cdgriffith/FastFlix/blob/master/docs/build-licenses.txt",
                );
            });
        });
    *open = still_open;
}

pub fn show_changes_modal(ctx: &egui::Context, p: &Palette, open: &mut bool) {
    let mut still_open = *open;
    egui::Window::new("Changelog")
        .open(&mut still_open)
        .default_width(520.0)
        .default_height(360.0)
        .show(ctx, |ui| {
            ui.heading(format!("RustFlix v{}", env!("CARGO_PKG_VERSION")));
            ui.label(RichText::new("Recent FastFlix Parity Updates").color(p.muted));
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                for line in [
                    "• Real original PNG encoder icons & aligned FastFlix encoder names",
                    "• Full 22-profile HEVC (x265) selector + GOP control",
                    "• Expanded Rigaya (NVEncC / QSVEncC / VCEEncC) codec controls & flags",
                    "• Expanded VP9, VVC, GIF, Gifski, WebP, and AVIF encoder options",
                    "• Centralized audio filter chain (Volume dB, Loudnorm, custom -af)",
                    "• Automatic SDH / HI / CC subtitle disposition heuristics",
                    "• Portable mode (--portable / portable.txt)",
                    "• Multiple Files batch dialog, Audio Track Selector & pop-out Logs window",
                    "• 9-language i18n, async queue saver, GitHub update check & Wiki links",
                ] {
                    ui.label(line);
                }
            });
        });
    *open = still_open;
}

pub enum ConfirmResult {
    Pending,
    Confirm,
    Cancel,
}

pub fn show_confirm_modal(
    ctx: &egui::Context,
    p: &Palette,
    title: &str,
    message: &str,
    confirm_label: &str,
    destructive: bool,
) -> ConfirmResult {
    let mut result = ConfirmResult::Pending;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(message);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    result = ConfirmResult::Cancel;
                }
                if destructive {
                    if danger_button(ui, p, confirm_label).clicked() {
                        result = ConfirmResult::Confirm;
                    }
                } else if ui.button(confirm_label).clicked() {
                    result = ConfirmResult::Confirm;
                }
            });
        });
    result
}

pub fn format_delete_incomplete_message(path: &Path) -> String {
    format!(
        "Conversion cancelled. Delete incomplete file?\n{}",
        path.display()
    )
}
