use std::fs;
use std::path::Path;

use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use crate::config::Config;
use crate::models::history::{add_history_entry, build_settings_summary, HistoryEntry};
use crate::models::video::Video;
use crate::naming::{has_post_encode_placeholders, resolve_post_encode_variables};
use crate::probe::{probe_raw_json, render_thumbnail};

#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    pub exists: bool,
    pub file_size: u64,
    pub has_video_stream: bool,
    pub duration_secs: Option<f64>,
    pub warnings: Vec<String>,
}

/// Perform sanity checks on an encoded output file using optional ffprobe JSON.
pub fn validate_output(output_path: &Path, probe_data: Option<&Value>) -> ValidationReport {
    let mut report = ValidationReport::default();

    let Ok(meta) = fs::metadata(output_path) else {
        report.warnings.push(format!(
            "Output file does not exist: {}",
            output_path.display()
        ));
        return report;
    };
    report.exists = true;
    report.file_size = meta.len();

    if report.file_size < 1024 {
        report.warnings.push(format!(
            "Output file is suspiciously small ({} bytes)",
            report.file_size
        ));
    }

    let Some(data) = probe_data else {
        report
            .warnings
            .push("No ffprobe data available for output validation".to_string());
        return report;
    };

    if let Some(streams) = data.get("streams").and_then(Value::as_array) {
        report.has_video_stream = streams
            .iter()
            .any(|s| s.get("codec_type").and_then(Value::as_str) == Some("video"));
    }
    if !report.has_video_stream {
        report
            .warnings
            .push("No video stream found in output file".to_string());
    }

    if let Some(dur) = data
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| {
            d.as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| d.as_f64())
        })
    {
        report.duration_secs = Some(dur);
        if dur <= 0.0 {
            report
                .warnings
                .push("Output video duration is 0 or negative".to_string());
        }
    }

    report
}

/// Run validation, post-encode placeholder rename, and history recording for a completed encode.
pub fn post_encode_process(video: &mut Video, config: &Config) -> ValidationReport {
    let Some(output_path) = video.video_settings.output_path.clone() else {
        return ValidationReport {
            warnings: vec!["No output path configured".to_string()],
            ..ValidationReport::default()
        };
    };

    let probe_data = probe_raw_json(&config.ffprobe_executable(), &output_path).ok();
    let report = validate_output(&output_path, probe_data.as_ref());

    if let Some(stem) = output_path.file_stem().and_then(|s| s.to_str()) {
        if has_post_encode_placeholders(stem) {
            let new_stem = resolve_post_encode_variables(
                stem,
                &output_path,
                probe_data.as_ref(),
                video.status.encode_started_at,
                Some(Utc::now()),
            );
            if new_stem != stem {
                let ext = output_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| format!(".{e}"))
                    .unwrap_or_default();
                let parent = output_path.parent().unwrap_or_else(|| Path::new("."));
                let mut new_path = parent.join(format!("{new_stem}{ext}"));
                if new_path.exists() {
                    let suffix = &Uuid::new_v4().simple().to_string()[..4];
                    new_path = parent.join(format!("{new_stem}-{suffix}{ext}"));
                }
                if fs::rename(&output_path, &new_path).is_ok() {
                    video.video_settings.output_path = Some(new_path);
                }
            }
        }
    }

    if config.enable_history {
        let mut entry = create_history_entry(video, report.file_size, true);
        entry.thumbnail_filename = generate_history_thumbnail(video, config, &entry.uuid);
        let _ = add_history_entry(&config.history_file(), entry, config.history_max_items);
    }

    report
}

/// Record a failed encode in history with `success: false` and a best-effort thumbnail.
pub fn record_failed_encode(video: &Video, config: &Config) {
    if !config.enable_history {
        return;
    }
    let mut entry = create_history_entry(video, 0, false);
    entry.thumbnail_filename = generate_history_thumbnail(video, config, &entry.uuid);
    let _ = add_history_entry(&config.history_file(), entry, config.history_max_items);
}

fn generate_history_thumbnail(video: &Video, config: &Config, entry_uuid: &str) -> String {
    if !video.source.is_file() {
        return String::new();
    }
    let thumbs_dir = config.data_dir().join("history_thumbs");
    if fs::create_dir_all(&thumbs_dir).is_err() {
        return String::new();
    }
    let filename = format!("{entry_uuid}.jpg");
    let thumb_path = thumbs_dir.join(&filename);
    let start_time = if video.video_settings.start_time > 0.0 {
        video.video_settings.start_time
    } else if video.duration > 1.0 {
        (video.duration * 0.1).min(5.0)
    } else {
        0.0
    };
    let filters = vec!["-vf".to_string(), "scale=160:-1".to_string()];
    match render_thumbnail(
        config,
        &video.source,
        &thumb_path,
        &filters,
        start_time,
        video.video_settings.selected_track,
    ) {
        Ok(p) if p.exists() => filename,
        _ => String::new(),
    }
}

pub fn create_history_entry(video: &Video, file_size: u64, success: bool) -> HistoryEntry {
    let enc = &video.video_settings.video_encoder_settings;
    let audio_summary = video
        .audio_tracks
        .iter()
        .filter(|t| t.enabled)
        .map(|t| {
            let codec = if t.conversion_codec.is_empty() {
                t.codec.as_str()
            } else {
                t.conversion_codec.as_str()
            };
            format!("{} ({codec})", t.language)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let subtitle_summary = video
        .subtitle_tracks
        .iter()
        .filter(|t| t.enabled)
        .map(|t| format!("{} ({})", t.language, t.subtitle_type.as_str()))
        .collect::<Vec<_>>()
        .join(", ");

    let encode_duration_secs = video
        .status
        .encode_started_at
        .map(|s| (Utc::now() - s).num_seconds().max(0) as f64)
        .unwrap_or(0.0);

    HistoryEntry {
        uuid: Uuid::new_v4().to_string(),
        source: video.source.to_string_lossy().to_string(),
        output: video
            .video_settings
            .output_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        encoder_name: enc.name().to_string(),
        encoder_settings: enc.clone(),
        encoder_settings_summary: build_settings_summary(enc),
        audio_summary,
        subtitle_summary,
        resolution: format!("{}x{}", video.width(), video.height()),
        duration: video.duration,
        file_size,
        completed_at: Utc::now().to_rfc3339(),
        thumbnail_filename: String::new(),
        success,
        encode_duration_secs,
    }
}
