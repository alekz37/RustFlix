use std::path::PathBuf;

use eframe::egui::{self, RichText};
use rustflix_core::config::{Config, EnvironmentInfo, Theme};
use rustflix_core::naming::{generate_preview, validate_template};

use crate::i18n::AppLanguage;
use crate::theme::Palette;
use crate::ui_helpers::{pill_badge, primary_button, secondary_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Saved,
    OpenToolsManager,
}

pub fn show_settings_dialog(
    ctx: &egui::Context,
    p: &Palette,
    open: &mut bool,
    config: &mut Config,
    env: &EnvironmentInfo,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    let mut still_open = *open;

    egui::Window::new("Settings")
        .open(&mut still_open)
        .resizable(true)
        .default_width(660.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("settings_dialog_scroll")
                .auto_shrink([false, true])
                .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if env.ffmpeg_found {
                    pill_badge(
                        ui,
                        &format!("FFmpeg {}", env.ffmpeg_version),
                        p.success,
                        p.success_bg,
                    );
                } else {
                    pill_badge(ui, "FFmpeg missing", p.warning, p.warning_bg);
                }
                if env.ffprobe_found {
                    pill_badge(
                        ui,
                        &format!("FFprobe {}", env.ffprobe_version),
                        p.success,
                        p.success_bg,
                    );
                } else {
                    pill_badge(ui, "FFprobe missing", p.warning, p.warning_bg);
                }
                if env.opencl_support {
                    pill_badge(ui, "OpenCL: Yes", p.accent, p.info_bg);
                } else {
                    pill_badge(ui, "OpenCL: No", p.muted, p.surface);
                }
                if let Some(gpu) = env.gpus.first() {
                    pill_badge(
                        ui,
                        &format!("GPU: {}", gpu.name),
                        p.accent,
                        p.info_bg,
                    );
                }
                if env.supports_dual_nvenc {
                    pill_badge(ui, "Dual NVENC", p.success, p.success_bg);
                }
                if env.has_cuda() {
                    pill_badge(ui, "CUDA / NVDEC: Yes", p.success, p.success_bg);
                }
                if secondary_button(ui, p, "Manage / Auto-Install Tools...").clicked() {
                    action = SettingsAction::OpenToolsManager;
                }
            });
            ui.separator();

            egui::Grid::new("settings_grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    path_row(ui, "FFmpeg path:", &mut config.ffmpeg, false);
                    path_row(ui, "FFprobe path:", &mut config.ffprobe, false);
                    path_row(ui, "HDR10+ tool:", &mut config.hdr10plus_parser, false);
                    path_row(ui, "NVEncC64 path:", &mut config.nvencc, false);
                    path_row(ui, "QSVEncC64 path:", &mut config.qsvencc, false);
                    path_row(ui, "VCEEncC64 path:", &mut config.vceencc, false);
                    path_row(ui, "Gifski path:", &mut config.gifski, false);
                    path_row(
                        ui,
                        "Default Source dir:",
                        &mut config.source_directory,
                        true,
                    );
                    path_row(
                        ui,
                        "Default Output dir:",
                        &mut config.output_directory,
                        true,
                    );

                    ui.label("Work directory:");
                    ui.horizontal(|ui| {
                        let mut wp = config.work_path.to_string_lossy().to_string();
                        if ui
                            .add_sized([280.0, 21.0], egui::TextEdit::singleline(&mut wp))
                            .changed()
                        {
                            config.work_path = PathBuf::from(wp);
                        }
                        if ui.button("Browse").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                config.work_path = dir;
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Theme:");
                    egui::ComboBox::from_id_salt("settings_theme")
                        .selected_text(config.theme.as_str())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut config.theme, Theme::Onyx, "onyx");
                            ui.selectable_value(&mut config.theme, Theme::Dark, "dark");
                            ui.selectable_value(&mut config.theme, Theme::Light, "light");
                        });
                    ui.end_row();

                    ui.label("Language:");
                    let current_lang = AppLanguage::from_code(&config.language);
                    egui::ComboBox::from_id_salt("settings_lang")
                        .selected_text(current_lang.label())
                        .show_ui(ui, |ui| {
                            for &lang in AppLanguage::ALL {
                                ui.selectable_value(
                                    &mut config.language,
                                    lang.code().to_string(),
                                    lang.label(),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("FFmpeg Channel:");
                    egui::ComboBox::from_id_salt("settings_ffmpeg_channel")
                        .selected_text(&config.ffmpeg_channel)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut config.ffmpeg_channel,
                                "latest".to_string(),
                                "latest",
                            );
                            ui.selectable_value(
                                &mut config.ffmpeg_channel,
                                "stable".to_string(),
                                "stable",
                            );
                        });
                    ui.end_row();

                    path_row(ui, "Tesseract (OCR):", &mut config.tesseract_path, false);

                    ui.label("Output Name Template:");
                    ui.vertical(|ui| {
                        ui.add_sized(
                            [340.0, 21.0],
                            egui::TextEdit::singleline(&mut config.output_name_format),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for chip in [
                                "{source}",
                                "{resolution}",
                                "{codec}",
                                "{hdr}",
                                "{rand_4}",
                                "{rand_8}",
                            ] {
                                if ui.small_button(chip).clicked() {
                                    config.output_name_format.push_str(chip);
                                }
                            }
                        });
                        match validate_template(&config.output_name_format) {
                            Ok(()) => {
                                ui.label(
                                    RichText::new(format!(
                                        "Preview: {}",
                                        generate_preview(&config.output_name_format)
                                    ))
                                    .size(11.5)
                                    .color(p.muted),
                                );
                            }
                            Err(e) => {
                                ui.colored_label(p.danger, e);
                            }
                        }
                    });
                    ui.end_row();

                    ui.label("Max Concurrent Queue Jobs:");
                    ui.horizontal(|ui| {
                        let mut jobs = config.max_concurrent_jobs.clamp(1, 4);
                        if ui
                            .add(egui::Slider::new(&mut jobs, 1..=4).text("jobs"))
                            .changed()
                        {
                            config.max_concurrent_jobs = jobs;
                        }
                        ui.label(
                            RichText::new("(Parallel encoding workers)")
                                .size(11.5)
                                .color(p.muted),
                        );
                    });
                    ui.end_row();

                    ui.label("Behavior:");
                    ui.vertical(|ui| {
                        ui.checkbox(&mut config.auto_crop, "Auto-crop on load");
                        let mut cuda_pipe = config.prefer_cuda_pipeline.unwrap_or(false);
                        if ui
                            .checkbox(
                                &mut cuda_pipe,
                                "Prefer full-VRAM CUDA pipeline (NVENC)",
                            )
                            .changed()
                        {
                            config.prefer_cuda_pipeline = Some(cuda_pipe);
                        }
                        ui.checkbox(
                            &mut config.keep_source_after_encode,
                            "Keep source after queueing",
                        );
                        ui.checkbox(
                            &mut config.disable_deinterlace_check,
                            "Skip interlace check on load",
                        );
                        ui.checkbox(
                            &mut config.disable_cover_extraction,
                            "Skip cover extraction on load",
                        );
                        ui.checkbox(&mut config.enable_history, "Enable encoding history");
                        ui.checkbox(&mut config.sticky_tabs, "Sticky tabs");
                        ui.checkbox(&mut config.use_sane_audio, "Filter to sane audio encoders");
                        ui.checkbox(
                            &mut config.show_complete_message,
                            "Show completion notification",
                        );
                        ui.checkbox(
                            &mut config.play_complete_sound,
                            "Play completion sound",
                        );
                        ui.checkbox(&mut config.show_error_message, "Show error notification");
                        ui.checkbox(
                            &mut config.check_updates_on_startup,
                            "Check for updates on startup",
                        );
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut config.pgs_ocr_enabled, "Enable PGS OCR");
                            ui.hyperlink_to(
                                "(Setup Guide)",
                                "https://github.com/cdgriffith/FastFlix/wiki/PGS-OCR-Setup",
                            );
                        });
                    });
                    ui.end_row();
                });

            ui.separator();
            ui.horizontal(|ui| {
                if primary_button(ui, p, "Save & Re-detect FFmpeg").clicked() {
                    let _ = config.save();
                    action = SettingsAction::Saved;
                }
            });
            });
        });

    *open = still_open;
    action
}

fn path_row(ui: &mut egui::Ui, label: &str, target: &mut Option<PathBuf>, is_folder: bool) {
    ui.label(label);
    let mut text = target
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    ui.horizontal(|ui| {
        if ui
            .add_sized([280.0, 21.0], egui::TextEdit::singleline(&mut text))
            .changed()
        {
            *target = if text.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(text))
            };
        }
        if ui.button("Browse").clicked() {
            let picked = if is_folder {
                rfd::FileDialog::new().pick_folder()
            } else {
                rfd::FileDialog::new().pick_file()
            };
            if let Some(p) = picked {
                *target = Some(p);
            }
        }
    });
    ui.end_row();
}
