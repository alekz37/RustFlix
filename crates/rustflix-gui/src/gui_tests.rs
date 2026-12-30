use std::collections::BTreeMap;
use std::path::PathBuf;

use eframe::egui::{self, epaint::Shape, Color32, RawInput, Rect, Vec2};
use rustflix_core::config::{Config, EnvironmentInfo, Theme};
use rustflix_core::models::encoders::*;
use rustflix_core::models::history::HistoryEntry;
use rustflix_core::models::profiles::{AdvancedOptions, Profile};
use rustflix_core::models::tracks::{AudioTrack, DataTrack, SubtitleTrack};
use rustflix_core::models::video::{CommandSpec, Video};
use rustflix_core::platform::ProcessPriority;
use rustflix_core::runner::ProgressMetrics;
use rustflix_core::tools::{ToolId, ToolStatus};
use serde_json::json;

use crate::dialogs::audio_conversion::{show_audio_conversion_dialog, AudioConversionTarget};
use crate::dialogs::audio_select::{show_audio_select_dialog, AudioSelectState};
use crate::dialogs::concat::show_concat_dialog;
use crate::dialogs::crop_editor::show_crop_editor;
use crate::dialogs::disposition::{show_disposition_dialog, DispositionTarget};
use crate::dialogs::history::show_history_dialog;
use crate::dialogs::large_preview::{show_large_preview_dialog, LargePreviewState};
use crate::dialogs::logs_window::{show_logs_window, LogsWindowState};
use crate::dialogs::modals::{show_about_modal, show_changes_modal, show_confirm_modal};
use crate::dialogs::multiple_files::{show_multiple_files_dialog, BatchFileEntry};
use crate::dialogs::profiles::show_profiles_dialog;
use crate::dialogs::settings::show_settings_dialog;
use crate::dialogs::tools_dialog::show_tools_dialog;
use crate::panels::advanced_panel::show_advanced_panel;
use crate::panels::quality_panel::show_quality_panel;
use crate::panels::status_and_queue::{
    show_debug_panel, show_queue_panel, show_raw_commands, show_source_details, show_status_panel,
    AfterDoneAction,
};
use crate::panels::top_workspace::{compose_output_path, show_top_workspace, TopOptionsTab};
use crate::panels::tracks_panel::{
    show_audio_panel, show_cover_panel, show_data_panel, show_subtitle_panel,
};
use crate::theme::Palette;
use crate::ui_helpers::pill_badge;

fn run_headless(ctx: &egui::Context, size: Vec2, mut f: impl FnMut(&egui::Context)) -> egui::FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    ctx.run(input, |ctx| f(ctx))
}

fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    let mut out = Vec::new();
    for cs in shapes {
        collect_texts_shape(&cs.shape, &mut out);
    }
    out
}

fn collect_texts_shape(shape: &Shape, out: &mut Vec<String>) {
    match shape {
        Shape::Text(t) => out.push(t.galley.job.text.clone()),
        Shape::Vec(v) => {
            for s in v {
                collect_texts_shape(s, out);
            }
        }
        _ => {}
    }
}

fn sample_video() -> Video {
    let mut v = Video::new(
        PathBuf::from("C:/videos/sample.mkv"),
        PathBuf::from("C:/tmp/rustflix_gui_test"),
    );
    v.duration = 120.0;
    v.streams.video.push(json!({
        "index": 0,
        "codec_name": "hevc",
        "width": 1920,
        "height": 1080,
        "pix_fmt": "yuv420p10le",
        "r_frame_rate": "24000/1001",
        "avg_frame_rate": "24000/1001",
        "sample_aspect_ratio": "1:1"
    }));
    v.video_settings.output_path = Some(PathBuf::from("C:/videos/sample-out.mkv"));
    v.audio_tracks.push(AudioTrack {
        index: 1,
        outdex: 1,
        title: "English".to_string(),
        language: "eng".to_string(),
        enabled: true,
        ..Default::default()
    });
    v.subtitle_tracks.push(SubtitleTrack {
        index: 2,
        outdex: 2,
        title: "English SRT".to_string(),
        language: "eng".to_string(),
        enabled: true,
        ..Default::default()
    });
    v.data_tracks.push(DataTrack {
        index: 3,
        outdex: 3,
        codec_name: "bin_data".to_string(),
        enabled: true,
        ..Default::default()
    });
    v
}

fn sample_env() -> EnvironmentInfo {
    EnvironmentInfo {
        ffmpeg_found: true,
        ffprobe_found: true,
        ffmpeg_version: "9.1".to_string(),
        ffprobe_version: "9.1".to_string(),
        ffmpeg_config: vec!["cuda".into(), "nvdec".into(), "nvenc".into(), "cuda-llvm".into()],
        video_encoders: vec!["libx265".into(), "libx264".into(), "hevc_nvenc".into(), "av1_nvenc".into()],
        audio_encoders: vec!["aac".into(), "libopus".into()],
        has_nvidia_gpu: true,
        supports_dual_nvenc: true,
        cuda_runtime_ok: true,
        ..Default::default()
    }
}

fn all_30_encoder_settings() -> Vec<EncoderSettings> {
    vec![
        EncoderSettings::X264(X264Settings::default()),
        EncoderSettings::X265(X265Settings::default()),
        EncoderSettings::HevcNvenc(HevcNvencSettings::default()),
        EncoderSettings::Av1Nvenc(Av1NvencSettings::default()),
        EncoderSettings::SvtAv1(SvtAv1Settings::default()),
        EncoderSettings::AomAv1(AomAv1Settings::default()),
        EncoderSettings::Rav1e(Rav1eSettings::default()),
        EncoderSettings::VaapiH264(VaapiH264Settings::default()),
        EncoderSettings::VaapiHevc(VaapiHevcSettings::default()),
        EncoderSettings::VaapiMpeg2(VaapiMpeg2Settings::default()),
        EncoderSettings::VaapiVp9(VaapiVp9Settings::default()),
        EncoderSettings::H264VideoToolbox(H264VideoToolboxSettings::default()),
        EncoderSettings::HevcVideoToolbox(HevcVideoToolboxSettings::default()),
        EncoderSettings::Vp9(Vp9Settings::default()),
        EncoderSettings::Vvc(VvcSettings::default()),
        EncoderSettings::SvtAv1Avif(SvtAv1AvifSettings::default()),
        EncoderSettings::Gif(GifSettings::default()),
        EncoderSettings::Gifski(GifskiSettings::default()),
        EncoderSettings::Webp(WebpSettings::default()),
        EncoderSettings::Modify(ModifySettings::default()),
        EncoderSettings::NVEncCHevc(RigayaSettings::default()),
        EncoderSettings::NVEncCAvc(RigayaSettings::default()),
        EncoderSettings::NVEncCAv1(RigayaSettings::default()),
        EncoderSettings::QSVEncCHevc(RigayaSettings::default()),
        EncoderSettings::QSVEncCAvc(RigayaSettings::default()),
        EncoderSettings::QSVEncCAv1(RigayaSettings::default()),
        EncoderSettings::VCEEncCHevc(RigayaSettings::default()),
        EncoderSettings::VCEEncCAvc(RigayaSettings::default()),
        EncoderSettings::VCEEncCAv1(RigayaSettings::default()),
        EncoderSettings::Copy(CopySettings::default()),
    ]
}

#[test]
fn pill_badge_stays_single_line_in_narrow_wrapped_container() {
    let ctx = egui::Context::default();
    let mut badge_height = 0.0_f32;
    run_headless(&ctx, Vec2::new(400.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.set_max_width(120.0);
            ui.horizontal_wrapped(|ui| {
                let start_y = ui.cursor().top();
                let resp = ui.scope(|ui| {
                    pill_badge(ui, "CUDA / NVDEC: Yes", Color32::WHITE, Color32::DARK_GREEN);
                });
                badge_height = resp.response.rect.height().max(ui.cursor().bottom() - start_y);
            });
        });
    });
    assert!(
        badge_height > 0.0 && badge_height <= 28.0,
        "pill_badge wrapped vertically or stacked! height={badge_height}"
    );
}

#[test]
fn settings_dialog_renders_cleanly() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut open = true;
    let mut cfg = Config {
        max_concurrent_jobs: 2,
        ..Default::default()
    };
    let env = sample_env();

    // Warm-up frame so egui::Window finalizes its layout & clip rect
    let _ = run_headless(&ctx, Vec2::new(1280.0, 780.0), |ctx| {
        let _ = show_settings_dialog(ctx, &p, &mut open, &mut cfg, &env);
    });
    let output = run_headless(&ctx, Vec2::new(1280.0, 780.0), |ctx| {
        let _ = show_settings_dialog(ctx, &p, &mut open, &mut cfg, &env);
    });
    let texts = collect_texts(&output.shapes);
    assert!(
        texts.iter().any(|t| t.contains("CUDA / NVDEC")),
        "expected CUDA / NVDEC badge in settings dialog, got: {texts:?}"
    );
}

#[test]
fn status_panel_shows_error_banner_when_logs_empty() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut logs: Vec<String> = Vec::new();
    let mut hide_nal = false;
    let progress = ProgressMetrics::default();
    let err_msg = "Failed to start 'NVEncC64': program not found";
    let logs_dir = std::env::temp_dir();

    let output = run_headless(&ctx, Vec2::new(1200.0, 700.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = show_status_panel(
                ui,
                &p,
                &mut logs,
                &mut hide_nal,
                &progress,
                Some(err_msg),
                &logs_dir,
            );
        });
    });
    let texts = collect_texts(&output.shapes);
    assert!(
        texts.iter().any(|t| t.contains("NVEncC64")),
        "expected error message containing NVEncC64 to be rendered visibly"
    );
    assert!(
        texts.iter().any(|t| t.contains("Install Missing Tool")),
        "expected Install Missing Tool button for missing tool error"
    );
}

#[test]
fn all_30_encoder_quality_panels_render_without_panic() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let variants = all_30_encoder_settings();
    assert_eq!(variants.len(), 30, "expected all 30 EncoderSettings variants");

    for mut settings in variants {
        let name = settings.name();
        run_headless(&ctx, Vec2::new(1200.0, 800.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = show_quality_panel(ui, &p, &mut settings);
            });
        });
        assert_eq!(settings.name(), name);
    }
}

#[test]
fn all_main_panels_render_without_panic() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut cfg = Config::default();
    let env = sample_env();
    let mut video = sample_video();
    let mut queue = vec![sample_video()];
    queue[0].status.last_error = Some("Sample queue failure".to_string());
    let mut priority = ProcessPriority::Normal;
    let mut ignore_errors = false;
    let mut queue_paused = false;
    let mut after_done = AfterDoneAction::None;
    let cmds = vec![CommandSpec::new(
        vec!["ffmpeg".into(), "-i".into(), "in.mkv".into(), "out.mkv".into()],
        "test",
        "ffmpeg",
    )];

    run_headless(&ctx, Vec2::new(1280.0, 800.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let _ = show_audio_panel(ui, &p, &mut video);
                let _ = show_subtitle_panel(ui, &p, &mut video);
                let _ = show_data_panel(ui, &p, &mut video);
                let _ = show_cover_panel(ui, &p, &mut video);
                let _ = show_advanced_panel(ui, &p, &mut video);
                let _ = show_queue_panel(
                    ui,
                    &p,
                    &queue,
                    &mut priority,
                    &mut ignore_errors,
                    &mut queue_paused,
                    false,
                    false,
                    &mut after_done,
                );
                show_source_details(ui, &p, Some(&video));
                show_raw_commands(ui, &p, &cmds, Some("Sample cmd error"));
                show_debug_panel(ui, &p, &cfg, &env, Some(&video));
                let _ = &mut cfg;
            });
        });
    });
}

#[test]
fn top_workspace_does_not_spuriously_mark_dirty_every_frame() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut cfg = Config::default();
    let env = sample_env();
    let mut video = Some(sample_video());
    let mut draft_encoder = EncoderSettings::default();
    let mut top_tab = TopOptionsTab::Size;
    let mut out_dir = "C:/videos".to_string();
    let mut out_stem = "sample-out".to_string();
    let mut out_ext = ".mkv".to_string();
    let mut start_s = "0:00:00".to_string();
    let mut end_s = "0:02:00".to_string();
    let mut ct = 0;
    let mut cr = 0;
    let mut cb = 0;
    let mut cl = 0;
    let mut res_custom = String::new();
    let mut preview_ts = 0.0;

    // Warm-up frame
    let _ = run_headless(&ctx, Vec2::new(1280.0, 780.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let _ = show_top_workspace(
                ui,
                &p,
                &mut cfg,
                &env,
                &mut video,
                &mut draft_encoder,
                &mut top_tab,
                &mut out_dir,
                &mut out_stem,
                &mut out_ext,
                &mut start_s,
                &mut end_s,
                &mut ct,
                &mut cr,
                &mut cb,
                &mut cl,
                &mut res_custom,
                &mut preview_ts,
                None,
                false,
                false,
                false,
            );
        });
    });

    // Steady-state frame with no user input must NOT mark dirty
    let mut dirty_second = false;
    let _ = run_headless(&ctx, Vec2::new(1280.0, 780.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (_, d) = show_top_workspace(
                ui,
                &p,
                &mut cfg,
                &env,
                &mut video,
                &mut draft_encoder,
                &mut top_tab,
                &mut out_dir,
                &mut out_stem,
                &mut out_ext,
                &mut start_s,
                &mut end_s,
                &mut ct,
                &mut cr,
                &mut cb,
                &mut cl,
                &mut res_custom,
                &mut preview_ts,
                None,
                false,
                false,
                false,
            );
            dirty_second = d;
        });
    });
    assert!(
        !dirty_second,
        "top_workspace spuriously marked dirty = true on idle frame!"
    );
}

#[test]
fn all_dialogs_render_without_panic() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut cfg = Config::default();
    let env = sample_env();
    let mut video = sample_video();

    let mut open = true;
    let mut about_open = true;
    let mut changes_open = true;
    let mut confirm_open = true;
    let mut new_profile = "MyProfile".to_string();
    let mut concat_files = vec![PathBuf::from("a.mkv"), PathBuf::from("b.mkv")];
    let mut concat_err: Option<String> = None;
    let mut ct = 0;
    let mut cr = 0;
    let mut cb = 0;
    let mut cl = 0;
    let mut logs = vec!["[CMD] ffmpeg -version".to_string(), "[ERROR] boom".to_string()];
    let mut logs_state = LogsWindowState {
        open: true,
        ..Default::default()
    };
    let mut batch_files = vec![BatchFileEntry {
        path: PathBuf::from("C:/videos/a.mkv"),
        resolution: "1920x1080".to_string(),
        codec: "hevc".to_string(),
    }];
    let mut batch_out_dir = "C:/out".to_string();
    let statuses = vec![ToolStatus {
        id: ToolId::Ffmpeg,
        installed: true,
        path: Some(PathBuf::from("ffmpeg")),
        version: Some("9.1".to_string()),
        required: true,
        description: "FFmpeg multimedia framework",
    }];
    let mut lp_state = LargePreviewState {
        open: true,
        ..Default::default()
    };
    let mut preview_ts = 1.0;
    let mut ac_target = AudioConversionTarget {
        track_idx: 0,
        label: "Track 1".to_string(),
        codec: "aac".to_string(),
        profile: None,
        aq: Some(2),
        bitrate: "192k".to_string(),
        downmix: None,
    };
    let mut as_state = AudioSelectState {
        open: true,
        ..Default::default()
    };
    let mut disp_target = DispositionTarget {
        is_audio: true,
        track_idx: 0,
        label: "Track 1".to_string(),
        dispositions: BTreeMap::new(),
    };
    let history = vec![HistoryEntry {
        uuid: "hist-1".to_string(),
        source: "C:/videos/sample.mkv".to_string(),
        output: "C:/videos/sample-out.mkv".to_string(),
        encoder_name: "HEVC (x265)".to_string(),
        encoder_settings: EncoderSettings::default(),
        encoder_settings_summary: "CRF 20".to_string(),
        audio_summary: "1 track".to_string(),
        subtitle_summary: "1 track".to_string(),
        resolution: "1920x1080".to_string(),
        duration: 120.0,
        file_size: 1024 * 1024,
        completed_at: "2026-12-28T10:00:00Z".to_string(),
        thumbnail_filename: String::new(),
        success: true,
        encode_duration_secs: 10.5,
    }];
    let logs_dir = std::env::temp_dir();
    let cur_enc = EncoderSettings::default();

    run_headless(&ctx, Vec2::new(1400.0, 900.0), |ctx| {
        let _ = show_settings_dialog(ctx, &p, &mut open, &mut cfg, &env);
        show_profiles_dialog(ctx, &p, &mut open, &mut cfg, &mut new_profile, Some(&cur_enc));
        let _ = show_history_dialog(ctx, &p, &mut open, &history);
        let _ = show_concat_dialog(ctx, &p, &mut open, &mut concat_files, &mut concat_err);
        let _ = show_crop_editor(
            ctx,
            &p,
            &mut open,
            1920,
            1080,
            &mut ct,
            &mut cr,
            &mut cb,
            &mut cl,
            None,
        );
        show_logs_window(ctx, &p, &mut logs_state, &mut logs, &logs_dir);
        show_about_modal(ctx, &p, &mut about_open);
        show_changes_modal(ctx, &p, &mut changes_open);
        let _ = show_confirm_modal(ctx, &p, "Confirm", "Are you sure?", "OK", false);
        let _ = &mut confirm_open;
        let _ = show_multiple_files_dialog(
            ctx,
            &p,
            &mut open,
            &mut cfg,
            &mut batch_files,
            &mut batch_out_dir,
        );
        let _ = show_tools_dialog(ctx, &p, &mut open, &statuses, false, &logs, None);
        let _ = show_large_preview_dialog(
            ctx,
            &p,
            &mut lp_state,
            None,
            "Sample",
            1920,
            1080,
            120.0,
            &mut preview_ts,
        );
        let _ = show_audio_conversion_dialog(ctx, &p, &mut ac_target);
        let _ = show_audio_select_dialog(ctx, &p, &mut as_state, Some(&mut video));
        let _ = show_disposition_dialog(ctx, &p, &mut disp_target);
    });
}

#[test]
fn state_contracts_profile_batch_output_and_compose_path() {
    // compose_output_path honors batch_output_dir
    let p = compose_output_path("C:/batch_out", "clip_1", ".mkv").expect("path");
    assert_eq!(
        p.to_string_lossy().replace('\\', "/"),
        "C:/batch_out/clip_1.mkv"
    );

    // Profile round-trip retains all fields including advanced_options
    let profile = Profile {
        encoder: "HEVC (x265)".to_string(),
        auto_crop: true,
        fast_seek: false,
        rotate: 1,
        vertical_flip: true,
        horizontal_flip: false,
        copy_chapters: false,
        remove_metadata: true,
        remove_hdr: true,
        advanced_options: AdvancedOptions {
            denoise: Some("nlmeans".to_string()),
            brightness: Some("0.1".to_string()),
            ..Default::default()
        },
        ..Default::default()
    };
    let json = serde_json::to_string(&profile).expect("serialize profile");
    let loaded: Profile = serde_json::from_str(&json).expect("deserialize profile");
    assert!(loaded.auto_crop);
    assert!(!loaded.fast_seek);
    assert_eq!(loaded.rotate, 1);
    assert!(loaded.vertical_flip);
    assert!(loaded.remove_hdr);
    assert_eq!(loaded.advanced_options.denoise.as_deref(), Some("nlmeans"));
    assert_eq!(loaded.advanced_options.brightness.as_deref(), Some("0.1"));
}

#[test]
fn nvencc_quality_panel_shows_uhq_and_vsr_downscale_warnings() {
    use crate::panels::quality_panel::show_quality_panel_ext;
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut settings = EncoderSettings::NVEncCHevc(RigayaSettings {
        tune: "uhq".to_string(),
        rc_mode: "cqp".to_string(),
        b_frames: Some(2),
        vpp_resize_algo: "ngx-vsr".to_string(),
        ..Default::default()
    });
    let output = run_headless(&ctx, Vec2::new(1280.0, 800.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (changed, _) = show_quality_panel_ext(
                ui,
                &p,
                &mut settings,
                false,
                Some(((3840, 2160), (2560, 1440))),
            );
            assert!(!changed, "passive render must not report dirty");
        });
    });
    let texts = collect_texts(&output.shapes);
    assert!(
        texts.iter().any(|t| t.contains("QVBR")),
        "expected QVBR radio button in NVEncC panel"
    );
    assert!(
        texts.iter().any(|t| t.contains("--tune uhq")),
        "expected UHQ/CQP warning in NVEncC panel, got: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("RTX VSR is an upscaler")),
        "expected RTX VSR downscale warning in NVEncC panel, got: {texts:?}"
    );
}

#[test]
fn subtitle_panel_warns_for_mp4_incompatible_rigaya_tracks() {
    let ctx = egui::Context::default();
    let p = Palette::for_theme(Theme::Dark);
    let mut v = sample_video();
    v.video_settings.output_path = Some(PathBuf::from("output.mp4"));
    v.video_settings.video_encoder_settings = EncoderSettings::NVEncCHevc(RigayaSettings::default());
    v.subtitle_tracks = vec![SubtitleTrack {
        index: 2,
        enabled: true,
        long_name: "SubRip subtitle".to_string(),
        raw_info: Some(serde_json::json!({ "codec_name": "subrip" })),
        ..Default::default()
    }];
    let output = run_headless(&ctx, Vec2::new(1000.0, 600.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (changed, _) = show_subtitle_panel(ui, &p, &mut v);
            assert!(!changed, "passive render must not report dirty");
        });
    });
    let texts = collect_texts(&output.shapes);
    assert!(
        texts.iter().any(|t| t.contains("incompatible with MP4 direct copy")),
        "expected MP4 incompatible subtitle warning, got: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Skipped in MP4")),
        "expected Skipped in MP4 badge, got: {texts:?}"
    );
}
