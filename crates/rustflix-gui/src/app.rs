use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;
use rustflix_core::config::{Config, EnvironmentInfo};
use rustflix_core::encoders::{
    build_commands, descriptor_for, validate_encode_request_with_config,
};
use rustflix_core::models::encoders::EncoderSettings;
use rustflix_core::models::history::{load_history, save_history, HistoryEntry};
use rustflix_core::models::profiles::{apply_audio_filters, apply_subtitle_profile};
use rustflix_core::models::tracks::{AttachmentTrack, SubtitleKind, SubtitleTrack};
use rustflix_core::models::video::{CommandSpec, Crop, Video};
use rustflix_core::naming::{resolve_pre_encode_variables, truncate_filename};
use rustflix_core::platform::{
    allow_sleep_mode, execute_power_action, play_completion_sound, prevent_sleep_mode,
    ProcessPriority, SystemPowerAction,
};
use rustflix_core::post_encode::{post_encode_process, record_failed_encode};
use rustflix_core::queue::{load_queue, save_queue};
use rustflix_core::runner::{
    EncodingWorker, ExecuteRequest, ProgressMetrics, WorkerCommand, WorkerEvent,
};
use rustflix_core::time::{number_to_time, time_to_number};
use rustflix_core::tools::{check_all_tools, tools_dir, ToolStatus};
use uuid::Uuid;

use crate::bg_tasks::{BgResult, BgTask, BgTaskRunner};
use crate::dialogs::audio_conversion::{
    show_audio_conversion_dialog, AudioConversionAction, AudioConversionTarget,
};
use crate::dialogs::audio_select::{show_audio_select_dialog, AudioSelectState};
use crate::dialogs::concat::{show_concat_dialog, ConcatAction};
use crate::dialogs::crop_editor::show_crop_editor;
use crate::dialogs::disposition::{
    show_disposition_dialog, DispositionAction, DispositionTarget,
};
use crate::dialogs::history::{show_history_dialog, HistoryAction};
use crate::dialogs::large_preview::{
    show_large_preview_dialog, LargePreviewAction, LargePreviewState,
};
use crate::dialogs::logs_window::{show_logs_window, LogsWindowState};
use crate::dialogs::modals::{
    format_delete_incomplete_message, show_about_modal, show_changes_modal, show_confirm_modal,
    ConfirmResult,
};
use crate::dialogs::multiple_files::{
    show_multiple_files_dialog, BatchFileEntry, MultipleFilesAction,
};
use crate::dialogs::profiles::show_profiles_dialog;
use crate::dialogs::settings::{show_settings_dialog, SettingsAction};
use crate::dialogs::tools_dialog::{show_tools_dialog, ToolsDialogAction};
use crate::panels::advanced_panel::show_advanced_panel;
use crate::panels::quality_panel::{show_quality_panel_ext, QualityPanelAction};
use crate::panels::status_and_queue::{
    show_debug_panel, show_queue_panel, show_raw_commands, show_source_details, show_status_panel,
    AfterDoneAction, QueueAction, StatusPanelAction,
};
use crate::panels::top_workspace::{
    compose_output_path, show_top_workspace, TopOptionsTab, TopWorkspaceAction,
};
use crate::panels::tracks_panel::{
    show_audio_panel, show_cover_panel_with_thumbs, show_data_panel, show_subtitle_panel_with_ocr,
    TracksAction,
};
use crate::theme::{apply_theme, install_cjk_fallback_fonts, Palette};
use crate::ui_helpers::tab_button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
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
    Debug,
}

pub struct RustFlixApp {
    config: Config,
    env: EnvironmentInfo,
    current_video: Option<Video>,
    draft_encoder: EncoderSettings,
    queue: Vec<Video>,
    history: Vec<HistoryEntry>,
    worker: EncodingWorker,
    bg: BgTaskRunner,
    active_video_uuids: Vec<String>,
    queue_paused: bool,
    encode_paused: bool,
    after_done: AfterDoneAction,
    completed_this_session: bool,
    pending_power_action: Option<(SystemPowerAction, Instant)>,
    error_modal_message: Option<String>,
    complete_modal_message: Option<String>,
    update_available: Option<(String, String)>,
    cover_thumbs: HashMap<String, egui::TextureHandle>,
    active_tab: ActiveTab,
    top_options_tab: TopOptionsTab,
    priority: ProcessPriority,
    ignore_errors: bool,
    hide_nal: bool,
    logs: Vec<String>,
    progress: ProgressMetrics,
    commands_preview: Vec<CommandSpec>,
    last_error: Option<String>,
    status_message: String,
    bg_busy: bool,
    start_time_input: String,
    end_time_input: String,
    output_dir_input: String,
    output_stem_input: String,
    output_ext: String,
    filename_truncated: bool,
    crop_top: u32,
    crop_right: u32,
    crop_bottom: u32,
    crop_left: u32,
    res_custom_input: String,
    preview_timestamp: f64,
    preview_texture: Option<egui::TextureHandle>,
    settings_open: bool,
    tools_dialog_open: bool,
    tool_statuses: Vec<ToolStatus>,
    tool_install_busy: bool,
    tool_install_logs: Vec<String>,
    tool_install_error: Option<String>,
    profiles_open: bool,
    history_open: bool,
    crop_editor_open: bool,
    about_open: bool,
    changes_open: bool,
    logs_window: LogsWindowState,
    audio_select: AudioSelectState,
    multiple_files_open: bool,
    batch_files: Vec<BatchFileEntry>,
    batch_output_dir: String,
    stay_on_top: bool,
    applied_theme: Option<rustflix_core::Theme>,
    large_preview: LargePreviewState,
    concat_open: bool,
    concat_files: Vec<PathBuf>,
    concat_error: Option<String>,
    disposition_target: Option<DispositionTarget>,
    audio_conv_target: Option<AudioConversionTarget>,
    new_profile_name: String,
    pending_overwrite_convert: bool,
    pending_overwrite_start_after: bool,
    pending_delete_incomplete: Option<PathBuf>,
}

impl RustFlixApp {
    pub fn new(cc: &eframe::CreationContext<'_>, portable_mode: bool) -> Self {
        let config = Config::load(portable_mode).unwrap_or_default();
        install_cjk_fallback_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, config.theme);
        let applied_theme = Some(config.theme);
        let (queue, _skipped) = load_queue(&config.queue_file()).unwrap_or_default();
        let history = load_history(&config.history_file()).unwrap_or_default();
        let worker = EncodingWorker::spawn(config.logs_dir());
        let bg = BgTaskRunner::spawn();
        let tool_statuses = check_all_tools(&config);
        let _ = bg.send(BgTask::DetectEnv(config.clone()));
        if config.check_updates_on_startup {
            let _ = bg.send(BgTask::CheckUpdates {
                current_version: env!("CARGO_PKG_VERSION").to_string(),
            });
        }

        let draft_encoder = config
            .last_encoder
            .as_deref()
            .and_then(|name| {
                config
                    .saved_encoder_settings
                    .get(name)
                    .cloned()
                    .or_else(|| EncoderSettings::default_for_name(name))
            })
            .unwrap_or_default();

        Self {
            config,
            env: EnvironmentInfo::default(),
            current_video: None,
            draft_encoder,
            queue,
            history,
            worker,
            bg,
            active_video_uuids: Vec::new(),
            queue_paused: false,
            encode_paused: false,
            after_done: AfterDoneAction::None,
            completed_this_session: false,
            pending_power_action: None,
            error_modal_message: None,
            complete_modal_message: None,
            update_available: None,
            cover_thumbs: HashMap::new(),
            active_tab: ActiveTab::Quality,
            top_options_tab: TopOptionsTab::Size,
            priority: ProcessPriority::Normal,
            ignore_errors: false,
            hide_nal: true,
            logs: Vec::new(),
            progress: ProgressMetrics::default(),
            commands_preview: Vec::new(),
            last_error: None,
            status_message: "Detecting FFmpeg environment...".to_string(),
            bg_busy: true,
            start_time_input: "0:00:00".to_string(),
            end_time_input: "0:00:00".to_string(),
            output_dir_input: String::new(),
            output_stem_input: String::new(),
            output_ext: ".mkv".to_string(),
            filename_truncated: false,
            crop_top: 0,
            crop_right: 0,
            crop_bottom: 0,
            crop_left: 0,
            res_custom_input: String::new(),
            preview_timestamp: 0.0,
            preview_texture: None,
            settings_open: false,
            tools_dialog_open: false,
            tool_statuses,
            tool_install_busy: false,
            tool_install_logs: Vec::new(),
            tool_install_error: None,
            profiles_open: false,
            history_open: false,
            crop_editor_open: false,
            about_open: false,
            changes_open: false,
            logs_window: LogsWindowState::default(),
            audio_select: AudioSelectState::new(),
            multiple_files_open: false,
            batch_files: Vec::new(),
            batch_output_dir: String::new(),
            stay_on_top: false,
            applied_theme,
            large_preview: LargePreviewState::default(),
            concat_open: false,
            concat_files: Vec::new(),
            concat_error: None,
            disposition_target: None,
            audio_conv_target: None,
            new_profile_name: String::new(),
            pending_overwrite_convert: false,
            pending_overwrite_start_after: false,
            pending_delete_incomplete: None,
        }
    }

    fn is_encoding(&self) -> bool {
        !self.active_video_uuids.is_empty()
    }

    fn refresh_tools_and_env(&mut self) {
        self.config.apply_env_overrides();
        let _ = self.config.save();
        self.tool_statuses = check_all_tools(&self.config);
        self.bg_busy = true;
        self.status_message = "Re-detecting FFmpeg...".to_string();
        self.bg.send(BgTask::DetectEnv(self.config.clone()));
    }

    fn request_open_source(&mut self, path: PathBuf) {
        if !self.env.ffmpeg_found || !self.env.ffprobe_found {
            let msg = "FFmpeg and FFprobe are required to probe this video and generate its preview. Click 'Install FFmpeg & Tools' to install them automatically.".to_string();
            self.last_error = Some(msg.clone());
            self.status_message = msg;
            self.tool_statuses = check_all_tools(&self.config);
            self.tools_dialog_open = true;
            return;
        }
        let work_path = self
            .config
            .work_path
            .join(Uuid::new_v4().simple().to_string());
        self.bg_busy = true;
        self.status_message = format!("Probing {}...", path.display());
        self.bg.send(BgTask::ProbeSingle {
            config: self.config.clone(),
            path,
            work_path,
            use_cuda: self.env.has_cuda(),
        });
    }

    fn request_open_batch(&mut self, paths: Vec<PathBuf>, output_dir: Option<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if !self.env.ffmpeg_found || !self.env.ffprobe_found {
            let msg = "FFmpeg and FFprobe are required to probe videos in batch. Click 'Install FFmpeg & Tools' to install them automatically.".to_string();
            self.last_error = Some(msg.clone());
            self.status_message = msg;
            self.tool_statuses = check_all_tools(&self.config);
            self.tools_dialog_open = true;
            return;
        }
        self.bg_busy = true;
        self.status_message = format!("Loading {} files...", paths.len());
        self.bg.send(BgTask::ProbeBatch {
            config: self.config.clone(),
            paths,
            output_dir,
        });
    }

    fn apply_loaded_video(
        &mut self,
        ctx: &egui::Context,
        mut video: Video,
        preview_rgba: Option<(usize, usize, Vec<u8>)>,
    ) {
        video.video_settings.video_encoder_settings = self.draft_encoder.clone();
        let default_dir = self
            .config
            .output_directory
            .clone()
            .or_else(|| video.source.parent().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        let dir_str = default_dir.to_string_lossy().to_string();
        let stem = resolve_pre_encode_variables(
            &self.config.output_name_format,
            &video.source,
            Some(&video),
            Some(&video.video_settings.video_encoder_settings),
            &self.config.selected_profile,
        );
        let (safe_stem, truncated) = truncate_filename(&stem, &dir_str, &self.output_ext);
        self.output_dir_input = dir_str;
        self.output_stem_input = safe_stem;
        self.filename_truncated = truncated;

        video.video_settings.output_path = compose_output_path(
            &self.output_dir_input,
            &self.output_stem_input,
            &self.output_ext,
        );
        self.start_time_input = number_to_time(0.0);
        self.end_time_input = number_to_time(video.duration);
        self.preview_timestamp = (video.duration * 0.25).max(0.0);
        self.crop_top = 0;
        self.crop_right = 0;
        self.crop_bottom = 0;
        self.crop_left = 0;
        self.res_custom_input.clear();
        self.last_error = None;
        self.status_message = format!("Loaded {}", video.source.display());

        if let Some((w, h, rgba)) = preview_rgba {
            let color_img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            self.preview_texture =
                Some(ctx.load_texture("preview_tex", color_img, egui::TextureOptions::LINEAR));
        } else {
            self.preview_texture = None;
        }

        let video_uuid = video.uuid.clone();
        let source_path = video.source.clone();
        let work_path = video.work_path.clone();
        let attachment_streams = video.streams.attachment.clone();
        self.cover_thumbs.clear();
        self.current_video = Some(video);
        self.rebuild_commands();

        if !self.config.disable_deinterlace_check {
            self.bg.send(BgTask::DetectInterlaced {
                config: self.config.clone(),
                path: source_path.clone(),
                video_uuid,
            });
        }
        if !self.config.disable_cover_extraction {
            let ffmpeg_exe = self.config.ffmpeg_executable();
            for s in &attachment_streams {
                let idx = match s.get("index").and_then(serde_json::Value::as_u64) {
                    Some(i) => i as usize,
                    None => continue,
                };
                let fname = s
                    .get("tags")
                    .and_then(|t| t.get("filename"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let mime = s
                    .get("tags")
                    .and_then(|t| t.get("mimetype"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let lower = fname.to_lowercase();
                let is_img = mime.starts_with("image/")
                    || lower.ends_with(".jpg")
                    || lower.ends_with(".jpeg")
                    || lower.ends_with(".png");
                if !is_img {
                    continue;
                }
                let slot_key = if lower.contains("small_cover_land") {
                    "small_cover_land"
                } else if lower.contains("cover_land") {
                    "cover_land"
                } else if lower.contains("small_cover") {
                    "small_cover"
                } else {
                    "cover"
                };
                let out_name = if fname.is_empty() {
                    format!("{slot_key}.jpg")
                } else {
                    fname.to_string()
                };
                self.bg.send(BgTask::ExtractCover {
                    ffmpeg_exe: ffmpeg_exe.clone(),
                    source: source_path.clone(),
                    stream_index: idx,
                    work_dir: work_path.clone(),
                    slot_key: slot_key.to_string(),
                    file_name: out_name,
                });
            }
        }
        if self.config.auto_crop {
            self.trigger_auto_crop();
        }
    }

    fn trigger_auto_crop(&mut self) {
        let Some(ref v) = self.current_video else {
            return;
        };
        self.bg_busy = true;
        self.status_message = "Running auto-crop...".to_string();
        self.bg.send(BgTask::AutoCrop {
            config: self.config.clone(),
            source: v.source.clone(),
            width: v.width(),
            height: v.height(),
            track: v.video_settings.selected_track,
            duration: v.duration,
            use_cuda: self.env.has_cuda(),
        });
    }

    fn open_large_preview(&mut self) {
        let (rotate, h_flip, v_flip) = self
            .current_video
            .as_ref()
            .map(|v| {
                (
                    v.video_settings.rotate,
                    v.video_settings.horizontal_flip,
                    v.video_settings.vertical_flip,
                )
            })
            .unwrap_or((0, false, false));
        self.large_preview = LargePreviewState {
            open: true,
            preview_mode: false,
            crop_top: self.crop_top,
            crop_right: self.crop_right,
            crop_bottom: self.crop_bottom,
            crop_left: self.crop_left,
            rotate,
            h_flip,
            v_flip,
            dragging_edge: None,
        };
    }

    fn build_preview_filter_chain(&self) -> Option<String> {
        let v = self.current_video.as_ref()?;
        let mut filters: Vec<String> = Vec::new();
        if self.crop_top > 0 || self.crop_right > 0 || self.crop_bottom > 0 || self.crop_left > 0 {
            if let Some(c) = Crop::from_margins(
                v.width(),
                v.height(),
                self.crop_top,
                self.crop_right,
                self.crop_bottom,
                self.crop_left,
            ) {
                filters.push(format!("crop={}:{}:{}:{}", c.width, c.height, c.left, c.top));
            }
        }
        match v.video_settings.rotate {
            1 => filters.push("transpose=1".to_string()),
            2 => filters.push("transpose=2,transpose=2".to_string()),
            3 => filters.push("transpose=2".to_string()),
            _ => {}
        }
        if v.video_settings.horizontal_flip {
            filters.push("hflip".to_string());
        }
        if v.video_settings.vertical_flip {
            filters.push("vflip".to_string());
        }
        let mut eq_parts = Vec::new();
        if let Some(ref b) = v.video_settings.brightness {
            eq_parts.push(format!("brightness={b}"));
        }
        if let Some(ref c) = v.video_settings.contrast {
            eq_parts.push(format!("contrast={c}"));
        }
        if let Some(ref s) = v.video_settings.saturation {
            eq_parts.push(format!("saturation={s}"));
        }
        if let Some(ref g) = v.video_settings.gamma {
            eq_parts.push(format!("gamma={g}"));
        }
        if !eq_parts.is_empty() {
            filters.push(format!("eq={}", eq_parts.join(":")));
        }
        if filters.is_empty() {
            None
        } else {
            Some(filters.join(","))
        }
    }

    fn trigger_preview_refresh(&mut self) {
        let Some(ref v) = self.current_video else {
            return;
        };
        let max_width = if self.large_preview.open { 1280 } else { 640 };
        let filter_chain = self.build_preview_filter_chain();
        self.bg_busy = true;
        self.status_message = "Rendering preview...".to_string();
        self.bg.send(BgTask::RenderPreview {
            config: self.config.clone(),
            source: v.source.clone(),
            max_width,
            timestamp: self.preview_timestamp,
            track: v.video_settings.selected_track,
            use_cuda: self.env.has_cuda(),
            filter_chain,
        });
    }

    fn apply_profile(&mut self, name: &str) {
        let Some(prof) = self.config.profiles.get(name).cloned() else {
            return;
        };
        self.config.selected_profile = name.to_string();
        if let Some(enc) = prof.encoder_settings.clone() {
            self.draft_encoder = enc.clone();
            if let Some(ref mut v) = self.current_video {
                v.video_settings.video_encoder_settings = enc;
            }
            if let Some(desc) = descriptor_for(&prof.encoder) {
                if !desc.video_extensions.contains(&self.output_ext.as_str()) {
                    if let Some(&first) = desc.video_extensions.first() {
                        self.output_ext = first.to_string();
                    }
                }
            }
        } else {
            self.apply_encoder_selection(&prof.encoder);
        }
        if !prof.output_type.trim().is_empty() {
            self.output_ext = prof.output_type.clone();
        }
        self.res_custom_input = prof.resolution_custom.clone().unwrap_or_default();

        if let Some(ref mut v) = self.current_video {
            let vs = &mut v.video_settings;
            vs.fast_seek = prof.fast_seek;
            vs.rotate = prof.rotate;
            vs.vertical_flip = prof.vertical_flip;
            vs.horizontal_flip = prof.horizontal_flip;
            vs.copy_chapters = prof.copy_chapters;
            vs.remove_metadata = prof.remove_metadata;
            vs.remove_hdr = prof.remove_hdr;
            vs.resolution_method = prof.resolution_method;
            vs.resolution_custom = prof.resolution_custom.clone();

            let adv = &prof.advanced_options;
            vs.video_speed = adv.video_speed;
            vs.reverse_video = adv.reverse_video;
            vs.deblock = adv.deblock.clone();
            vs.deblock_size = adv.deblock_size;
            vs.tone_map = adv.tone_map.clone();
            vs.vsync = adv.vsync.clone();
            vs.brightness = adv.brightness.clone();
            vs.saturation = adv.saturation.clone();
            vs.contrast = adv.contrast.clone();
            vs.gamma = adv.gamma.clone();
            vs.hue = adv.hue.clone();
            vs.sharpen = adv.sharpen.clone();
            vs.faststart = adv.faststart;
            vs.strict_interleave = adv.strict_interleave;
            vs.deinterlace = adv.deinterlace;
            vs.gop_length = adv.gop_length;
            vs.maxrate = adv.maxrate;
            vs.bufsize = adv.bufsize;
            vs.source_fps = adv.source_fps.clone();
            vs.output_fps = adv.output_fps.clone();
            vs.color_space = adv.color_space.clone();
            vs.color_transfer = adv.color_transfer.clone();
            vs.color_primaries = adv.color_primaries.clone();
            vs.denoise = adv.denoise.clone();
            vs.vibrance = adv.vibrance.clone();
            vs.color_temperature = adv.color_temperature.clone();
            vs.curves_preset = adv.curves_preset.clone();
            vs.colorbalance = adv.colorbalance.clone();
            vs.unsharp = adv.unsharp.clone();
            vs.deflicker = adv.deflicker.clone();
            vs.pad_aspect = adv.pad_aspect.clone();
            vs.pad_color = adv.pad_color.clone();
            vs.lut3d_path = adv.lut3d_path.clone();

            if !prof.audio_filters.is_empty() {
                let matched = apply_audio_filters(&prof.audio_filters, &v.streams.audio);
                for track in &mut v.audio_tracks {
                    track.enabled = false;
                }
                for (stream, rule) in matched {
                    let idx = stream
                        .get("index")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0) as usize;
                    if let Some(track) = v.audio_tracks.iter_mut().find(|t| t.index == idx) {
                        track.enabled = true;
                        if let Some(ref conv) = rule.conversion {
                            track.conversion_codec = if conv == "copy" {
                                String::new()
                            } else {
                                conv.clone()
                            };
                        }
                        if rule.conversion_profile.is_some() {
                            track.conversion_profile = rule.conversion_profile.clone();
                        }
                        if rule.bitrate.is_some() {
                            track.conversion_bitrate = rule.bitrate.clone();
                        }
                        if rule.downmix.is_some() {
                            track.downmix = rule.downmix.clone();
                        }
                    }
                }
            }

            apply_subtitle_profile(&prof, &mut v.subtitle_tracks);

            if let Some(dp) = prof.data_passthrough {
                v.video_settings.copy_data = dp;
                for dt in &mut v.data_tracks {
                    dt.enabled = dp;
                }
            }
        }

        if prof.auto_crop && self.current_video.is_some() {
            self.trigger_auto_crop();
        }
        self.status_message = format!("Applied profile '{name}'");
    }

    fn apply_encoder_selection(&mut self, name: &str) {
        let Some(new_settings) = self
            .config
            .saved_encoder_settings
            .get(name)
            .cloned()
            .or_else(|| EncoderSettings::default_for_name(name))
        else {
            return;
        };
        self.draft_encoder = new_settings.clone();
        if let Some(ref mut v) = self.current_video {
            v.video_settings.video_encoder_settings = new_settings;
        }
        self.config.last_encoder = Some(name.to_string());
        let _ = self.config.save();
        if let Some(desc) = descriptor_for(name) {
            if !desc.video_extensions.contains(&self.output_ext.as_str()) {
                if let Some(&first) = desc.video_extensions.first() {
                    self.output_ext = first.to_string();
                }
            }
        }
    }

    fn rebuild_commands(&mut self) {
        let Some(ref mut video) = self.current_video else {
            self.commands_preview.clear();
            return;
        };

        if let Ok(st) = time_to_number(&self.start_time_input) {
            video.video_settings.start_time = st;
        }
        if let Ok(et) = time_to_number(&self.end_time_input) {
            video.video_settings.end_time = et;
        }
        let (safe_stem, truncated) = truncate_filename(
            &self.output_stem_input,
            &self.output_dir_input,
            &self.output_ext,
        );
        self.filename_truncated = truncated;
        video.video_settings.output_path =
            compose_output_path(&self.output_dir_input, &safe_stem, &self.output_ext);

        if self.crop_top > 0 || self.crop_right > 0 || self.crop_bottom > 0 || self.crop_left > 0 {
            video.video_settings.crop = Crop::from_margins(
                video.width(),
                video.height(),
                self.crop_top,
                self.crop_right,
                self.crop_bottom,
                self.crop_left,
            );
        } else {
            video.video_settings.crop = None;
        }

        video.video_settings.resolution_custom = if self.res_custom_input.trim().is_empty() {
            None
        } else {
            Some(self.res_custom_input.trim().to_string())
        };

        match build_commands(video, &self.config, self.env.opencl_support) {
            Ok(cmds) => {
                video.video_settings.conversion_commands = cmds.clone();
                self.commands_preview = cmds;
                self.last_error = None;
            }
            Err(err) => {
                self.commands_preview.clear();
                self.last_error = Some(err.to_string());
            }
        }
    }

    fn add_current_to_queue(&mut self, check_overwrite: bool) -> bool {
        self.rebuild_commands();
        let Some(video) = self.current_video.clone() else {
            self.last_error = Some("No video loaded".to_string());
            return false;
        };
        if let Err(err) = validate_encode_request_with_config(&video, &self.config) {
            let msg = err.to_string();
            self.last_error = Some(msg.clone());
            self.status_message = format!("Validation error: {msg}");
            if self.config.show_error_message {
                self.error_modal_message = Some(msg);
            }
            return false;
        }
        if check_overwrite {
            if let Some(ref out) = video.video_settings.output_path {
                if out.exists() && out.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                    self.pending_overwrite_convert = true;
                    return false;
                }
            }
        }

        self.queue.push(video);
        let _ = save_queue(
            &self.queue,
            &self.config.queue_file(),
            Some(&self.config.work_path),
        );
        if !self.config.keep_source_after_encode {
            self.current_video = None;
            self.commands_preview.clear();
            self.cover_thumbs.clear();
        } else if let Some(ref mut v) = self.current_video {
            v.refresh_identity(
                self.config
                    .work_path
                    .join(Uuid::new_v4().simple().to_string()),
            );
        }
        if !self.config.sticky_tabs {
            self.active_tab = ActiveTab::Queue;
        }
        self.status_message = "Added video to queue".to_string();
        true
    }

    fn start_next_in_queue(&mut self) {
        if self.queue_paused {
            return;
        }
        let max_jobs = self.config.max_concurrent_jobs.clamp(1, 4);
        self.worker.send(WorkerCommand::SetConcurrency(max_jobs));
        self.worker.send(WorkerCommand::SetPriority(self.priority));

        while self.active_video_uuids.len() < max_jobs {
            let next_idx = self
                .queue
                .iter()
                .position(|v| v.status.ready() && !self.active_video_uuids.contains(&v.uuid));
            let Some(idx) = next_idx else {
                break;
            };
            let video = &mut self.queue[idx];
            let cmd_idx = video.status.current_command;
            let Some(cmd) = video
                .video_settings
                .conversion_commands
                .get(cmd_idx)
                .cloned()
            else {
                video.status.error = true;
                video.status.last_error =
                    Some("No conversion command generated for this item.".to_string());
                continue;
            };
            video.status.running = true;
            if cmd_idx == 0 {
                video.status.encode_started_at = Some(chrono::Utc::now());
            }
            let log_name = if !video.video_settings.video_title.is_empty() {
                video.video_settings.video_title.clone()
            } else {
                "encode".to_string()
            };
            let uuid = video.uuid.clone();
            let req = ExecuteRequest {
                video_uuid: uuid.clone(),
                command: cmd,
                work_dir: video.work_path.clone(),
                log_name,
                total_duration_secs: video.trim_duration(),
            };
            self.active_video_uuids.push(uuid);
            self.worker.send(WorkerCommand::Execute(req));
            self.encode_paused = false;
            prevent_sleep_mode();
            if !self.config.sticky_tabs {
                self.active_tab = ActiveTab::Status;
            }
            self.status_message = if self.active_video_uuids.len() > 1 {
                format!("Encoding {} jobs in parallel...", self.active_video_uuids.len())
            } else {
                "Encoding...".to_string()
            };
        }

        if self.active_video_uuids.is_empty() {
            allow_sleep_mode();
            self.status_message = "All conversions complete".to_string();
            if self.completed_this_session {
                self.completed_this_session = false;
                if self.config.play_complete_sound {
                    play_completion_sound();
                }
                if self.config.show_complete_message {
                    self.complete_modal_message =
                        Some("All queued conversions have finished.".to_string());
                }
                let power = match self.after_done {
                    AfterDoneAction::None => None,
                    AfterDoneAction::Shutdown => Some(SystemPowerAction::Shutdown),
                    AfterDoneAction::Restart => Some(SystemPowerAction::Restart),
                    AfterDoneAction::Hibernate => Some(SystemPowerAction::Hibernate),
                };
                if let Some(act) = power {
                    self.pending_power_action = Some((act, Instant::now() + Duration::from_secs(15)));
                }
            }
        }
    }

    fn poll_bg(&mut self, ctx: &egui::Context) {
        while let Some(res) = self.bg.try_recv() {
            ctx.request_repaint();
            match res {
                BgResult::EnvDetected(env) => {
                    self.bg_busy = false;
                    if env.has_cuda() && self.config.prefer_cuda_pipeline.is_none() {
                        self.config.prefer_cuda_pipeline = Some(true);
                    }
                    self.status_message = if env.ffmpeg_found && env.ffprobe_found {
                        format!("FFmpeg {} ready", env.ffmpeg_version)
                    } else if env.ffmpeg_found {
                        "FFprobe not found — install dependencies from Tools".to_string()
                    } else {
                        "FFmpeg not found — click 'Install FFmpeg & Tools'".to_string()
                    };
                    self.env = env;
                    self.tool_statuses = check_all_tools(&self.config);
                }
                BgResult::VideoProbed {
                    video,
                    preview_rgba,
                } => {
                    self.bg_busy = false;
                    self.apply_loaded_video(ctx, *video, preview_rgba);
                }
                BgResult::InterlacedDetected {
                    video_uuid,
                    field_order,
                } => {
                    if let Some(order) = field_order {
                        if let Some(ref mut v) = self.current_video {
                            if v.uuid == video_uuid {
                                v.interlaced = Some(order);
                                v.video_settings.deinterlace = true;
                                self.rebuild_commands();
                            }
                        }
                    }
                }
                BgResult::BatchItemProbed {
                    mut video,
                    index,
                    total,
                    output_dir,
                } => {
                    video.video_settings.video_encoder_settings = self.draft_encoder.clone();
                    let dir = output_dir
                        .or_else(|| self.config.output_directory.clone())
                        .or_else(|| video.source.parent().map(PathBuf::from))
                        .unwrap_or_else(|| PathBuf::from("."));
                    let stem = resolve_pre_encode_variables(
                        &self.config.output_name_format,
                        &video.source,
                        Some(&video),
                        Some(&video.video_settings.video_encoder_settings),
                        &self.config.selected_profile,
                    );
                    video.video_settings.output_path =
                        Some(dir.join(format!("{stem}{}", self.output_ext)));
                    if let Ok(cmds) = build_commands(&video, &self.config, self.env.opencl_support)
                    {
                        video.video_settings.conversion_commands = cmds;
                    }
                    self.queue.push(*video);
                    self.status_message = format!("Loaded batch item {index}/{total}");
                }
                BgResult::BatchFinished { added, failed } => {
                    self.bg_busy = false;
                    let _ = save_queue(
                        &self.queue,
                        &self.config.queue_file(),
                        Some(&self.config.work_path),
                    );
                    self.active_tab = ActiveTab::Queue;
                    self.status_message = format!("Batch complete: {added} added, {failed} failed");
                }
                BgResult::AutoCropDone(crop_opt) => {
                    self.bg_busy = false;
                    if let Some(c) = crop_opt {
                        self.crop_top = c.top;
                        self.crop_right = c.right;
                        self.crop_bottom = c.bottom;
                        self.crop_left = c.left;
                        self.rebuild_commands();
                        self.status_message =
                            format!("Auto-crop detected: {}x{}", c.width, c.height);
                    } else {
                        self.status_message = "Auto-crop found no black borders".to_string();
                    }
                }
                BgResult::PreviewReady {
                    width,
                    height,
                    rgba,
                } => {
                    self.bg_busy = false;
                    let img = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                    self.preview_texture =
                        Some(ctx.load_texture("preview_tex", img, egui::TextureOptions::LINEAR));
                    self.status_message = "Preview updated".to_string();
                }
                BgResult::SubtitleExtracted(path) => {
                    self.bg_busy = false;
                    self.status_message = format!("Subtitle extracted to {}", path.display());
                    let _ = open::that(path);
                }
                BgResult::CoverExtracted { slot_key, path } => {
                    if let Ok(img) = image::open(&path) {
                        let rgba = img.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                        let tex = ctx.load_texture(
                            format!("cover_tex_{slot_key}"),
                            color_img,
                            egui::TextureOptions::LINEAR,
                        );
                        self.cover_thumbs.insert(slot_key.clone(), tex);
                    }
                    if let Some(ref mut v) = self.current_video {
                        if let Some(existing) = v
                            .attachment_tracks
                            .iter_mut()
                            .find(|a| a.filename.as_deref() == Some(slot_key.as_str()))
                        {
                            existing.file_path = Some(path);
                        } else {
                            let next_outdex = v.attachment_tracks.len();
                            v.attachment_tracks.push(AttachmentTrack {
                                outdex: next_outdex,
                                attachment_type: "cover".to_string(),
                                file_path: Some(path),
                                filename: Some(slot_key),
                                ..AttachmentTrack::default()
                            });
                        }
                        self.rebuild_commands();
                    }
                }
                BgResult::Hdr10PlusExtracted(path) => {
                    self.bg_busy = false;
                    self.status_message =
                        format!("HDR10+ metadata extracted to {}", path.display());
                    if let Some(ref mut v) = self.current_video {
                        if let EncoderSettings::X265(ref mut s) =
                            v.video_settings.video_encoder_settings
                        {
                            s.hdr10plus_metadata = path.to_string_lossy().to_string();
                        }
                        self.rebuild_commands();
                    }
                }
                BgResult::SubtitleOcrDone(path) => {
                    self.bg_busy = false;
                    self.status_message = format!("PGS OCR complete: {}", path.display());
                    if let Some(ref mut v) = self.current_video {
                        let next_outdex = 1 + v.audio_tracks.len() + v.subtitle_tracks.len();
                        let name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("ocr.srt")
                            .to_string();
                        v.subtitle_tracks.push(SubtitleTrack {
                            index: 0,
                            outdex: next_outdex,
                            enabled: true,
                            external: true,
                            file_path: Some(path),
                            subtitle_type: SubtitleKind::Text,
                            long_name: name,
                            ..SubtitleTrack::default()
                        });
                        self.rebuild_commands();
                    }
                }
                BgResult::UpdateAvailable { latest, url } => {
                    self.status_message = format!("Update available: {latest}");
                    self.update_available = Some((latest, url));
                }
                BgResult::ToolInstallLog(line) => {
                    self.status_message = line.clone();
                    self.tool_install_logs.push(line);
                    if self.tool_install_logs.len() > 2_000 {
                        self.tool_install_logs.drain(0..500);
                    }
                }
                BgResult::ToolInstallDone { ok, message } => {
                    self.tool_install_busy = false;
                    self.bg_busy = false;
                    self.refresh_tools_and_env();
                    if ok {
                        self.tool_install_error = None;
                        self.tool_install_logs.push(format!("[OK] {message}"));
                        self.status_message = message;
                    } else {
                        self.tool_install_error = Some(message.clone());
                        self.tool_install_logs.push(format!("[ERROR] {message}"));
                        self.status_message = format!("Tool installation failed: {message}");
                    }
                }
                BgResult::Error(msg) => {
                    self.bg_busy = false;
                    self.last_error = Some(msg.clone());
                    self.status_message = msg;
                }
            }
        }
    }

    fn poll_worker(&mut self, ctx: &egui::Context) {
        while let Some(evt) = self.worker.try_recv() {
            ctx.request_repaint();
            match evt {
                WorkerEvent::Started { video_uuid, .. } => {
                    let cmd_idx = self
                        .queue
                        .iter()
                        .find(|v| v.uuid == video_uuid)
                        .map(|v| v.status.current_command)
                        .unwrap_or(0);
                    if cmd_idx == 0 && self.active_video_uuids.len() <= 1 {
                        self.logs.clear();
                    } else if cmd_idx > 0 {
                        self.logs
                            .push(format!("=== Starting command #{} ===", cmd_idx + 1));
                    }
                    self.progress = ProgressMetrics::default();
                }
                WorkerEvent::LogLine { line, .. } => {
                    self.logs.push(line);
                    if self.logs.len() > 20_000 {
                        self.logs.drain(0..5_000);
                    }
                }
                WorkerEvent::Progress { metrics, .. } => {
                    self.progress = metrics;
                }
                WorkerEvent::Complete { video_uuid, .. } => {
                    self.active_video_uuids.retain(|id| id != &video_uuid);
                    if self.active_video_uuids.is_empty() {
                        self.encode_paused = false;
                    }
                    let mut run_next = false;
                    if let Some(video) = self.queue.iter_mut().find(|v| v.uuid == video_uuid) {
                        video.status.running = false;
                        video.status.current_command += 1;
                        if video.status.current_command
                            < video.video_settings.conversion_commands.len()
                        {
                            run_next = true;
                        } else {
                            video.status.complete = true;
                            self.completed_this_session = true;
                            post_encode_process(video, &self.config);
                            self.history =
                                load_history(&self.config.history_file()).unwrap_or_default();
                            run_next = true;
                        }
                    }
                    let _ = save_queue(
                        &self.queue,
                        &self.config.queue_file(),
                        Some(&self.config.work_path),
                    );
                    if run_next && !self.queue_paused {
                        self.start_next_in_queue();
                    } else if self.active_video_uuids.is_empty() {
                        allow_sleep_mode();
                    }
                }
                WorkerEvent::Error {
                    video_uuid,
                    message,
                    ..
                } => {
                    self.active_video_uuids.retain(|id| id != &video_uuid);
                    if self.active_video_uuids.is_empty() {
                        self.encode_paused = false;
                    }
                    self.logs.push(format!("[ERROR] {message}"));
                    if let Some(video) = self.queue.iter_mut().find(|v| v.uuid == video_uuid) {
                        video.status.running = false;
                        video.status.error = true;
                        video.status.last_error = Some(message.clone());
                        if self.config.enable_history {
                            record_failed_encode(video, &self.config);
                            self.history =
                                load_history(&self.config.history_file()).unwrap_or_default();
                        }
                    }
                    self.last_error = Some(message.clone());
                    self.status_message = format!("Encoding error: {message}");
                    if self.config.show_error_message {
                        self.error_modal_message = Some(message);
                    }
                    let _ = save_queue(
                        &self.queue,
                        &self.config.queue_file(),
                        Some(&self.config.work_path),
                    );
                    if self.ignore_errors && !self.queue_paused {
                        self.start_next_in_queue();
                    } else if self.active_video_uuids.is_empty() {
                        allow_sleep_mode();
                    }
                }
                WorkerEvent::Cancelled { video_uuid, .. } => {
                    self.active_video_uuids.retain(|id| id != &video_uuid);
                    self.progress = ProgressMetrics::default();
                    if self.active_video_uuids.is_empty() {
                        self.encode_paused = false;
                        allow_sleep_mode();
                    }
                    let mut incomplete_path = None;
                    let mut cancelled_video_to_restore = None;
                    if let Some(video) = self.queue.iter_mut().find(|v| v.uuid == video_uuid) {
                        video.status.running = false;
                        video.status.cancelled = true;
                        if let Some(ref p) = video.video_settings.output_path {
                            if p.exists() {
                                incomplete_path = Some(p.clone());
                            }
                        }
                        if self.current_video.is_none() {
                            let mut restored = video.clone();
                            restored.status = Default::default();
                            restored.refresh_identity(
                                self.config
                                    .work_path
                                    .join(Uuid::new_v4().simple().to_string()),
                            );
                            cancelled_video_to_restore = Some(restored);
                        }
                    }
                    if let Some(restored) = cancelled_video_to_restore {
                        if let Some(ref out_path) = restored.video_settings.output_path {
                            if self.output_dir_input.trim().is_empty() {
                                if let Some(parent) = out_path.parent() {
                                    self.output_dir_input = parent.to_string_lossy().to_string();
                                }
                            }
                            if self.output_stem_input.trim().is_empty() {
                                if let Some(stem) = out_path.file_stem() {
                                    self.output_stem_input = stem.to_string_lossy().to_string();
                                }
                            }
                        }
                        self.current_video = Some(restored);
                        self.rebuild_commands();
                    }
                    self.pending_delete_incomplete = incomplete_path;
                    self.status_message = "Encoding cancelled".to_string();
                    let _ = save_queue(
                        &self.queue,
                        &self.config.queue_file(),
                        Some(&self.config.work_path),
                    );
                }
            }
        }
    }
}

impl eframe::App for RustFlixApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_bg(ctx);
        self.poll_worker(ctx);

        let palette = Palette::for_theme(self.config.theme);
        if self.applied_theme != Some(self.config.theme) {
            apply_theme(ctx, self.config.theme);
            self.applied_theme = Some(self.config.theme);
        }

        // Drag and drop
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            if self.multiple_files_open {
                for p in dropped {
                    self.batch_files.push(BatchFileEntry {
                        path: p,
                        resolution: "auto".to_string(),
                        codec: "probe".to_string(),
                    });
                }
            } else if dropped.len() > 1 {
                self.request_open_batch(dropped, None);
            } else if let Some(first) = dropped.into_iter().next() {
                self.request_open_source(first);
            }
        }

        // Menu bar
        let lang = crate::i18n::AppLanguage::from_code(&self.config.language);
        let t = |key: &'static str| crate::i18n::tr(lang, key);
        egui::TopBottomPanel::top("menu_bar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(palette.card)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button(t("File"), |ui| {
                    if ui.button("Open Video...").clicked() {
                        ui.close_menu();
                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                            self.request_open_source(p);
                        }
                    }
                    if ui.button("Open Multiple (Batch)...").clicked() {
                        ui.close_menu();
                        if let Some(paths) = rfd::FileDialog::new().pick_files() {
                            self.request_open_batch(paths, None);
                        }
                    }
                    if ui.button("Open Concat File...").clicked() {
                        ui.close_menu();
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Concat List", &["txt", "concat"])
                            .pick_file()
                        {
                            self.request_open_source(p);
                        }
                    }
                    if ui.button("Clear Current Video").clicked() {
                        ui.close_menu();
                        self.current_video = None;
                        self.commands_preview.clear();
                        self.preview_texture = None;
                    }
                    ui.separator();
                    if ui.button("Settings").clicked() {
                        ui.close_menu();
                        self.settings_open = true;
                    }
                    if ui
                        .checkbox(&mut self.stay_on_top, "Stay on Top")
                        .changed()
                    {
                        let level = if self.stay_on_top {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        };
                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                    }
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("Profiles", |ui| {
                    let names: Vec<String> = self.config.profiles.keys().cloned().collect();
                    for name in names {
                        if ui
                            .selectable_label(name == self.config.selected_profile, &name)
                            .clicked()
                        {
                            self.apply_profile(&name);
                            self.rebuild_commands();
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button("Manage Profiles...").clicked() {
                        ui.close_menu();
                        self.profiles_open = true;
                    }
                });

                ui.menu_button("Tools", |ui| {
                    if ui.button("Install Dependencies...").clicked() {
                        ui.close_menu();
                        self.tool_statuses = check_all_tools(&self.config);
                        self.tools_dialog_open = true;
                    }
                    ui.separator();
                    if ui.button("Encoding History").clicked() {
                        ui.close_menu();
                        self.history =
                            load_history(&self.config.history_file()).unwrap_or_default();
                        self.history_open = true;
                    }
                    if ui
                        .add_enabled(
                            self.current_video.is_some(),
                            egui::Button::new("Visual Crop Editor"),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.crop_editor_open = true;
                    }
                    if ui
                        .add_enabled(
                            self.preview_texture.is_some(),
                            egui::Button::new("Large Preview"),
                        )
                        .clicked()
                    {
                        ui.close_menu();
                        self.open_large_preview();
                    }
                    if ui.button("Concatenate Videos...").clicked() {
                        ui.close_menu();
                        self.concat_open = true;
                    }
                    if ui.button("Re-detect FFmpeg").clicked() {
                        ui.close_menu();
                        self.bg_busy = true;
                        self.status_message = "Re-detecting FFmpeg...".to_string();
                        self.bg.send(BgTask::DetectEnv(self.config.clone()));
                    }
                    if ui.button("Open Logs Folder").clicked() {
                        ui.close_menu();
                        let _ = std::fs::create_dir_all(self.config.logs_dir());
                        let _ = open::that(self.config.logs_dir());
                    }
                });

                ui.menu_button("History", |ui| {
                    if ui
                        .add_enabled(
                            !self.history.is_empty(),
                            egui::Button::new("Apply Last Encoding Settings"),
                        )
                        .clicked()
                    {
                        if let Some(last) = self.history.last() {
                            let enc = last.encoder_settings.clone();
                            self.draft_encoder = enc.clone();
                            if let Some(ref mut v) = self.current_video {
                                v.video_settings.video_encoder_settings = enc;
                            }
                            self.rebuild_commands();
                            self.status_message =
                                "Applied last encoding settings from history.".to_string();
                        }
                        ui.close_menu();
                    }
                    if ui.button("View History...").clicked() {
                        ui.close_menu();
                        self.history =
                            load_history(&self.config.history_file()).unwrap_or_default();
                        self.history_open = true;
                    }
                });

                ui.menu_button("Help", |ui| {
                    if ui.button("FastFlix Wiki").clicked() {
                        ui.close_menu();
                        let _ = open::that("https://github.com/cdgriffith/FastFlix/wiki");
                    }
                    if ui.button("Report an Issue").clicked() {
                        ui.close_menu();
                        let _ = open::that("https://github.com/alekz37/RustFlix/issues");
                    }
                    if ui.button("Logs Window...").clicked() {
                        ui.close_menu();
                        self.logs_window.open = true;
                    }
                    if ui.button("Audio Track Selector...").clicked() {
                        ui.close_menu();
                        self.audio_select.open = true;
                    }
                    if ui.button("Multiple Files (Batch)...").clicked() {
                        ui.close_menu();
                        self.multiple_files_open = true;
                    }
                    if ui.button("Changelog").clicked() {
                        ui.close_menu();
                        self.changes_open = true;
                    }
                    if ui.button("Clean Logs Folder").clicked() {
                        ui.close_menu();
                        let dir = self.config.logs_dir();
                        if let Ok(entries) = std::fs::read_dir(&dir) {
                            let mut removed = 0usize;
                            for entry in entries.flatten() {
                                if std::fs::remove_file(entry.path()).is_ok() {
                                    removed += 1;
                                }
                            }
                            self.status_message = format!("Removed {removed} log file(s).");
                        }
                    }
                    ui.separator();
                    if ui.button("About RustFlix").clicked() {
                        ui.close_menu();
                        self.about_open = true;
                    }
                });
            });
        });

        // Status bar
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(palette.card)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.bg_busy {
                    ui.spinner();
                }
                if !self.env.ffmpeg_found || !self.env.ffprobe_found {
                    let missing_label = if !self.env.ffmpeg_found && !self.env.ffprobe_found {
                        "FFmpeg not found"
                    } else if !self.env.ffmpeg_found {
                        "FFmpeg missing"
                    } else {
                        "FFprobe missing"
                    };
                    ui.colored_label(palette.warning, missing_label);
                    let install_btn = egui::Button::new(
                        egui::RichText::new("Install FFmpeg & Tools")
                            .size(12.0)
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(palette.accent)
                    .stroke(egui::Stroke::new(1.0_f32, palette.accent))
                    .corner_radius(egui::CornerRadius::same(4));
                    if ui.add(install_btn).clicked() {
                        self.tool_statuses = check_all_tools(&self.config);
                        self.tools_dialog_open = true;
                    }
                    if ui.small_button("Settings").clicked() {
                        self.settings_open = true;
                    }
                    ui.separator();
                }
                ui.label(
                    egui::RichText::new(&self.status_message)
                        .size(12.0)
                        .color(palette.muted),
                );
                if let Some((ref latest, ref url)) = self.update_available {
                    ui.separator();
                    ui.hyperlink_to(
                        egui::RichText::new(format!("Update {latest} available"))
                            .size(12.0)
                            .color(palette.accent),
                        url,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(palette.muted),
                    );
                });
            });
        });

        // Main content
        let is_encoding = self.is_encoding();
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(palette.bg))
            .show(ctx, |ui| {
            let (top_action, mut dirty) = show_top_workspace(
                ui,
                &palette,
                &mut self.config,
                &self.env,
                &mut self.current_video,
                &mut self.draft_encoder,
                &mut self.top_options_tab,
                &mut self.output_dir_input,
                &mut self.output_stem_input,
                &mut self.output_ext,
                &mut self.start_time_input,
                &mut self.end_time_input,
                &mut self.crop_top,
                &mut self.crop_right,
                &mut self.crop_bottom,
                &mut self.crop_left,
                &mut self.res_custom_input,
                &mut self.preview_timestamp,
                self.preview_texture.as_ref(),
                is_encoding,
                self.encode_paused,
                self.filename_truncated,
            );

            match top_action {
                TopWorkspaceAction::OpenSource => {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        self.request_open_source(p);
                    }
                }
                TopWorkspaceAction::ClearSource => {
                    self.current_video = None;
                    self.commands_preview.clear();
                    self.preview_texture = None;
                    self.output_dir_input.clear();
                    self.output_stem_input.clear();
                    self.filename_truncated = false;
                    self.status_message = "Cleared current video".to_string();
                }
                TopWorkspaceAction::OpenProfiles => {
                    self.profiles_open = true;
                }
                TopWorkspaceAction::BrowseOutputDir => {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.output_dir_input = dir.to_string_lossy().to_string();
                        dirty = true;
                    }
                }
                TopWorkspaceAction::ApplyProfile(name) => {
                    self.apply_profile(&name);
                    dirty = true;
                }
                TopWorkspaceAction::AddToQueue => {
                    self.add_current_to_queue(true);
                }
                TopWorkspaceAction::Convert => {
                    if self.current_video.is_some() {
                        if self.add_current_to_queue(true) {
                            self.start_next_in_queue();
                        } else if self.pending_overwrite_convert {
                            self.pending_overwrite_start_after = true;
                        }
                    } else {
                        self.start_next_in_queue();
                    }
                }
                TopWorkspaceAction::PauseEncode => {
                    self.worker.send(WorkerCommand::Pause);
                    self.encode_paused = true;
                    for v in &mut self.queue {
                        if self.active_video_uuids.contains(&v.uuid) {
                            v.status.paused = true;
                            v.status.saved_progress_pct = self.progress.percent;
                        }
                    }
                    let _ = save_queue(
                        &self.queue,
                        &self.config.queue_file(),
                        Some(&self.config.work_path),
                    );
                    self.status_message =
                        "Encoding paused (saved as Paused if you close the app).".to_string();
                }
                TopWorkspaceAction::ResumeEncode => {
                    self.worker.send(WorkerCommand::Resume);
                    self.encode_paused = false;
                    for v in &mut self.queue {
                        if self.active_video_uuids.contains(&v.uuid) {
                            v.status.paused = false;
                        }
                    }
                    let _ = save_queue(
                        &self.queue,
                        &self.config.queue_file(),
                        Some(&self.config.work_path),
                    );
                    self.status_message = "Encoding resumed.".to_string();
                }
                TopWorkspaceAction::CancelEncode => {
                    self.worker.send(WorkerCommand::Cancel);
                    self.encode_paused = false;
                    for v in &mut self.queue {
                        if self.active_video_uuids.contains(&v.uuid) {
                            v.status.paused = false;
                            v.status.saved_progress_pct = None;
                        }
                    }
                    self.status_message = "Cancelling encoding...".to_string();
                }
                TopWorkspaceAction::RunAutoCrop => self.trigger_auto_crop(),
                TopWorkspaceAction::OpenVisualCrop => self.open_large_preview(),
                TopWorkspaceAction::OpenLargePreview => self.open_large_preview(),
                TopWorkspaceAction::RefreshPreview => self.trigger_preview_refresh(),
                TopWorkspaceAction::EncoderChanged(name) => {
                    self.apply_encoder_selection(&name);
                }
                TopWorkspaceAction::None => {}
            }

            ui.add_space(8.0);

            // Modern tab strip with underline indicator, count badges, and descriptor gating
            let active_enc_name = self
                .current_video
                .as_ref()
                .map(|v| v.video_settings.video_encoder_settings.name())
                .unwrap_or_else(|| self.draft_encoder.name());
            let enc_desc = descriptor_for(active_enc_name);
            let enable_audio = enc_desc.map(|d| d.enable_audio).unwrap_or(true);
            let enable_subs = enc_desc.map(|d| d.enable_subtitles).unwrap_or(true);
            let enable_data = enc_desc.map(|d| d.enable_data).unwrap_or(true);
            let enable_cover = enc_desc.map(|d| d.enable_attachments).unwrap_or(true);

            let audio_n = self.current_video.as_ref().map(|v| v.audio_tracks.len());
            let subs_n = self.current_video.as_ref().map(|v| v.subtitle_tracks.len());
            let queue_n = if self.queue.is_empty() {
                None
            } else {
                Some(self.queue.len())
            };

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (tab, label, badge, enabled) in [
                    (ActiveTab::Quality, "Quality", None, true),
                    (ActiveTab::Audio, "Audio", audio_n, enable_audio),
                    (ActiveTab::Subtitles, "Subtitles", subs_n, enable_subs),
                    (ActiveTab::Data, "Data", None, enable_data),
                    (ActiveTab::Cover, "Cover", None, enable_cover),
                    (ActiveTab::Advanced, "Advanced", None, true),
                    (ActiveTab::SourceDetails, "Source Details", None, true),
                    (ActiveTab::RawCommands, "Raw Commands", None, true),
                    (ActiveTab::Status, "Encoding Status", None, true),
                    (ActiveTab::Queue, "Encoding Queue", queue_n, true),
                    (ActiveTab::Debug, "Debug", None, true),
                ] {
                    let resp = ui
                        .add_enabled_ui(enabled, |ui| {
                            tab_button(ui, &palette, self.active_tab == tab, label, badge)
                        })
                        .inner;
                    if enabled && resp.clicked() {
                        self.active_tab = tab;
                    }
                }
            });
            ui.separator();

            match self.active_tab {
                ActiveTab::Quality => {
                    let has_hdr10_plus = self
                        .current_video
                        .as_ref()
                        .map(|v| !v.hdr10_plus.is_empty())
                        .unwrap_or(false);
                    let (q_changed, q_action) = if let Some(ref mut v) = self.current_video {
                        let resize_dims = v
                            .output_dimensions()
                            .map(|od| ((v.width(), v.height()), od));
                        let (c, act) = show_quality_panel_ext(
                            ui,
                            &palette,
                            &mut v.video_settings.video_encoder_settings,
                            has_hdr10_plus,
                            resize_dims,
                        );
                        dirty |= c;
                        if c {
                            self.draft_encoder = v.video_settings.video_encoder_settings.clone();
                        }
                        (c, act)
                    } else {
                        show_quality_panel_ext(ui, &palette, &mut self.draft_encoder, false, None)
                    };
                    if q_changed {
                        let enc_name = self.draft_encoder.name().to_string();
                        self.config
                            .saved_encoder_settings
                            .insert(enc_name.clone(), self.draft_encoder.clone());
                        self.config.last_encoder = Some(enc_name);
                        let _ = self.config.save();
                    }
                    if matches!(q_action, QualityPanelAction::ExtractHdr10Plus) {
                        if let Some(ref v) = self.current_video {
                            let track = v.video_settings.selected_track;
                            let out_json = v.work_path.join("hdr10plus.json");
                            self.bg_busy = true;
                            self.status_message = "Extracting HDR10+ metadata...".to_string();
                            self.bg.send(BgTask::ExtractHdr10Plus {
                                config: self.config.clone(),
                                source: v.source.clone(),
                                track,
                                output_json: out_json,
                            });
                        }
                    }
                }
                ActiveTab::Audio => {
                    if let Some(ref mut v) = self.current_video {
                        let (c, tr_action) = show_audio_panel(ui, &palette, v);
                        dirty |= c;
                        if let TracksAction::EditDisposition {
                            is_audio,
                            track_idx,
                            label,
                        } = tr_action
                        {
                            if let Some(t) = v.audio_tracks.get(track_idx) {
                                self.disposition_target = Some(DispositionTarget {
                                    is_audio,
                                    track_idx,
                                    label,
                                    dispositions: t.dispositions.clone(),
                                });
                            }
                        } else if let TracksAction::EditAudioConversion { track_idx, label } =
                            tr_action
                        {
                            if let Some(t) = v.audio_tracks.get(track_idx) {
                                self.audio_conv_target = Some(AudioConversionTarget {
                                    track_idx,
                                    label,
                                    codec: t.conversion_codec.clone(),
                                    profile: t.conversion_profile.clone(),
                                    aq: t.conversion_aq,
                                    bitrate: t.conversion_bitrate.clone().unwrap_or_default(),
                                    downmix: t.downmix.clone(),
                                });
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Load a video to configure audio tracks.")
                                .color(palette.muted),
                        );
                    }
                }
                ActiveTab::Subtitles => {
                    if let Some(ref mut v) = self.current_video {
                        let ocr_available = self.config.pgs_ocr_enabled
                            || self
                                .config
                                .tesseract_path
                                .as_ref()
                                .is_some_and(|p| p.exists());
                        let (c, tr_action) =
                            show_subtitle_panel_with_ocr(ui, &palette, v, ocr_available);
                        dirty |= c;
                        if let TracksAction::EditDisposition {
                            is_audio,
                            track_idx,
                            label,
                        } = tr_action
                        {
                            if let Some(t) = v.subtitle_tracks.get(track_idx) {
                                self.disposition_target = Some(DispositionTarget {
                                    is_audio,
                                    track_idx,
                                    label,
                                    dispositions: t.dispositions.clone(),
                                });
                            }
                        } else if let TracksAction::ExtractSubtitle { track_idx } = tr_action {
                            if let Some(t) = v.subtitle_tracks.get(track_idx) {
                                let ext = if t.subtitle_type.is_bitmap() {
                                    "sup"
                                } else {
                                    "srt"
                                };
                                let default_name = format!(
                                    "{}_sub{}.{}",
                                    v.source
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("video"),
                                    t.index,
                                    ext
                                );
                                if let Some(out) = rfd::FileDialog::new()
                                    .set_file_name(&default_name)
                                    .save_file()
                                {
                                    self.bg_busy = true;
                                    self.status_message = "Extracting subtitle...".to_string();
                                    self.bg.send(BgTask::ExtractSubtitle {
                                        config: self.config.clone(),
                                        source: v.source.clone(),
                                        stream_index: t.index,
                                        output_path: out,
                                        copy_codec: t.subtitle_type.is_bitmap(),
                                    });
                                }
                            }
                        } else if let TracksAction::OcrSubtitle { track_idx } = tr_action {
                            if let Some(t) = v.subtitle_tracks.get(track_idx) {
                                let default_name = format!(
                                    "{}_sub{}_ocr.srt",
                                    v.source
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("video"),
                                    t.index
                                );
                                let out_srt = v.work_path.join(default_name);
                                self.bg_busy = true;
                                self.status_message = "Running PGS OCR -> SRT...".to_string();
                                self.bg.send(BgTask::OcrSubtitle {
                                    config: self.config.clone(),
                                    source: v.source.clone(),
                                    track: t.index,
                                    output_srt: out_srt,
                                });
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Load a video to configure subtitle tracks.")
                                .color(palette.muted),
                        );
                    }
                }
                ActiveTab::Data => {
                    if let Some(ref mut v) = self.current_video {
                        dirty |= show_data_panel(ui, &palette, v);
                    } else {
                        ui.label(
                            egui::RichText::new("Load a video to configure data tracks.")
                                .color(palette.muted),
                        );
                    }
                }
                ActiveTab::Cover => {
                    if let Some(ref mut v) = self.current_video {
                        dirty |= show_cover_panel_with_thumbs(
                            ui,
                            &palette,
                            v,
                            &self.cover_thumbs,
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("Load a video to manage cover art.")
                                .color(palette.muted),
                        );
                    }
                }
                ActiveTab::Advanced => {
                    if let Some(ref mut v) = self.current_video {
                        dirty |= show_advanced_panel(ui, &palette, v);
                    } else {
                        ui.label(
                            egui::RichText::new("Load a video to configure advanced options.")
                                .color(palette.muted),
                        );
                    }
                }
                ActiveTab::SourceDetails => {
                    show_source_details(ui, &palette, self.current_video.as_ref())
                }
                ActiveTab::RawCommands => show_raw_commands(
                    ui,
                    &palette,
                    &self.commands_preview,
                    self.last_error.as_deref(),
                ),
                ActiveTab::Status => {
                    let logs_dir = self.config.logs_dir();
                    match show_status_panel(
                        ui,
                        &palette,
                        &mut self.logs,
                        &mut self.hide_nal,
                        &self.progress,
                        self.last_error.as_deref(),
                        &logs_dir,
                    ) {
                        StatusPanelAction::OpenToolsManager => {
                            self.tool_statuses = check_all_tools(&self.config);
                            self.tools_dialog_open = true;
                        }
                        StatusPanelAction::OpenLogsFolder => {
                            let _ = std::fs::create_dir_all(&logs_dir);
                            let _ = open::that(&logs_dir);
                        }
                        StatusPanelAction::None => {}
                    }
                }
                ActiveTab::Queue => {
                    let action = show_queue_panel(
                        ui,
                        &palette,
                        &self.queue,
                        &mut self.priority,
                        &mut self.ignore_errors,
                        &mut self.queue_paused,
                        self.encode_paused,
                        is_encoding,
                        &mut self.after_done,
                    );
                    match action {
                        QueueAction::MoveUp(i) if i > 0 => {
                            self.queue.swap(i, i - 1);
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::MoveDown(i) if i + 1 < self.queue.len() => {
                            self.queue.swap(i, i + 1);
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::Remove(i)
                            if i < self.queue.len() && !self.queue[i].status.running =>
                        {
                            self.queue.remove(i);
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::Reload(i)
                            if i < self.queue.len() && !self.queue[i].status.running =>
                        {
                            let video = self.queue.remove(i);
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                            if let Some(ref p) = video.video_settings.output_path {
                                self.output_dir_input = p
                                    .parent()
                                    .map(|d| d.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                self.output_stem_input = p
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("output")
                                    .to_string();
                                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                                    self.output_ext = format!(".{ext}");
                                }
                            }
                            self.start_time_input = number_to_time(video.video_settings.start_time);
                            self.end_time_input = number_to_time(video.video_settings.end_time);
                            self.draft_encoder =
                                video.video_settings.video_encoder_settings.clone();
                            self.current_video = Some(video);
                            self.active_tab = ActiveTab::Quality;
                            dirty = true;
                        }
                        QueueAction::Retry(i) if i < self.queue.len() => {
                            self.queue[i].status.clear();
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::ResumeJob(i) if i < self.queue.len() => {
                            self.queue[i].status.clear();
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                            self.queue_paused = false;
                            self.start_next_in_queue();
                        }
                        QueueAction::ClearCompleted => {
                            self.queue.retain(|v| !v.status.complete);
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::SaveQueue => {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Queue JSON", &["json", "yaml"])
                                .set_file_name("rustflix_queue.json")
                                .save_file()
                            {
                                match save_queue(&self.queue, &path, Some(&self.config.work_path)) {
                                    Ok(()) => {
                                        self.status_message =
                                            format!("Queue saved to {}", path.display());
                                    }
                                    Err(e) => {
                                        self.status_message = format!("Save queue failed: {e}");
                                    }
                                }
                            }
                        }
                        QueueAction::LoadQueue => {
                            if is_encoding {
                                self.status_message =
                                    "Cannot load a new queue while encoding is in progress."
                                        .to_string();
                            } else if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Queue JSON", &["json", "yaml"])
                                .pick_file()
                            {
                                match load_queue(&path) {
                                    Ok((loaded, skipped)) => {
                                        let count = loaded.len();
                                        self.queue = loaded;
                                        let _ = save_queue(
                                            &self.queue,
                                            &self.config.queue_file(),
                                            Some(&self.config.work_path),
                                        );
                                        self.status_message = if skipped > 0 {
                                            format!(
                                                "Loaded {count} queue item(s) ({skipped} skipped)."
                                            )
                                        } else {
                                            format!("Loaded {count} queue item(s).")
                                        };
                                    }
                                    Err(e) => {
                                        self.status_message = format!("Load queue failed: {e}");
                                    }
                                }
                            }
                        }
                        QueueAction::OpenFolder(dir) => {
                            let _ = open::that(dir);
                        }
                        QueueAction::WatchOutput(file) => {
                            let _ = open::that(file);
                        }
                        QueueAction::PauseEncode => {
                            self.worker.send(WorkerCommand::Pause);
                            self.encode_paused = true;
                            for v in &mut self.queue {
                                if self.active_video_uuids.contains(&v.uuid) {
                                    v.status.paused = true;
                                    v.status.saved_progress_pct = self.progress.percent;
                                }
                            }
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::ResumeEncode => {
                            self.worker.send(WorkerCommand::Resume);
                            self.encode_paused = false;
                            for v in &mut self.queue {
                                if self.active_video_uuids.contains(&v.uuid) {
                                    v.status.paused = false;
                                }
                            }
                            let _ = save_queue(
                                &self.queue,
                                &self.config.queue_file(),
                                Some(&self.config.work_path),
                            );
                        }
                        QueueAction::AddBatch => {
                            if let Some(paths) = rfd::FileDialog::new().pick_files() {
                                self.request_open_batch(paths, None);
                            }
                        }
                        _ => {}
                    }
                }
                ActiveTab::Debug => show_debug_panel(
                    ui,
                    &palette,
                    &self.config,
                    &self.env,
                    self.current_video.as_ref(),
                ),
            }

            if dirty {
                self.rebuild_commands();
            }
        });

        // Dialogs & modals
        if self.settings_open {
            match show_settings_dialog(
                ctx,
                &palette,
                &mut self.settings_open,
                &mut self.config,
                &self.env,
            ) {
                SettingsAction::Saved => {
                    apply_theme(ctx, self.config.theme);
                    self.worker.send(WorkerCommand::SetConcurrency(
                        self.config.max_concurrent_jobs.clamp(1, 4),
                    ));
                    self.refresh_tools_and_env();
                }
                SettingsAction::OpenToolsManager => {
                    self.tool_statuses = check_all_tools(&self.config);
                    self.tools_dialog_open = true;
                }
                SettingsAction::None => {}
            }
        }

        if self.tools_dialog_open {
            match show_tools_dialog(
                ctx,
                &palette,
                &mut self.tools_dialog_open,
                &self.tool_statuses,
                self.tool_install_busy,
                &self.tool_install_logs,
                self.tool_install_error.as_deref(),
            ) {
                ToolsDialogAction::InstallTool(tool) => {
                    self.tool_install_busy = true;
                    self.tool_install_error = None;
                    self.tool_install_logs.clear();
                    self.tool_install_logs
                        .push(format!("Starting installation of {}...", tool.display_name()));
                    self.bg_busy = true;
                    self.status_message = format!("Installing {}...", tool.display_name());
                    self.bg.send(BgTask::InstallTool {
                        tool,
                        config: self.config.clone(),
                    });
                }
                ToolsDialogAction::InstallAllMissing => {
                    self.tool_install_busy = true;
                    self.tool_install_error = None;
                    self.tool_install_logs.clear();
                    self.tool_install_logs
                        .push("Installing all missing dependencies...".to_string());
                    self.bg_busy = true;
                    self.status_message = "Installing missing dependencies...".to_string();
                    self.bg.send(BgTask::InstallAllMissing {
                        config: self.config.clone(),
                    });
                }
                ToolsDialogAction::Redetect => {
                    self.refresh_tools_and_env();
                }
                ToolsDialogAction::OpenToolsFolder => {
                    let dir = tools_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = open::that(dir);
                }
                ToolsDialogAction::None => {}
            }
        }

        if self.profiles_open {
            let active_enc = self
                .current_video
                .as_ref()
                .map(|v| &v.video_settings.video_encoder_settings)
                .or(Some(&self.draft_encoder));
            show_profiles_dialog(
                ctx,
                &palette,
                &mut self.profiles_open,
                &mut self.config,
                &mut self.new_profile_name,
                active_enc,
            );
        }

        if self.history_open {
            match show_history_dialog(ctx, &palette, &mut self.history_open, &self.history) {
                HistoryAction::Reapply(enc) => {
                    self.draft_encoder = (*enc).clone();
                    if let Some(ref mut v) = self.current_video {
                        v.video_settings.video_encoder_settings = *enc;
                    }
                    self.rebuild_commands();
                }
                HistoryAction::OpenFolder(dir) => {
                    let _ = open::that(dir);
                }
                HistoryAction::ClearAll => {
                    self.history.clear();
                    let _ = save_history(&self.config.history_file(), &self.history);
                }
                HistoryAction::None => {}
            }
        }

        if self.crop_editor_open {
            if let Some((vw, vh)) = self.current_video.as_ref().map(|v| (v.width(), v.height())) {
                if show_crop_editor(
                    ctx,
                    &palette,
                    &mut self.crop_editor_open,
                    vw,
                    vh,
                    &mut self.crop_top,
                    &mut self.crop_right,
                    &mut self.crop_bottom,
                    &mut self.crop_left,
                    self.preview_texture.as_ref(),
                ) {
                    self.rebuild_commands();
                }
            } else {
                self.crop_editor_open = false;
            }
        }

        if self.about_open {
            show_about_modal(ctx, &palette, &mut self.about_open);
        }

        if self.changes_open {
            show_changes_modal(ctx, &palette, &mut self.changes_open);
        }

        show_logs_window(
            ctx,
            &palette,
            &mut self.logs_window,
            &mut self.logs,
            &self.config.logs_dir(),
        );

        if show_audio_select_dialog(
            ctx,
            &palette,
            &mut self.audio_select,
            self.current_video.as_mut(),
        ) {
            self.rebuild_commands();
        }

        if self.multiple_files_open {
            let batch_action = show_multiple_files_dialog(
                ctx,
                &palette,
                &mut self.multiple_files_open,
                &mut self.config,
                &mut self.batch_files,
                &mut self.batch_output_dir,
            );
            match batch_action {
                MultipleFilesAction::None => {}
                MultipleFilesAction::AddFiles => {
                    if let Some(paths) = rfd::FileDialog::new()
                        .add_filter(
                            "Video files",
                            &["mkv", "mp4", "mov", "avi", "ts", "mts", "m2ts", "webm", "m4v"],
                        )
                        .pick_files()
                    {
                        for p in paths {
                            self.batch_files.push(BatchFileEntry {
                                path: p,
                                resolution: "auto".to_string(),
                                codec: "probe".to_string(),
                            });
                        }
                    }
                }
                MultipleFilesAction::PickOutputDir => {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.batch_output_dir = dir.to_string_lossy().to_string();
                    }
                }
                MultipleFilesAction::EnqueueAll => {
                    let paths: Vec<PathBuf> =
                        self.batch_files.drain(..).map(|f| f.path).collect();
                    let out_dir = if self.batch_output_dir.trim().is_empty() {
                        None
                    } else {
                        Some(PathBuf::from(self.batch_output_dir.trim()))
                    };
                    let count = paths.len();
                    if !paths.is_empty() {
                        self.bg_busy = true;
                        let _ = self.bg.send(BgTask::ProbeBatch {
                            config: self.config.clone(),
                            paths,
                            output_dir: out_dir,
                        });
                        self.status_message = format!("Loading {count} batch file(s)...");
                    }
                    self.multiple_files_open = false;
                }
            }
        }

        if self.large_preview.open {
            let (title, vw, vh, dur) = self
                .current_video
                .as_ref()
                .map(|v| {
                    (
                        v.source
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Video"),
                        v.width(),
                        v.height(),
                        v.duration,
                    )
                })
                .unwrap_or(("No Video", 1920, 1080, 0.0));
            match show_large_preview_dialog(
                ctx,
                &palette,
                &mut self.large_preview,
                self.preview_texture.as_ref(),
                title,
                vw,
                vh,
                dur,
                &mut self.preview_timestamp,
            ) {
                LargePreviewAction::Save {
                    crop_top,
                    crop_right,
                    crop_bottom,
                    crop_left,
                    rotate,
                    h_flip,
                    v_flip,
                } => {
                    self.crop_top = crop_top;
                    self.crop_right = crop_right;
                    self.crop_bottom = crop_bottom;
                    self.crop_left = crop_left;
                    if let Some(ref mut v) = self.current_video {
                        v.video_settings.rotate = rotate;
                        v.video_settings.horizontal_flip = h_flip;
                        v.video_settings.vertical_flip = v_flip;
                    }
                    self.rebuild_commands();
                }
                LargePreviewAction::SetStartTime(ts) => {
                    self.start_time_input = number_to_time(ts);
                    self.rebuild_commands();
                }
                LargePreviewAction::SetEndTime(ts) => {
                    self.end_time_input = number_to_time(ts);
                    self.rebuild_commands();
                }
                LargePreviewAction::ScrubPreview(_ts) => {
                    self.trigger_preview_refresh();
                }
                LargePreviewAction::None => {}
            }
        }

        if self.concat_open {
            if let ConcatAction::CreateAndLoad(path) = show_concat_dialog(
                ctx,
                &palette,
                &mut self.concat_open,
                &mut self.concat_files,
                &mut self.concat_error,
            ) {
                self.concat_open = false;
                self.request_open_source(path);
            }
        }

        if let Some(mut target) = self.disposition_target.take() {
            match show_disposition_dialog(ctx, &palette, &mut target) {
                DispositionAction::Apply {
                    is_audio,
                    track_idx,
                    dispositions,
                } => {
                    if let Some(ref mut v) = self.current_video {
                        if is_audio {
                            if let Some(t) = v.audio_tracks.get_mut(track_idx) {
                                t.dispositions = dispositions;
                            }
                        } else if let Some(t) = v.subtitle_tracks.get_mut(track_idx) {
                            t.dispositions = dispositions;
                        }
                        self.rebuild_commands();
                    }
                }
                DispositionAction::Cancel => {}
                DispositionAction::None => {
                    self.disposition_target = Some(target);
                }
            }
        }

        if let Some(mut target) = self.audio_conv_target.take() {
            match show_audio_conversion_dialog(ctx, &palette, &mut target) {
                AudioConversionAction::Save {
                    track_idx,
                    codec,
                    profile,
                    aq,
                    bitrate,
                    downmix,
                } => {
                    if let Some(ref mut v) = self.current_video {
                        if let Some(t) = v.audio_tracks.get_mut(track_idx) {
                            t.conversion_codec = codec;
                            t.conversion_profile = profile;
                            t.conversion_aq = aq;
                            t.conversion_bitrate = bitrate;
                            t.downmix = downmix;
                        }
                        self.rebuild_commands();
                    }
                }
                AudioConversionAction::Cancel => {}
                AudioConversionAction::None => {
                    self.audio_conv_target = Some(target);
                }
            }
        }

        if self.pending_overwrite_convert {
            match show_confirm_modal(
                ctx,
                &palette,
                "Overwrite Existing File?",
                "The output file already exists and is not empty. Overwrite it?",
                "Overwrite",
                true,
            ) {
                ConfirmResult::Confirm => {
                    let start_after = self.pending_overwrite_start_after;
                    self.pending_overwrite_convert = false;
                    self.pending_overwrite_start_after = false;
                    if self.add_current_to_queue(false) && start_after {
                        self.start_next_in_queue();
                    }
                }
                ConfirmResult::Cancel => {
                    self.pending_overwrite_convert = false;
                    self.pending_overwrite_start_after = false;
                }
                ConfirmResult::Pending => {}
            }
        }

        if let Some(path) = self.pending_delete_incomplete.clone() {
            let msg = format_delete_incomplete_message(&path);
            match show_confirm_modal(ctx, &palette, "Cancelled", &msg, "Delete", true) {
                ConfirmResult::Confirm => {
                    let _ = std::fs::remove_file(&path);
                    self.pending_delete_incomplete = None;
                }
                ConfirmResult::Cancel => {
                    self.pending_delete_incomplete = None;
                }
                ConfirmResult::Pending => {}
            }
        }

        if let Some(err_msg) = self.error_modal_message.clone() {
            let mut open = true;
            egui::Window::new("Encoding Error")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .default_width(480.0)
                .show(ctx, |ui| {
                    ui.colored_label(palette.danger, &err_msg);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Copy Error").clicked() {
                            ui.ctx().copy_text(err_msg.clone());
                        }
                        if ui.button("Open Tools Manager").clicked() {
                            self.tool_statuses = check_all_tools(&self.config);
                            self.tools_dialog_open = true;
                            self.error_modal_message = None;
                        }
                        if ui.button("OK").clicked() {
                            self.error_modal_message = None;
                        }
                    });
                });
            if !open {
                self.error_modal_message = None;
            }
        }

        if let Some(done_msg) = self.complete_modal_message.clone() {
            let mut open = true;
            egui::Window::new("Complete")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label(&done_msg);
                    ui.add_space(8.0);
                    if ui.button("OK").clicked() {
                        self.complete_modal_message = None;
                    }
                });
            if !open {
                self.complete_modal_message = None;
            }
        }

        if let Some((power_action, deadline)) = self.pending_power_action {
            let now = Instant::now();
            if now >= deadline {
                self.pending_power_action = None;
                let _ = execute_power_action(power_action);
            } else {
                ctx.request_repaint_after(Duration::from_millis(250));
                let secs_left = deadline.saturating_duration_since(now).as_secs() + 1;
                let action_name = match power_action {
                    SystemPowerAction::Shutdown => "Shut down",
                    SystemPowerAction::Restart => "Restart",
                    SystemPowerAction::Hibernate => "Hibernate",
                };
                let msg = format!(
                    "All conversions are complete.\n{action_name} in {secs_left} second(s)..."
                );
                match show_confirm_modal(
                    ctx,
                    &palette,
                    "After Done Action",
                    &msg,
                    "Run Now",
                    true,
                ) {
                    ConfirmResult::Confirm => {
                        self.pending_power_action = None;
                        let _ = execute_power_action(power_action);
                    }
                    ConfirmResult::Cancel => {
                        self.pending_power_action = None;
                        self.status_message = format!("Cancelled scheduled {action_name}");
                    }
                    ConfirmResult::Pending => {}
                }
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.encode_paused && !self.active_video_uuids.is_empty() {
            for v in &mut self.queue {
                if self.active_video_uuids.contains(&v.uuid) {
                    v.status.running = false;
                    v.status.paused = true;
                    v.status.saved_progress_pct = self.progress.percent;
                }
            }
            let _ = save_queue(
                &self.queue,
                &self.config.queue_file(),
                Some(&self.config.work_path),
            );
        }
        self.worker.shutdown_and_wait();
        allow_sleep_mode();
    }
}
