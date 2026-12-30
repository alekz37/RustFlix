use eframe::egui::{self, RichText};
use rustflix_core::tools::{tools_dir, ToolId, ToolStatus};

use crate::theme::Palette;
use crate::ui_helpers::{card_frame, pill_badge, primary_button, secondary_button, subtle_frame};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolsDialogAction {
    None,
    InstallTool(ToolId),
    InstallAllMissing,
    Redetect,
    OpenToolsFolder,
}

pub fn show_tools_dialog(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    statuses: &[ToolStatus],
    busy: bool,
    logs: &[String],
    error: Option<&str>,
) -> ToolsDialogAction {
    let mut action = ToolsDialogAction::None;
    let mut still_open = *open;
    let has_missing = statuses.iter().any(|s| !s.installed);
    let managed_dir = tools_dir();

    egui::Window::new("Tools & Dependencies")
        .open(&mut still_open)
        .resizable(true)
        .default_width(640.0)
        .default_height(500.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("tools_dialog_scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
            ui.label(
                RichText::new(format!(
                    "Managed tools folder: {}",
                    managed_dir.display()
                ))
                .size(11.5)
                .color(p.muted),
            );
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(!busy && has_missing, |ui| {
                        primary_button(ui, p, "Auto-Install Missing")
                    })
                    .inner
                    .clicked()
                {
                    action = ToolsDialogAction::InstallAllMissing;
                }
                if ui
                    .add_enabled_ui(!busy, |ui| secondary_button(ui, p, "Re-detect"))
                    .inner
                    .clicked()
                {
                    action = ToolsDialogAction::Redetect;
                }
                if secondary_button(ui, p, "Open Tools Folder").clicked() {
                    action = ToolsDialogAction::OpenToolsFolder;
                }
                if busy {
                    ui.add_space(8.0);
                    ui.spinner();
                    ui.label(RichText::new("Installing...").color(p.accent).strong());
                }
            });

            ui.separator();

            for status in statuses {
                card_frame(p).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(status.id.display_name())
                                .size(14.0)
                                .strong()
                                .color(p.text),
                        );

                        if status.required {
                            pill_badge(ui, "Required", p.warning, p.warning_bg);
                        } else {
                            pill_badge(ui, "Optional", p.muted, p.surface);
                        }

                        if status.installed {
                            let badge_text = match status.version.as_deref() {
                                Some(v) if !v.is_empty() => format!("Installed ({v})"),
                                _ => "Installed".to_string(),
                            };
                            pill_badge(ui, &badge_text, p.success, p.success_bg);
                        } else if status.required {
                            pill_badge(ui, "Missing", p.danger, p.danger_bg);
                        } else {
                            pill_badge(ui, "Not installed", p.warning, p.warning_bg);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let btn_label = if status.installed {
                                "Reinstall"
                            } else {
                                "Install"
                            };
                            let resp = ui
                                .add_enabled_ui(!busy, |ui| {
                                    if status.installed {
                                        secondary_button(ui, p, btn_label)
                                    } else {
                                        primary_button(ui, p, btn_label)
                                    }
                                })
                                .inner;
                            let resp = if matches!(status.id, ToolId::Ffmpeg | ToolId::Ffprobe) {
                                resp.on_hover_text(
                                    "Installs the FFmpeg Suite (both ffmpeg and ffprobe)",
                                )
                            } else {
                                resp
                            };
                            if resp.clicked() {
                                action = ToolsDialogAction::InstallTool(status.id);
                            }
                        });
                    });

                    ui.add_space(2.0);
                    ui.label(RichText::new(status.description).size(12.0).color(p.muted));

                    if let Some(ref path) = status.path {
                        ui.label(
                            RichText::new(path.display().to_string())
                                .monospace()
                                .size(11.0)
                                .color(p.muted),
                        );
                    }
                });
                ui.add_space(6.0);
            }

            if let Some(err) = error {
                egui::Frame::new()
                    .fill(p.danger_bg)
                    .stroke(egui::Stroke::new(1.0_f32, p.danger))
                    .corner_radius(egui::CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(err).color(p.danger).size(12.0));
                    });
                ui.add_space(6.0);
            }

            if busy || !logs.is_empty() {
                ui.label(
                    RichText::new("Install Log")
                        .size(12.0)
                        .strong()
                        .color(p.text),
                );
                subtle_frame(p).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("tools_install_logs")
                        .max_height(150.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            if logs.is_empty() {
                                ui.label(
                                    RichText::new("Starting installation...")
                                        .monospace()
                                        .size(11.5)
                                        .color(p.muted),
                                );
                            } else {
                                for line in logs {
                                    ui.label(
                                        RichText::new(line)
                                            .monospace()
                                            .size(11.5)
                                            .color(p.text),
                                    );
                                }
                            }
                        });
                });
            }
            });
        });

    *open = still_open;
    action
}
