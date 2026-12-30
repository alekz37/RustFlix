use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use chrono::{DateTime, Local, Utc};
use regex::Regex;
use serde_json::Value;
use uuid::Uuid;

use crate::models::encoders::EncoderSettings;
use crate::models::video::Video;
use crate::path_utils::sanitize_filename_segment;
use crate::time::format_duration_hms_filesafe;

pub const MAX_FILENAME_PATH_LENGTH: usize = 250;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariablePhase {
    PreEncode,
    PostEncode,
}

#[derive(Debug, Clone, Copy)]
pub struct TemplateVariable {
    pub name: &'static str,
    pub description: &'static str,
    pub phase: VariablePhase,
    pub example: &'static str,
    pub placeholder: &'static str,
}

pub const PRE_ENCODE_VARIABLES: &[TemplateVariable] = &[
    TemplateVariable {
        name: "source",
        description: "Source filename stem",
        phase: VariablePhase::PreEncode,
        example: "MyMovie",
        placeholder: "",
    },
    TemplateVariable {
        name: "datetime",
        description: "ISO date+time (queue time)",
        phase: VariablePhase::PreEncode,
        example: "2026-02-13T14-30-00",
        placeholder: "",
    },
    TemplateVariable {
        name: "date",
        description: "Date only (queue time)",
        phase: VariablePhase::PreEncode,
        example: "2026-02-13",
        placeholder: "",
    },
    TemplateVariable {
        name: "time",
        description: "Time only (queue time)",
        phase: VariablePhase::PreEncode,
        example: "14-30-00",
        placeholder: "",
    },
    TemplateVariable {
        name: "rand_4",
        description: "4-char random hex",
        phase: VariablePhase::PreEncode,
        example: "a3f1",
        placeholder: "",
    },
    TemplateVariable {
        name: "rand_8",
        description: "8-char random hex",
        phase: VariablePhase::PreEncode,
        example: "a3f1b2c4",
        placeholder: "",
    },
    TemplateVariable {
        name: "profile",
        description: "Selected profile name",
        phase: VariablePhase::PreEncode,
        example: "1080p Film",
        placeholder: "",
    },
    TemplateVariable {
        name: "encoder",
        description: "Short encoder name",
        phase: VariablePhase::PreEncode,
        example: "x265",
        placeholder: "",
    },
    TemplateVariable {
        name: "codec",
        description: "Full codec name",
        phase: VariablePhase::PreEncode,
        example: "HEVC (x265)",
        placeholder: "",
    },
    TemplateVariable {
        name: "preset",
        description: "Encoder preset",
        phase: VariablePhase::PreEncode,
        example: "medium",
        placeholder: "",
    },
    TemplateVariable {
        name: "crf",
        description: "CRF/QP value",
        phase: VariablePhase::PreEncode,
        example: "22",
        placeholder: "",
    },
    TemplateVariable {
        name: "bitrate",
        description: "Target bitrate",
        phase: VariablePhase::PreEncode,
        example: "5000k",
        placeholder: "",
    },
    TemplateVariable {
        name: "pix_fmt",
        description: "Pixel format",
        phase: VariablePhase::PreEncode,
        example: "yuv420p10le",
        placeholder: "",
    },
    TemplateVariable {
        name: "resolution",
        description: "Output resolution",
        phase: VariablePhase::PreEncode,
        example: "1920x1080",
        placeholder: "",
    },
    TemplateVariable {
        name: "source_resolution",
        description: "Source resolution",
        phase: VariablePhase::PreEncode,
        example: "3840x2160",
        placeholder: "",
    },
    TemplateVariable {
        name: "source_duration",
        description: "Source duration",
        phase: VariablePhase::PreEncode,
        example: "01-23-45",
        placeholder: "",
    },
    TemplateVariable {
        name: "source_fps",
        description: "Source frame rate",
        phase: VariablePhase::PreEncode,
        example: "23.976",
        placeholder: "",
    },
    TemplateVariable {
        name: "source_codec",
        description: "Source video codec",
        phase: VariablePhase::PreEncode,
        example: "hevc",
        placeholder: "",
    },
    TemplateVariable {
        name: "source_bitrate",
        description: "Source overall bitrate",
        phase: VariablePhase::PreEncode,
        example: "45000k",
        placeholder: "",
    },
    TemplateVariable {
        name: "audio_codec",
        description: "First audio track codec",
        phase: VariablePhase::PreEncode,
        example: "aac",
        placeholder: "",
    },
    TemplateVariable {
        name: "audio_channels",
        description: "First audio channels",
        phase: VariablePhase::PreEncode,
        example: "5.1",
        placeholder: "",
    },
    TemplateVariable {
        name: "color_space",
        description: "Color space",
        phase: VariablePhase::PreEncode,
        example: "bt2020nc",
        placeholder: "",
    },
    TemplateVariable {
        name: "color_primaries",
        description: "Color primaries",
        phase: VariablePhase::PreEncode,
        example: "bt2020",
        placeholder: "",
    },
    TemplateVariable {
        name: "hdr",
        description: "HDR type or SDR",
        phase: VariablePhase::PreEncode,
        example: "HDR10",
        placeholder: "",
    },
];

pub const POST_ENCODE_VARIABLES: &[TemplateVariable] = &[
    TemplateVariable {
        name: "encode_time",
        description: "Encode duration",
        phase: VariablePhase::PostEncode,
        example: "00-15-32",
        placeholder: "FFETIME",
    },
    TemplateVariable {
        name: "encode_end",
        description: "Finish timestamp",
        phase: VariablePhase::PostEncode,
        example: "2026-02-13T14-45-32",
        placeholder: "FFEEND",
    },
    TemplateVariable {
        name: "filesize",
        description: "Human-readable size",
        phase: VariablePhase::PostEncode,
        example: "1.5GB",
        placeholder: "FFFSIZE",
    },
    TemplateVariable {
        name: "filesize_mb",
        description: "Size in MB",
        phase: VariablePhase::PostEncode,
        example: "1536",
        placeholder: "FFFSMB",
    },
    TemplateVariable {
        name: "video_bitrate",
        description: "Actual video bitrate",
        phase: VariablePhase::PostEncode,
        example: "4523k",
        placeholder: "FFVIDBIT",
    },
    TemplateVariable {
        name: "audio_bitrate",
        description: "Actual audio bitrate",
        phase: VariablePhase::PostEncode,
        example: "320k",
        placeholder: "FFAUDBIT",
    },
    TemplateVariable {
        name: "overall_bitrate",
        description: "Overall bitrate",
        phase: VariablePhase::PostEncode,
        example: "4843k",
        placeholder: "FFALLBIT",
    },
];

fn var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| match Regex::new(r"\{(\w+)\}") {
        Ok(r) => r,
        Err(_) => std::process::abort(),
    })
}

/// Replace `{var}` patterns in `template` using `variables`. Unknown variables remain untouched.
pub fn safe_format(template: &str, variables: &BTreeMap<&str, String>) -> String {
    var_regex()
        .replace_all(template, |caps: &regex::Captures<'_>| {
            let key = &caps[1];
            match variables.get(key) {
                Some(val) => val.clone(),
                None => caps[0].to_string(),
            }
        })
        .into_owned()
}

pub fn extract_short_encoder_name(full_name: &str) -> String {
    if let (Some(start), Some(end)) = (full_name.find('('), full_name.rfind(')')) {
        if end > start + 1 {
            return full_name[start + 1..end].to_string();
        }
    }
    full_name.replace(' ', "-")
}

fn format_bitrate(bps: u64) -> String {
    format!("{}k", bps / 1000)
}

fn format_filesize(size_bytes: u64) -> String {
    let b = size_bytes as f64;
    if size_bytes >= 1024 * 1024 * 1024 {
        format!("{:.1}GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if size_bytes >= 1024 * 1024 {
        format!("{:.1}MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.1}KB", b / 1024.0)
    }
}

fn channel_layout_label(channels: u32) -> String {
    match channels {
        1 => "mono".to_string(),
        2 => "stereo".to_string(),
        6 => "5.1".to_string(),
        8 => "7.1".to_string(),
        other => other.to_string(),
    }
}

fn eval_frame_rate(fr: &str) -> String {
    if fr.is_empty() {
        return "N-A".to_string();
    }
    if let Some((n, d)) = fr.split_once('/') {
        if let (Ok(num), Ok(den)) = (n.parse::<f64>(), d.parse::<f64>()) {
            if den > 0.0 {
                return format!("{:.3}", num / den);
            }
        }
    }
    fr.to_string()
}

pub fn resolve_pre_encode_variables(
    template: &str,
    source_path: &Path,
    video: Option<&Video>,
    encoder_settings: Option<&EncoderSettings>,
    profile_name: &str,
) -> String {
    let now = Local::now();
    let rand_hex = Uuid::new_v4().simple().to_string();
    let source_stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");

    let mut vars: BTreeMap<&str, String> = BTreeMap::new();
    vars.insert("source", source_stem.to_string());
    vars.insert("datetime", now.format("%Y-%m-%dT%H-%M-%S").to_string());
    vars.insert("date", now.format("%Y-%m-%d").to_string());
    vars.insert("time", now.format("%H-%M-%S").to_string());
    vars.insert("rand_4", rand_hex[..4].to_string());
    vars.insert("rand_8", rand_hex[..8].to_string());
    vars.insert(
        "profile",
        if profile_name.is_empty() {
            "N-A".to_string()
        } else {
            profile_name.to_string()
        },
    );

    if let Some(enc) = encoder_settings {
        let full = enc.name();
        vars.insert("codec", full.to_string());
        vars.insert("encoder", extract_short_encoder_name(full));
        vars.insert("preset", enc.preset_display());
        vars.insert(
            "crf",
            enc.crf_or_qp_display().unwrap_or_else(|| "N-A".to_string()),
        );
        vars.insert(
            "bitrate",
            enc.bitrate_display().unwrap_or_else(|| "N-A".to_string()),
        );
        vars.insert("pix_fmt", enc.pix_fmt().to_string());
    } else {
        for key in ["encoder", "codec", "preset", "crf", "bitrate", "pix_fmt"] {
            vars.insert(key, "N-A".to_string());
        }
    }

    if let Some(v) = video {
        vars.insert("source_resolution", format!("{}x{}", v.width(), v.height()));
        vars.insert(
            "source_duration",
            if v.duration > 0.0 {
                format_duration_hms_filesafe(v.duration)
            } else {
                "N-A".to_string()
            },
        );
        vars.insert("source_fps", eval_frame_rate(v.frame_rate().unwrap_or("")));
        vars.insert("color_space", v.color_space().unwrap_or("N-A").to_string());
        vars.insert(
            "color_primaries",
            v.color_primaries().unwrap_or("N-A").to_string(),
        );
        vars.insert("hdr", v.hdr_type().to_string());
        vars.insert(
            "source_codec",
            v.current_video_stream()
                .and_then(|s| s.get("codec_name"))
                .and_then(Value::as_str)
                .unwrap_or("N-A")
                .to_string(),
        );
        let source_br = v
            .format
            .get("bit_rate")
            .and_then(|b| {
                b.as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .or_else(|| b.as_u64())
            })
            .map(format_bitrate)
            .unwrap_or_else(|| "N-A".to_string());
        vars.insert("source_bitrate", source_br);

        if let Some(audio) = v.streams.audio.first() {
            vars.insert(
                "audio_codec",
                audio
                    .get("codec_name")
                    .and_then(Value::as_str)
                    .unwrap_or("N-A")
                    .to_string(),
            );
            let ch = audio.get("channels").and_then(Value::as_u64).unwrap_or(0) as u32;
            vars.insert("audio_channels", channel_layout_label(ch));
        } else {
            vars.insert("audio_codec", "N-A".to_string());
            vars.insert("audio_channels", "N-A".to_string());
        }

        let res = match v.output_dimensions() {
            Some((w, h)) => format!("{w}x{h}"),
            None => format!("{}x{}", v.cropped_width(), v.cropped_height()),
        };
        vars.insert("resolution", res);
    } else {
        for key in [
            "source_resolution",
            "source_duration",
            "source_fps",
            "source_codec",
            "source_bitrate",
            "audio_codec",
            "audio_channels",
            "color_space",
            "color_primaries",
            "hdr",
            "resolution",
        ] {
            vars.insert(key, "N-A".to_string());
        }
    }

    // Sanitize all pre-encode values for filesystem safety.
    for val in vars.values_mut() {
        *val = sanitize_filename_segment(val, "-");
    }

    // Insert filesystem-safe placeholders for post-encode variables.
    for var in POST_ENCODE_VARIABLES {
        vars.insert(var.name, var.placeholder.to_string());
    }

    safe_format(template, &vars)
}

pub fn has_post_encode_placeholders(filename: &str) -> bool {
    POST_ENCODE_VARIABLES
        .iter()
        .any(|var| filename.contains(var.placeholder))
}

pub fn resolve_post_encode_variables(
    filename: &str,
    output_path: &Path,
    probe_data: Option<&Value>,
    encode_start: Option<DateTime<Utc>>,
    encode_end: Option<DateTime<Utc>>,
) -> String {
    let end = encode_end.unwrap_or_else(Utc::now);
    let encode_time = match encode_start {
        Some(start) => {
            let secs = (end - start).num_seconds().max(0) as f64;
            format_duration_hms_filesafe(secs)
        }
        None => "N-A".to_string(),
    };
    let encode_end_str = end
        .with_timezone(&Local)
        .format("%Y-%m-%dT%H-%M-%S")
        .to_string();

    let (filesize, filesize_mb) = match fs::metadata(output_path) {
        Ok(meta) => {
            let size = meta.len();
            (format_filesize(size), (size / (1024 * 1024)).to_string())
        }
        Err(_) => ("N-A".to_string(), "N-A".to_string()),
    };

    let mut overall_br = "N-A".to_string();
    let mut video_br = "N-A".to_string();
    let mut audio_br = "N-A".to_string();

    if let Some(data) = probe_data {
        if let Some(bps) = data
            .get("format")
            .and_then(|f| f.get("bit_rate"))
            .and_then(|b| {
                b.as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .or_else(|| b.as_u64())
            })
        {
            overall_br = format_bitrate(bps);
        }
        if let Some(streams) = data.get("streams").and_then(Value::as_array) {
            for s in streams {
                let ctype = s.get("codec_type").and_then(Value::as_str).unwrap_or("");
                let bps = s.get("bit_rate").and_then(|b| {
                    b.as_str()
                        .and_then(|x| x.parse::<u64>().ok())
                        .or_else(|| b.as_u64())
                });
                if let Some(b) = bps {
                    if ctype == "video" && video_br == "N-A" {
                        video_br = format_bitrate(b);
                    } else if ctype == "audio" && audio_br == "N-A" {
                        audio_br = format_bitrate(b);
                    }
                }
            }
        }
    }

    let mut result = filename.to_string();
    result = result.replace("FFETIME", &sanitize_filename_segment(&encode_time, "-"));
    result = result.replace("FFEEND", &sanitize_filename_segment(&encode_end_str, "-"));
    result = result.replace("FFFSIZE", &sanitize_filename_segment(&filesize, "-"));
    result = result.replace("FFFSMB", &filesize_mb);
    result = result.replace("FFVIDBIT", &video_br);
    result = result.replace("FFAUDBIT", &audio_br);
    result = result.replace("FFALLBIT", &overall_br);
    result
}

pub fn generate_preview(template: &str) -> String {
    let mut vars = BTreeMap::new();
    for var in PRE_ENCODE_VARIABLES
        .iter()
        .chain(POST_ENCODE_VARIABLES.iter())
    {
        vars.insert(var.name, var.example.to_string());
    }
    safe_format(template, &vars)
}

pub fn validate_template(template: &str) -> std::result::Result<(), String> {
    if template.trim().is_empty() {
        return Err("Template cannot be empty".to_string());
    }
    let mut unknown = Vec::new();
    for caps in var_regex().captures_iter(template) {
        let name = &caps[1];
        let known = PRE_ENCODE_VARIABLES
            .iter()
            .chain(POST_ENCODE_VARIABLES.iter())
            .any(|v| v.name == name);
        if !known {
            unknown.push(format!("{{{name}}}"));
        }
    }
    if !unknown.is_empty() {
        return Err(format!("Unknown variable(s): {}", unknown.join(", ")));
    }
    Ok(())
}

/// Truncate the filename stem so the full path stays within `MAX_FILENAME_PATH_LENGTH`.
pub fn truncate_filename(name: &str, directory: &str, extension: &str) -> (String, bool) {
    let overhead = directory.len() + 1 + extension.len();
    let max_len = MAX_FILENAME_PATH_LENGTH.saturating_sub(overhead).max(10);
    if name.chars().count() <= max_len {
        return (name.to_string(), false);
    }
    let truncated: String = name.chars().take(max_len).collect();
    (truncated, true)
}
