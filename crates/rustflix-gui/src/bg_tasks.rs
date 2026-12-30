use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crossbeam_channel::{unbounded, Receiver, Sender};
use rustflix_core::config::{Config, EnvironmentInfo};
use rustflix_core::models::video::{Crop, Video};
use rustflix_core::probe::{
    detect_environment, detect_interlaced, extract_cover_attachment, extract_hdr10plus_metadata,
    extract_subtitle_track, ocr_pgs_subtitle, probe_video, render_preview_rgba_filtered,
    render_thumbnail_rgba, run_auto_crop_fast,
};
use rustflix_core::tools::{
    check_all_tools, install_ffmpeg_suite, install_tool, tools_dir, ToolId,
};

pub enum BgTask {
    DetectEnv(Config),
    ProbeSingle {
        config: Config,
        path: PathBuf,
        work_path: PathBuf,
        use_cuda: bool,
    },
    DetectInterlaced {
        config: Config,
        path: PathBuf,
        video_uuid: String,
    },
    ProbeBatch {
        config: Config,
        paths: Vec<PathBuf>,
        output_dir: Option<PathBuf>,
    },
    AutoCrop {
        config: Config,
        source: PathBuf,
        width: u32,
        height: u32,
        track: usize,
        duration: f64,
        use_cuda: bool,
    },
    RenderPreview {
        config: Config,
        source: PathBuf,
        max_width: u32,
        timestamp: f64,
        track: usize,
        use_cuda: bool,
        filter_chain: Option<String>,
    },
    ExtractCover {
        ffmpeg_exe: String,
        source: PathBuf,
        stream_index: usize,
        work_dir: PathBuf,
        slot_key: String,
        file_name: String,
    },
    ExtractHdr10Plus {
        config: Config,
        source: PathBuf,
        track: usize,
        output_json: PathBuf,
    },
    OcrSubtitle {
        config: Config,
        source: PathBuf,
        track: usize,
        output_srt: PathBuf,
    },
    CheckUpdates {
        current_version: String,
    },
    ExtractSubtitle {
        config: Config,
        source: PathBuf,
        stream_index: usize,
        output_path: PathBuf,
        copy_codec: bool,
    },
    InstallTool {
        tool: ToolId,
        config: Config,
    },
    InstallAllMissing {
        config: Config,
    },
}

pub enum BgResult {
    EnvDetected(EnvironmentInfo),
    VideoProbed {
        video: Box<Video>,
        preview_rgba: Option<(usize, usize, Vec<u8>)>,
    },
    InterlacedDetected {
        video_uuid: String,
        field_order: Option<String>,
    },
    BatchItemProbed {
        video: Box<Video>,
        index: usize,
        total: usize,
        output_dir: Option<PathBuf>,
    },
    BatchFinished {
        added: usize,
        failed: usize,
    },
    AutoCropDone(Option<Crop>),
    PreviewReady {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    CoverExtracted {
        slot_key: String,
        path: PathBuf,
    },
    Hdr10PlusExtracted(PathBuf),
    SubtitleOcrDone(PathBuf),
    UpdateAvailable {
        latest: String,
        url: String,
    },
    SubtitleExtracted(PathBuf),
    ToolInstallLog(String),
    ToolInstallDone {
        ok: bool,
        message: String,
    },
    Error(String),
}

pub struct BgTaskRunner {
    tx: Sender<BgTask>,
    rx: Receiver<BgResult>,
}

impl BgTaskRunner {
    pub fn spawn() -> Self {
        let (tx, task_rx) = unbounded::<BgTask>();
        let (res_tx, rx) = unbounded::<BgResult>();

        let _ = thread::Builder::new()
            .name("rustflix-bg".to_string())
            .spawn(move || {
                let mut pending = VecDeque::new();
                loop {
                    let task = if let Some(t) = pending.pop_front() {
                        t
                    } else if let Ok(t) = task_rx.recv() {
                        t
                    } else {
                        break;
                    };

                    // Coalesce queued RenderPreview tasks so rapid scrubbing renders only the latest frame.
                    let task = if matches!(task, BgTask::RenderPreview { .. }) {
                        let mut latest = task;
                        while let Ok(next) = task_rx.try_recv() {
                            if matches!(next, BgTask::RenderPreview { .. }) {
                                latest = next;
                            } else {
                                pending.push_back(next);
                            }
                        }
                        latest
                    } else {
                        task
                    };

                    handle_task(task, &res_tx);
                }
            });

        Self { tx, rx }
    }

    pub fn send(&self, task: BgTask) -> bool {
        self.tx.send(task).is_ok()
    }

    pub fn try_recv(&self) -> Option<BgResult> {
        self.rx.try_recv().ok()
    }
}

fn handle_task(task: BgTask, res_tx: &Sender<BgResult>) {
    match task {
        BgTask::DetectEnv(config) => {
            let env = detect_environment(&config);
            let _ = res_tx.send(BgResult::EnvDetected(env));
        }
        BgTask::ProbeSingle {
            config,
            path,
            work_path,
            use_cuda,
        } => match probe_video(&config, &path, work_path) {
            Ok(video) => {
                let preview_ts = (video.duration * 0.25).max(0.0);
                let selected_track = video.video_settings.selected_track;
                let preview_rgba = match render_thumbnail_rgba(
                    &config,
                    &path,
                    640,
                    preview_ts,
                    selected_track,
                    use_cuda,
                ) {
                    Ok(img) => Some(img),
                    Err(err) => {
                        let _ = res_tx.send(BgResult::Error(format!("Preview error: {err}")));
                        None
                    }
                };

                let _ = res_tx.send(BgResult::VideoProbed {
                    video: Box::new(video),
                    preview_rgba,
                });
            }
            Err(err) => {
                let _ = res_tx.send(BgResult::Error(err.to_string()));
            }
        },
        BgTask::DetectInterlaced {
            config,
            path,
            video_uuid,
        } => {
            let field_order = detect_interlaced(&config, &path).ok().flatten();
            let _ = res_tx.send(BgResult::InterlacedDetected {
                video_uuid,
                field_order,
            });
        }
        BgTask::ProbeBatch {
            config,
            paths,
            output_dir,
        } => {
            let total = paths.len();
            let added = AtomicUsize::new(0);
            let failed = AtomicUsize::new(0);
            let next_idx = AtomicUsize::new(0);
            let workers = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 6))
                .unwrap_or(4)
                .min(total.max(1));

            std::thread::scope(|s| {
                for _ in 0..workers {
                    let cfg = &config;
                    let paths = &paths;
                    let added = &added;
                    let failed = &failed;
                    let next_idx = &next_idx;
                    let output_dir = &output_dir;
                    s.spawn(move || loop {
                        let i = next_idx.fetch_add(1, Ordering::Relaxed);
                        if i >= total {
                            break;
                        }
                        let work_path = cfg
                            .work_path
                            .join(uuid::Uuid::new_v4().simple().to_string());
                        match probe_video(cfg, &paths[i], work_path) {
                            Ok(video) => {
                                let count = added.fetch_add(1, Ordering::Relaxed) + 1;
                                let _ = res_tx.send(BgResult::BatchItemProbed {
                                    video: Box::new(video),
                                    index: count,
                                    total,
                                    output_dir: output_dir.clone(),
                                });
                            }
                            Err(_) => {
                                failed.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    });
                }
            });

            let _ = res_tx.send(BgResult::BatchFinished {
                added: added.load(Ordering::Relaxed),
                failed: failed.load(Ordering::Relaxed),
            });
        }
        BgTask::AutoCrop {
            config,
            source,
            width,
            height,
            track,
            duration,
            use_cuda,
        } => {
            let timestamps = if duration > 5.0 {
                vec![duration * 0.2, duration * 0.5, duration * 0.8]
            } else {
                vec![0.0]
            };
            let crops: Vec<Crop> = std::thread::scope(|s| {
                let handles: Vec<_> = timestamps
                    .into_iter()
                    .map(|ts| {
                        let cfg = &config;
                        let src = &source;
                        s.spawn(move || {
                            run_auto_crop_fast(cfg, src, width, height, track, ts, use_cuda)
                                .ok()
                                .flatten()
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .filter_map(|h| h.join().ok().flatten())
                    .collect()
            });
            let merged = if crops.is_empty() {
                None
            } else {
                let left = crops.iter().map(|c| c.left).min().unwrap_or(0);
                let top = crops.iter().map(|c| c.top).min().unwrap_or(0);
                let right = crops.iter().map(|c| c.right).min().unwrap_or(0);
                let bottom = crops.iter().map(|c| c.bottom).min().unwrap_or(0);
                Crop::from_margins(width, height, top, right, bottom, left)
            };
            let _ = res_tx.send(BgResult::AutoCropDone(merged));
        }
        BgTask::RenderPreview {
            config,
            source,
            max_width,
            timestamp,
            track,
            use_cuda,
            filter_chain,
        } => {
            let res = if filter_chain.is_some() {
                render_preview_rgba_filtered(
                    &config,
                    &source,
                    max_width,
                    timestamp,
                    track,
                    filter_chain.as_deref(),
                    use_cuda,
                )
            } else {
                render_thumbnail_rgba(&config, &source, max_width, timestamp, track, use_cuda)
            };
            match res {
                Ok((width, height, rgba)) => {
                    let _ = res_tx.send(BgResult::PreviewReady {
                        width,
                        height,
                        rgba,
                    });
                }
                Err(err) => {
                    let _ = res_tx.send(BgResult::Error(format!("Preview error: {err}")));
                }
            }
        }
        BgTask::ExtractCover {
            ffmpeg_exe,
            source,
            stream_index,
            work_dir,
            slot_key,
            file_name,
        } => {
            if let Ok(path) =
                extract_cover_attachment(&ffmpeg_exe, &source, stream_index, &work_dir, &file_name)
            {
                let _ = res_tx.send(BgResult::CoverExtracted { slot_key, path });
            }
        }
        BgTask::ExtractHdr10Plus {
            config,
            source,
            track,
            output_json,
        } => match extract_hdr10plus_metadata(&config, &source, track, &output_json) {
            Ok(path) => {
                let _ = res_tx.send(BgResult::Hdr10PlusExtracted(path));
            }
            Err(err) => {
                let _ = res_tx.send(BgResult::Error(format!("HDR10+ extract failed: {err}")));
            }
        },
        BgTask::OcrSubtitle {
            config,
            source,
            track,
            output_srt,
        } => match ocr_pgs_subtitle(&config, &source, track, &output_srt) {
            Ok(path) => {
                let _ = res_tx.send(BgResult::SubtitleOcrDone(path));
            }
            Err(err) => {
                let _ = res_tx.send(BgResult::Error(format!("PGS OCR failed: {err}")));
            }
        },
        BgTask::CheckUpdates { current_version } => {
            if let Some((latest, url)) = check_github_latest_release(&current_version) {
                let _ = res_tx.send(BgResult::UpdateAvailable { latest, url });
            }
        }
        BgTask::ExtractSubtitle {
            config,
            source,
            stream_index,
            output_path,
            copy_codec,
        } => match extract_subtitle_track(&config, &source, stream_index, &output_path, copy_codec)
        {
            Ok(p) => {
                let _ = res_tx.send(BgResult::SubtitleExtracted(p));
            }
            Err(err) => {
                let _ = res_tx.send(BgResult::Error(format!("Subtitle extract failed: {err}")));
            }
        },
        BgTask::InstallTool { tool, config } => {
            let _ = &config;
            let target = tools_dir();
            let result = match tool {
                ToolId::Ffmpeg | ToolId::Ffprobe => install_ffmpeg_suite(&target, |line| {
                    let _ = res_tx.send(BgResult::ToolInstallLog(line));
                })
                .map(|(ffmpeg_path, _)| format!("FFmpeg suite installed to {}", ffmpeg_path.display())),
                ToolId::Hdr10PlusTool
                | ToolId::NVEncC
                | ToolId::QSVEncC
                | ToolId::VCEEncC
                | ToolId::Gifski => install_tool(tool, &target, |line| {
                    let _ = res_tx.send(BgResult::ToolInstallLog(line));
                })
                .map(|p| format!("{} installed to {}", tool.display_name(), p.display())),
            };
            match result {
                Ok(message) => {
                    let _ = res_tx.send(BgResult::ToolInstallDone { ok: true, message });
                }
                Err(message) => {
                    let _ = res_tx.send(BgResult::ToolInstallDone { ok: false, message });
                }
            }
        }
        BgTask::InstallAllMissing { config } => {
            let statuses = check_all_tools(&config);
            let target = tools_dir();
            let need_ffmpeg = statuses
                .iter()
                .any(|s| matches!(s.id, ToolId::Ffmpeg | ToolId::Ffprobe) && !s.installed);
            let missing_others: Vec<ToolId> = statuses
                .iter()
                .filter(|s| !matches!(s.id, ToolId::Ffmpeg | ToolId::Ffprobe) && !s.installed)
                .map(|s| s.id)
                .collect();

            if !need_ffmpeg && missing_others.is_empty() {
                let _ = res_tx.send(BgResult::ToolInstallDone {
                    ok: true,
                    message: "All tools are already installed.".to_string(),
                });
                return;
            }

            let mut errors = Vec::new();
            let mut installed = Vec::new();

            if need_ffmpeg {
                match install_ffmpeg_suite(&target, |line| {
                    let _ = res_tx.send(BgResult::ToolInstallLog(line));
                }) {
                    Ok(_) => installed.push("FFmpeg Suite".to_string()),
                    Err(e) => errors.push(format!("FFmpeg Suite: {e}")),
                }
            }
            for tool_id in missing_others {
                match install_tool(tool_id, &target, |line| {
                    let _ = res_tx.send(BgResult::ToolInstallLog(line));
                }) {
                    Ok(_) => installed.push(tool_id.display_name().to_string()),
                    Err(e) => errors.push(format!("{}: {e}", tool_id.display_name())),
                }
            }

            if errors.is_empty() {
                let _ = res_tx.send(BgResult::ToolInstallDone {
                    ok: true,
                    message: format!("Installed: {}", installed.join(", ")),
                });
            } else {
                let _ = res_tx.send(BgResult::ToolInstallDone {
                    ok: false,
                    message: errors.join(" | "),
                });
            }
        }
    }
}

fn check_github_latest_release(_current_version: &str) -> Option<(String, String)> {
    // RustFlix does not yet have a dedicated GitHub releases repository.
    // Avoid querying cdgriffith/FastFlix, which reports false update alerts.
    None
}
