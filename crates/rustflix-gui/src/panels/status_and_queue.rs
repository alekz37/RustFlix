use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};
use rustflix_core::models::video::{CommandSpec, Video};
use rustflix_core::platform::ProcessPriority;
use rustflix_core::runner::ProgressMetrics;
use rustflix_core::time::format_duration_hms;

use crate::icons::{icon_button, Icon};
use crate::theme::Palette;
use crate::ui_helpers::{
    card_frame, pill_badge, primary_button, secondary_button, section_header, subtle_frame,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusPanelAction {
    None,
    OpenToolsManager,
    OpenLogsFolder,
}

fn error_mentions_missing_tool(err: &str) -> bool {
    let lower = err.to_lowercase();
    lower.contains("not installed")
        || lower.contains("not found")
        || lower.contains("missing")
        || lower.contains("program not found")
        || lower.contains("nvencc")
        || lower.contains("qsvencc")
        || lower.contains("vceencc")
        || lower.contains("gifski")
        || lower.contains("hdr10plus")
        || lower.contains("ffmpeg")
        || lower.contains("ffprobe")
}

pub fn show_source_details(ui: &mut egui::Ui, p: &Palette, video: Option<&Video>) {
    let Some(v) = video else {
        card_frame(p).show(ui, |ui| {
            ui.label(RichText::new("No video loaded.").color(p.muted));
        });
        return;
    };

    card_frame(p).show(ui, |ui| {
        section_header(ui, p, "Source Summary");
        ui.horizontal_wrapped(|ui| {
            pill_badge(
                ui,
                &format!("{}x{}", v.width(), v.height()),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!("Duration: {}", format_duration_hms(v.duration)),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!("Video: {}", v.streams.video.len()),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!("Audio: {}", v.streams.audio.len()),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!("Subs: {}", v.streams.subtitle.len()),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!("Data: {}", v.streams.data.len()),
                p.text,
                p.surface,
            );
            pill_badge(ui, v.hdr_type(), p.success, p.success_bg);
        });
    });

    ui.add_space(6.0);
    let text = serde_json::to_string_pretty(&v.streams).unwrap_or_else(|_| "{}".to_string());
    ui.horizontal(|ui| {
        if ui.small_button("Copy JSON").clicked() {
            ui.ctx().copy_text(text.clone());
        }
    });
    egui::ScrollArea::both().show(ui, |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut text.as_str())
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
    });
}

pub fn show_raw_commands(
    ui: &mut egui::Ui,
    p: &Palette,
    commands: &[CommandSpec],
    last_error: Option<&str>,
) {
    if let Some(err) = last_error {
        subtle_frame(p).show(ui, |ui| {
            ui.colored_label(p.danger, format!("Error: {err}"));
        });
        ui.add_space(4.0);
    }
    if commands.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(
                RichText::new(
                    "No commands generated yet. Load a video and specify an output path.",
                )
                .color(p.muted),
            );
        });
        return;
    }

    ui.horizontal(|ui| {
        if ui.small_button("Copy All").clicked() {
            let all = commands
                .iter()
                .map(CommandSpec::to_display_string)
                .collect::<Vec<_>>()
                .join("\n\n");
            ui.ctx().copy_text(all);
        }
    });

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (idx, cmd) in commands.iter().enumerate() {
            let display = cmd.to_display_string();
            card_frame(p).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("Command #{}: {}", idx + 1, cmd.name));
                    if ui.small_button("Copy").clicked() {
                        ui.ctx().copy_text(display.clone());
                    }
                });
                ui.add(
                    egui::TextEdit::multiline(&mut display.as_str())
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
            });
            ui.add_space(4.0);
        }
    });
}

pub fn show_status_panel(
    ui: &mut egui::Ui,
    p: &Palette,
    logs: &mut Vec<String>,
    hide_nal: &mut bool,
    progress: &ProgressMetrics,
    last_error: Option<&str>,
    logs_dir: &Path,
) -> StatusPanelAction {
    let mut action = StatusPanelAction::None;

    if let Some(err) = last_error {
        egui::Frame::new()
            .fill(p.danger_bg)
            .stroke(egui::Stroke::new(1.0_f32, p.danger))
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new("Encoding Error")
                        .size(13.0)
                        .strong()
                        .color(p.danger),
                );
                ui.add_space(2.0);
                ui.label(RichText::new(err).monospace().size(12.0).color(p.danger));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if secondary_button(ui, p, "Copy Error").clicked() {
                        ui.ctx().copy_text(err.to_string());
                    }
                    if secondary_button(ui, p, "Open Logs Folder").clicked() {
                        let _ = std::fs::create_dir_all(logs_dir);
                        action = StatusPanelAction::OpenLogsFolder;
                    }
                    if error_mentions_missing_tool(err)
                        && primary_button(ui, p, "Install Missing Tool...").clicked()
                    {
                        action = StatusPanelAction::OpenToolsManager;
                    }
                });
            });
        ui.add_space(6.0);
    }

    card_frame(p).show(ui, |ui| {
        let pct = progress.percent.unwrap_or(0.0);
        ui.add(egui::ProgressBar::new(pct / 100.0).text(format!("{pct:.1}%")));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            pill_badge(
                ui,
                &format!(
                    "ETA: {}",
                    progress
                        .eta_secs
                        .map(format_duration_hms)
                        .unwrap_or_else(|| "N/A".to_string())
                ),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!(
                    "Speed: {}",
                    progress
                        .speed
                        .map(|s| format!("{s:.2}x"))
                        .unwrap_or_else(|| "N/A".to_string())
                ),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!(
                    "Est. Size: {}",
                    progress
                        .estimated_size_mb
                        .map(|m| format!("{m:.1} MB"))
                        .unwrap_or_else(|| "N/A".to_string())
                ),
                p.text,
                p.surface,
            );
            ui.checkbox(hide_nal, "Hide NAL units");
            if ui.small_button("Copy Log").clicked() {
                ui.ctx().copy_text(logs.join("\n"));
            }
            if ui.small_button("Clear Log").clicked() {
                logs.clear();
            }
            if ui.small_button("Open Logs Folder").clicked() {
                let _ = std::fs::create_dir_all(logs_dir);
                action = StatusPanelAction::OpenLogsFolder;
            }
        });
    });

    ui.add_space(4.0);

    let filtered: Vec<&String> = logs
        .iter()
        .filter(|line| {
            !(*hide_nal
                && (line.ends_with("NAL unit 62")
                    || line.ends_with("NAL unit 63")
                    || line.trim_start().starts_with("Last message repeated")))
        })
        .collect();

    let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show_rows(ui, row_height, filtered.len(), |ui, range| {
            for idx in range {
                let line = filtered[idx];
                let color = if line.contains("[ERROR]") {
                    p.danger
                } else if line.contains("[WARN]") {
                    p.warning
                } else if line.contains("[CMD]") {
                    p.accent
                } else {
                    p.text
                };
                ui.label(RichText::new(line).monospace().color(color));
            }
        });

    action
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterDoneAction {
    None,
    Shutdown,
    Restart,
    Hibernate,
}

impl AfterDoneAction {
    pub fn label(self) -> &'static str {
        match self {
            AfterDoneAction::None => "Do Nothing",
            AfterDoneAction::Shutdown => "Shutdown",
            AfterDoneAction::Restart => "Restart",
            AfterDoneAction::Hibernate => "Hibernate",
        }
    }
}

pub fn show_debug_panel(
    ui: &mut egui::Ui,
    p: &Palette,
    config: &rustflix_core::config::Config,
    env: &rustflix_core::config::EnvironmentInfo,
    video: Option<&Video>,
) {
    card_frame(p).show(ui, |ui| {
        section_header(ui, p, "Environment & FFmpeg Details");
        ui.horizontal_wrapped(|ui| {
            pill_badge(
                ui,
                if env.ffmpeg_found { "FFmpeg: OK" } else { "FFmpeg: Missing" },
                if env.ffmpeg_found { p.success } else { p.danger },
                if env.ffmpeg_found { p.success_bg } else { p.danger_bg },
            );
            pill_badge(
                ui,
                if env.ffprobe_found { "FFprobe: OK" } else { "FFprobe: Missing" },
                if env.ffprobe_found { p.success } else { p.danger },
                if env.ffprobe_found { p.success_bg } else { p.danger_bg },
            );
            pill_badge(
                ui,
                &format!("Encoders: {}", env.video_encoders.len()),
                p.text,
                p.surface,
            );
            pill_badge(
                ui,
                &format!("Work Dir: {}", config.work_path.display()),
                p.text,
                p.surface,
            );
        });
        if let Some(ref ff) = config.ffmpeg {
            ui.label(
                RichText::new(format!("ffmpeg: {}", ff.display()))
                    .monospace()
                    .size(11.5)
                    .color(p.muted),
            );
        }
        if let Some(ref fp) = config.ffprobe {
            ui.label(
                RichText::new(format!("ffprobe: {}", fp.display()))
                    .monospace()
                    .size(11.5)
                    .color(p.muted),
            );
        }
    });

    ui.add_space(6.0);

    let mut enc_list = env.video_encoders.to_vec();
    enc_list.sort();
    let enc_text = if enc_list.is_empty() {
        "No FFmpeg encoders detected.".to_string()
    } else {
        enc_list.join(", ")
    };

    let video_json = video
        .and_then(|v| serde_json::to_string_pretty(&v.video_settings).ok())
        .unwrap_or_else(|| "No video loaded.".to_string());

    let full_dump = format!(
        "=== Detected Encoders ({}) ===\n{}\n\n=== Video Settings ===\n{}",
        enc_list.len(),
        enc_text,
        video_json
    );

    ui.horizontal(|ui| {
        if ui.small_button("Copy Debug Info").clicked() {
            ui.ctx().copy_text(full_dump.clone());
        }
    });

    egui::ScrollArea::both().id_salt("debug_panel_scroll").show(ui, |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut full_dump.as_str())
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
    });
}

pub enum QueueAction {
    None,
    MoveUp(usize),
    MoveDown(usize),
    Remove(usize),
    Reload(usize),
    Retry(usize),
    ResumeJob(usize),
    ClearCompleted,
    SaveQueue,
    LoadQueue,
    OpenFolder(PathBuf),
    WatchOutput(PathBuf),
    PauseEncode,
    ResumeEncode,
    AddBatch,
}

#[allow(clippy::too_many_arguments)]
pub fn show_queue_panel(
    ui: &mut egui::Ui,
    p: &Palette,
    queue: &[Video],
    priority: &mut ProcessPriority,
    ignore_errors: &mut bool,
    queue_paused: &mut bool,
    encode_paused: bool,
    currently_encoding: bool,
    after_done: &mut AfterDoneAction,
) -> QueueAction {
    let mut action = QueueAction::None;

    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Priority:").color(p.muted));
        egui::ComboBox::from_id_salt("queue_priority")
            .selected_text(priority.label())
            .show_ui(ui, |ui| {
                for &pr in ProcessPriority::ALL {
                    ui.selectable_value(priority, pr, pr.label());
                }
            });
        ui.label(RichText::new("After Done:").color(p.muted));
        egui::ComboBox::from_id_salt("queue_after_done")
            .selected_text(after_done.label())
            .show_ui(ui, |ui| {
                for ad in [
                    AfterDoneAction::None,
                    AfterDoneAction::Shutdown,
                    AfterDoneAction::Restart,
                    AfterDoneAction::Hibernate,
                ] {
                    ui.selectable_value(after_done, ad, ad.label());
                }
            });
        ui.checkbox(queue_paused, "Pause Queue");
        ui.checkbox(ignore_errors, "Ignore Errors");
        if currently_encoding {
            if encode_paused {
                if ui.small_button("Resume Encode").clicked() {
                    action = QueueAction::ResumeEncode;
                }
            } else if ui.small_button("Pause Encode").clicked() {
                action = QueueAction::PauseEncode;
            }
        }
        if ui.small_button("Add Multiple...").clicked() {
            action = QueueAction::AddBatch;
        }
        if ui.small_button("Save Queue...").clicked() {
            action = QueueAction::SaveQueue;
        }
        if ui.small_button("Load Queue...").clicked() {
            action = QueueAction::LoadQueue;
        }
        if ui.small_button("Clear Completed").clicked() {
            action = QueueAction::ClearCompleted;
        }
    });
    ui.add_space(4.0);

    if queue.is_empty() {
        card_frame(p).show(ui, |ui| {
            ui.label(
                RichText::new(
                    "Queue is empty. Load a video and click 'Add to Queue', or use 'Add Multiple...' to batch-queue files.",
                )
                .color(p.muted),
            );
        });
        return action;
    }

    let total_count = queue.len();
    let running_count = queue.iter().filter(|v| v.status.running).count();
    let paused_count = queue.iter().filter(|v| v.status.paused).count();
    let complete_count = queue.iter().filter(|v| v.status.complete).count();
    let error_count = queue.iter().filter(|v| v.status.error).count();
    let ready_count = queue
        .iter()
        .filter(|v| {
            !v.status.running
                && !v.status.paused
                && !v.status.complete
                && !v.status.error
                && !v.status.cancelled
        })
        .count();

    ui.horizontal_wrapped(|ui| {
        pill_badge(ui, &format!("Total: {total_count}"), p.text, p.surface);
        pill_badge(ui, &format!("Ready: {ready_count}"), p.text, p.card);
        if running_count > 0 {
            pill_badge(
                ui,
                &format!("Encoding: {running_count}"),
                p.accent,
                p.info_bg,
            );
        }
        if paused_count > 0 {
            pill_badge(
                ui,
                &format!("Paused: {paused_count}"),
                p.warning,
                p.warning_bg,
            );
        }
        if complete_count > 0 {
            pill_badge(
                ui,
                &format!("Complete: {complete_count}"),
                p.success,
                p.success_bg,
            );
        }
        if error_count > 0 {
            pill_badge(
                ui,
                &format!("Errors: {error_count}"),
                p.danger,
                p.danger_bg,
            );
        }
    });
    ui.add_space(4.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, video) in queue.iter().enumerate() {
            let paused_badge_text;
            let (status_label, fg, bg) = if video.status.paused && !video.status.running {
                paused_badge_text = match video.status.saved_progress_pct {
                    Some(pct) => format!("Paused ({pct:.1}%)"),
                    None => "Paused".to_string(),
                };
                (paused_badge_text.as_str(), p.warning, p.warning_bg)
            } else if video.status.running {
                ("Encoding", p.accent, p.info_bg)
            } else if video.status.complete {
                ("Complete", p.success, p.success_bg)
            } else if video.status.error {
                ("Error", p.danger, p.danger_bg)
            } else if video.status.cancelled {
                ("Cancelled", p.warning, p.warning_bg)
            } else {
                ("Ready", p.text, p.card)
            };
            let out_name = video
                .video_settings
                .output_path
                .as_ref()
                .and_then(|path| path.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("output");
            let out_dir = video
                .video_settings
                .output_path
                .as_ref()
                .and_then(|path| path.parent())
                .map(|d| d.display().to_string())
                .unwrap_or_default();
            let src_name = video
                .source
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("source");
            let a_count = video.audio_tracks.iter().filter(|t| t.enabled).count();
            let s_count = video.subtitle_tracks.iter().filter(|t| t.enabled).count();
            let res_str = if video.width() > 0 && video.height() > 0 {
                format!("{}x{}", video.width(), video.height())
            } else {
                String::new()
            };
            let dur_str = if video.duration > 0.0 {
                format_duration_hms(video.duration)
            } else {
                String::new()
            };

            subtle_frame(p).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("#{}", i + 1))
                            .size(12.0)
                            .strong()
                            .color(p.muted),
                    );
                    ui.add_enabled_ui(i > 0, |ui| {
                        if icon_button(
                            ui,
                            Icon::ArrowUp,
                            "Move up",
                            egui::vec2(20.0, 20.0),
                            p.text,
                            p.surface,
                            egui::Stroke::new(1.0_f32, p.border),
                        )
                        .clicked()
                            && i > 0
                        {
                            action = QueueAction::MoveUp(i);
                        }
                    });
                    ui.add_enabled_ui(i + 1 < queue.len(), |ui| {
                        if icon_button(
                            ui,
                            Icon::ArrowDown,
                            "Move down",
                            egui::vec2(20.0, 20.0),
                            p.text,
                            p.surface,
                            egui::Stroke::new(1.0_f32, p.border),
                        )
                        .clicked()
                            && i + 1 < queue.len()
                        {
                            action = QueueAction::MoveDown(i);
                        }
                    });
                    ui.strong(out_name);
                    pill_badge(
                        ui,
                        video.video_settings.video_encoder_settings.name(),
                        p.text,
                        p.card,
                    );
                    pill_badge(ui, status_label, fg, bg);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !video.status.running {
                            if ui.small_button("Remove").clicked() {
                                action = QueueAction::Remove(i);
                            }
                            if video.status.paused && ui.small_button("Resume").clicked() {
                                action = QueueAction::ResumeJob(i);
                            } else if (video.status.error || video.status.cancelled)
                                && ui.small_button("Retry").clicked()
                            {
                                action = QueueAction::Retry(i);
                            }
                            if ui.small_button("Edit").clicked() {
                                action = QueueAction::Reload(i);
                            }
                        }
                        if video.status.complete {
                            if let Some(ref path) = video.video_settings.output_path {
                                if let Some(parent) = path.parent() {
                                    if ui.small_button("Open Folder").clicked() {
                                        action = QueueAction::OpenFolder(parent.to_path_buf());
                                    }
                                }
                                if ui.small_button("Watch").clicked() {
                                    action = QueueAction::WatchOutput(path.clone());
                                }
                            }
                        }
                    });
                });

                ui.add_space(2.0);
                let mut meta_parts = vec![format!("Source: {src_name}")];
                if !res_str.is_empty() {
                    meta_parts.push(res_str);
                }
                if !dur_str.is_empty() {
                    meta_parts.push(dur_str);
                }
                meta_parts.push(format!("Audio: {a_count} | Subtitles: {s_count}"));
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(meta_parts.join("  •  "))
                            .size(11.5)
                            .color(p.muted),
                    );
                    if !out_dir.is_empty() {
                        ui.label(
                            RichText::new(format!("•  Folder: {out_dir}"))
                                .size(11.5)
                                .color(p.muted),
                        )
                        .on_hover_text(
                            video
                                .video_settings
                                .output_path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        );
                    }
                });

                if video.status.error {
                    if let Some(ref err) = video.status.last_error {
                        let concise = if err.chars().count() > 140 {
                            let truncated: String = err.chars().take(137).collect();
                            format!("{truncated}...")
                        } else {
                            err.clone()
                        };
                        ui.add_space(2.0);
                        ui.label(RichText::new(concise).size(11.5).color(p.danger))
                            .on_hover_text(err);
                    }
                }
            });
            ui.add_space(3.0);
        }
    });

    action
}
