use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

use crate::config::{Config, EnvironmentInfo};
use crate::error::{FerrumError, Result};
use crate::models::tracks::{AudioTrack, DataTrack, SubtitleKind, SubtitleTrack};
use crate::models::video::{Crop, Hdr10Stream, MasteringDisplayData, Streams, Video};
use crate::path_utils::null_device;

/// Guess bit depth from an FFmpeg pixel format name and optional `color_primaries`.
pub fn guess_bit_depth(pix_fmt: &str, color_primaries: Option<&str>) -> u8 {
    let eight = [
        "bgr0", "bgra", "gbrp", "gray", "monob", "monow", "nv12", "nv12m", "nv16", "nv20le",
        "nv21", "pal8", "rgb24", "rgb48le", "rgba", "rgba64le", "ya8", "yuv410p", "yuv411p",
        "yuv420p", "yuv422p", "yuv440p", "yuv444p", "yuva420p", "yuva422p", "yuva444p",
    ];
    let ten = [
        "yuv420p10le",
        "yuv422p10le",
        "yuv444p10le",
        "gbrp10le",
        "gray10le",
        "p010le",
    ];
    let twelve = [
        "yuv420p12le",
        "yuv422p12le",
        "yuv444p12le",
        "gbrp12le",
        "gray12le",
    ];

    if eight.contains(&pix_fmt) {
        return 8;
    }
    if ten.contains(&pix_fmt) {
        return 10;
    }
    if twelve.contains(&pix_fmt) {
        return 12;
    }
    if let Some(cp) = color_primaries {
        if cp.starts_with("bt2020") {
            return 10;
        }
    }
    8
}

/// Parse a concat demuxer filename using FFmpeg's quoting rules (single quotes, backslash escapes).
pub fn unquote_concat_value(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        return trimmed[1..trimmed.len() - 1].to_string();
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut quoted = false;
    let mut chars = trimmed.chars();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '\'' {
                quoted = false;
            } else {
                out.push(ch);
            }
        } else if ch == '\'' {
            quoted = true;
        } else if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Parse all `file ...` entries from a concat text file, resolving relative paths against the file's directory.
pub fn get_all_concat_items(concat_file: &Path) -> Result<Vec<PathBuf>> {
    let content = fs::read_to_string(concat_file)?;
    let list_dir = concat_file.parent().unwrap_or_else(|| Path::new("."));
    let mut items = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("file")
            .filter(|r| r.chars().next().map(|c| c.is_whitespace()).unwrap_or(false))
        {
            let mut filename = PathBuf::from(unquote_concat_value(rest));
            if !filename.is_absolute() {
                filename = list_dir.join(filename);
            }
            if !filename.exists() {
                return Err(FerrumError::InvalidVideo(format!(
                    "Concat item does not exist: {}",
                    filename.display()
                )));
            }
            items.push(filename);
        }
    }
    if items.is_empty() {
        return Err(FerrumError::InvalidVideo(
            "Concat file must contain at least one `file` entry".to_string(),
        ));
    }
    Ok(items)
}

/// Create a `Command` that suppresses console windows on Windows.
fn new_hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Execute a short command capturing UTF-8 stdout and stderr.
fn run_capture(program: &str, args: &[&str]) -> Result<(Option<i32>, String, String)> {
    let output = new_hidden_command(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| FerrumError::ProcessSpawn {
            program: program.to_string(),
            message: e.to_string(),
        })?;
    Ok((
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// Discover FFmpeg/FFprobe versions, build flags, available encoders, OpenCL/CUDA support, and GPUs.
/// Runs all independent probes in parallel via `std::thread::scope` for faster startup.
pub fn detect_environment(config: &Config) -> EnvironmentInfo {
    let mut info = EnvironmentInfo::default();
    let ffmpeg = config.ffmpeg_executable();
    let ffprobe = config.ffprobe_executable();
    let cached_opencl = config.opencl_support;

    let (ff_ver_res, fp_ver_res, enc_res, opencl_res, cuda_res, gpus_res) =
        std::thread::scope(|s| {
            let h_ff = s.spawn(|| run_capture(&ffmpeg, &["-version"]));
            let h_fp = s.spawn(|| run_capture(&ffprobe, &["-version"]));
            let h_enc = s.spawn(|| run_capture(&ffmpeg, &["-hide_banner", "-encoders"]));
            let h_ocl = s.spawn(|| {
                if let Some(cached) = cached_opencl {
                    Ok(cached)
                } else {
                    run_capture(
                        &ffmpeg,
                        &[
                            "-hide_banner",
                            "-loglevel",
                            "error",
                            "-init_hw_device",
                            "opencl:0.0",
                            "-h",
                        ],
                    )
                    .map(|(code, _stdout, _stderr)| code == Some(0))
                }
            });
            let h_cuda = s.spawn(|| {
                run_capture(
                    &ffmpeg,
                    &[
                        "-hide_banner",
                        "-loglevel",
                        "error",
                        "-init_hw_device",
                        "cuda",
                        "-h",
                    ],
                )
                .map(|(code, _stdout, _stderr)| code == Some(0))
            });
            let h_gpu = s.spawn(crate::gpu_detect::detect_gpus);
            (
                h_ff.join().unwrap_or_else(|_| {
                    Err(FerrumError::ProcessSpawn {
                        program: ffmpeg.clone(),
                        message: "probe thread panicked".to_string(),
                    })
                }),
                h_fp.join().unwrap_or_else(|_| {
                    Err(FerrumError::ProcessSpawn {
                        program: ffprobe.clone(),
                        message: "probe thread panicked".to_string(),
                    })
                }),
                h_enc.join().unwrap_or_else(|_| {
                    Err(FerrumError::ProcessSpawn {
                        program: ffmpeg.clone(),
                        message: "encoders thread panicked".to_string(),
                    })
                }),
                h_ocl.join().unwrap_or(Ok(false)),
                h_cuda.join().unwrap_or(Ok(false)),
                h_gpu.join().unwrap_or_default(),
            )
        });

    info.gpus = gpus_res;
    info.has_nvidia_gpu = info
        .gpus
        .iter()
        .any(|g| g.vendor == crate::gpu_detect::GpuVendor::Nvidia);
    info.supports_dual_nvenc = crate::gpu_detect::has_dual_nvenc(&info.gpus);

    match ff_ver_res {
        Ok((code, stdout, stderr)) => {
            if stdout.contains("ffmpeg version") {
                info.ffmpeg_found = true;
                if let Some(first_line) = stdout.lines().next() {
                    if let Some(ver) = first_line.split_whitespace().nth(2) {
                        info.ffmpeg_version = ver.to_string();
                    }
                }
                for line in stdout.lines() {
                    if let Some(cfg) = line.strip_prefix("configuration: ") {
                        info.ffmpeg_config = cfg
                            .split_whitespace()
                            .filter_map(|flag| {
                                flag.strip_prefix("--enable-").map(ToString::to_string)
                            })
                            .collect();
                    } else if line.trim_start().starts_with("libavcodec") {
                        if let Some(major) = line.split_whitespace().nth(1) {
                            let clean = major.trim_end_matches('.');
                            if let Ok(v) = clean.parse::<u32>() {
                                info.libavcodec_version = v;
                            }
                        }
                    }
                }
            } else {
                info.error_message = Some(format!(
                    "FFmpeg returned code {code:?} without valid version output: {stderr}"
                ));
            }
        }
        Err(err) => {
            info.error_message = Some(format!("FFmpeg not found: {err}"));
        }
    }

    if let Ok((_code, stdout, _stderr)) = fp_ver_res {
        if stdout.contains("ffprobe version") {
            info.ffprobe_found = true;
            if let Some(first_line) = stdout.lines().next() {
                if let Some(ver) = first_line.split_whitespace().nth(2) {
                    info.ffprobe_version = ver.to_string();
                }
            }
        }
    }

    if info.ffmpeg_found {
        if let Ok((_code, stdout, _stderr)) = enc_res {
            let mut started = false;
            for line in stdout.lines() {
                if !started {
                    if line.starts_with(" ------") {
                        started = true;
                    }
                    continue;
                }
                let trimmed = line.trim();
                if let Some(name) = trimmed.split_whitespace().nth(1) {
                    if trimmed.starts_with('V') {
                        info.video_encoders.push(name.to_string());
                    } else if trimmed.starts_with('A') {
                        info.audio_encoders.push(name.to_string());
                    }
                }
            }
        }

        if let Ok(has_opencl) = opencl_res {
            info.opencl_support = has_opencl;
        }
        if let Ok(cuda_ok) = cuda_res {
            info.cuda_runtime_ok = cuda_ok;
        }
    }

    info
}

/// Run `ffprobe` on a media file and return the raw parsed JSON object.
pub fn probe_raw_json(ffprobe_exe: &str, file: &Path) -> Result<Value> {
    let file_str = file.to_string_lossy().to_string();
    let (code, stdout, stderr) = run_capture(
        ffprobe_exe,
        &[
            "-v",
            "quiet",
            "-loglevel",
            "panic",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &file_str,
        ],
    )?;

    let trimmed = stdout.trim();
    if code != Some(0) && !trimmed.starts_with('{') {
        return Err(FerrumError::ProbeFailed {
            path: file.to_path_buf(),
            message: format!("exit code {code:?}: {stderr}"),
        });
    }
    if trimmed.is_empty() || trimmed == "{}" {
        return Err(FerrumError::ProbeFailed {
            path: file.to_path_buf(),
            message: format!("Empty output from ffprobe: {stderr}"),
        });
    }

    let value: Value = serde_json::from_str(trimmed).map_err(|e| FerrumError::ProbeFailed {
        path: file.to_path_buf(),
        message: format!("Invalid JSON from ffprobe: {e}"),
    })?;
    Ok(value)
}

/// Convert raw `side_data_list` entries into `(MasteringDisplayData, optional_cll)`.
pub fn convert_mastering_display(
    side_data_list: &[Value],
) -> Result<(Option<MasteringDisplayData>, Option<String>)> {
    fn scale_rational(item: &Value, key: &str, base: u64) -> Result<u32> {
        let raw = item.get(key).and_then(Value::as_str).unwrap_or("0/0");
        let (num_s, den_s) = raw.split_once('/').ok_or_else(|| {
            FerrumError::InvalidVideo(format!("Could not parse HDR value {raw} for {key}"))
        })?;
        let upper: f64 = num_s.trim().parse().map_err(|_| {
            FerrumError::InvalidVideo(format!("Invalid HDR numerator {num_s} for {key}"))
        })?;
        let lower: f64 = den_s.trim().parse().map_err(|_| {
            FerrumError::InvalidVideo(format!("Invalid HDR denominator {den_s} for {key}"))
        })?;
        if lower <= 0.0 {
            return Err(FerrumError::InvalidVideo(format!(
                "HDR denominator out of range for {key}: {raw}"
            )));
        }
        let scaled = if (lower - base as f64).abs() > f64::EPSILON {
            upper * (base as f64 / lower)
        } else {
            upper
        };
        let value = scaled as i64;
        if value < 0 || value > u32::MAX as i64 {
            return Err(FerrumError::InvalidVideo(format!(
                "HDR value out of u32 range for {key}: {value}"
            )));
        }
        Ok(value as u32)
    }

    let mut master_display = None;
    let mut cll = None;

    for item in side_data_list {
        let side_type = item
            .get("side_data_type")
            .and_then(Value::as_str)
            .unwrap_or("");
        if side_type == "Mastering display metadata" {
            let red = format!(
                "({},{})",
                scale_rational(item, "red_x", 50_000)?,
                scale_rational(item, "red_y", 50_000)?
            );
            let green = format!(
                "({},{})",
                scale_rational(item, "green_x", 50_000)?,
                scale_rational(item, "green_y", 50_000)?
            );
            let blue = format!(
                "({},{})",
                scale_rational(item, "blue_x", 50_000)?,
                scale_rational(item, "blue_y", 50_000)?
            );
            let white = format!(
                "({},{})",
                scale_rational(item, "white_point_x", 50_000)?,
                scale_rational(item, "white_point_y", 50_000)?
            );
            let luminance = format!(
                "({},{})",
                scale_rational(item, "max_luminance", 10_000)?,
                scale_rational(item, "min_luminance", 10_000)?
            );
            master_display = Some(MasteringDisplayData {
                red,
                green,
                blue,
                white,
                luminance,
            });
        } else if side_type == "Content light level metadata" {
            let max_c = item.get("max_content").and_then(Value::as_u64).unwrap_or(0);
            let max_a = item.get("max_average").and_then(Value::as_u64).unwrap_or(0);
            cll = Some(format!("{max_c},{max_a}"));
        }
    }

    Ok((master_display, cll))
}

fn parse_dispositions(stream: &Value) -> BTreeMap<String, bool> {
    let mut map = BTreeMap::new();
    if let Some(obj) = stream.get("disposition").and_then(Value::as_object) {
        for (k, v) in obj {
            let enabled = v.as_i64().unwrap_or(0) != 0 || v.as_bool().unwrap_or(false);
            if enabled {
                map.insert(k.clone(), true);
            }
        }
    }
    map
}

/// Build a `Video` model from raw `ffprobe` JSON output.
pub fn parse_probe_json(
    data: &Value,
    source: PathBuf,
    work_path: PathBuf,
    concat: bool,
) -> Result<Video> {
    let raw_streams = data
        .get("streams")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            FerrumError::InvalidVideo("No `streams` array in ffprobe output".to_string())
        })?;

    let mut streams = Streams::default();

    for stream in raw_streams {
        let codec_type = stream
            .get("codec_type")
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_attached_pic = stream
            .get("disposition")
            .and_then(|d| d.get("attached_pic"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
            != 0;
        let is_image_mime = stream
            .get("tags")
            .and_then(|t| t.get("MIMETYPE").or_else(|| t.get("mimetype")))
            .and_then(Value::as_str)
            .map(|m| m.starts_with("image"))
            .unwrap_or(false);

        if codec_type == "video" && (is_attached_pic || is_image_mime) {
            streams.attachment.push(stream.clone());
        } else {
            match codec_type {
                "video" => {
                    let mut cloned = stream.clone();
                    let bit_depth = cloned
                        .get("bits_per_raw_sample")
                        .and_then(|v| {
                            v.as_str()
                                .and_then(|s| s.parse::<u8>().ok())
                                .or_else(|| v.as_u64().map(|n| n as u8))
                        })
                        .unwrap_or_else(|| {
                            let pix = cloned.get("pix_fmt").and_then(Value::as_str).unwrap_or("");
                            let cp = cloned.get("color_primaries").and_then(Value::as_str);
                            guess_bit_depth(pix, cp)
                        });
                    if let Some(obj) = cloned.as_object_mut() {
                        obj.insert("bit_depth".to_string(), Value::from(bit_depth));
                    }
                    streams.video.push(cloned);
                }
                "audio" => streams.audio.push(stream.clone()),
                "subtitle" => streams.subtitle.push(stream.clone()),
                "attachment" => streams.attachment.push(stream.clone()),
                "data" => streams.data.push(stream.clone()),
                _ => {}
            }
        }
    }

    if streams.video.is_empty() {
        return Err(FerrumError::InvalidVideo(
            "No video streams detected in source file".to_string(),
        ));
    }

    let first_video_index = streams.video[0]
        .get("index")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;

    let format = data.get("format").cloned().unwrap_or(Value::Null);
    let duration = format
        .get("duration")
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| v.as_f64())
        })
        .unwrap_or(0.0);

    let mut video = Video::new(source, work_path);
    video.concat = concat;
    video.duration = duration;
    video.format = format;
    video.video_settings.selected_track = first_video_index;

    // Extract HDR10 metadata directly present in stream side_data_list.
    for vstream in &streams.video {
        let idx = vstream.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
        if let Some(list) = vstream.get("side_data_list").and_then(Value::as_array) {
            if let Ok((Some(md), cll)) = convert_mastering_display(list) {
                video.hdr10_streams.push(Hdr10Stream {
                    index: idx,
                    master_display: md,
                    cll,
                });
            }
        }
    }

    // Build initial audio tracks.
    for (outdex, astream) in streams.audio.iter().enumerate() {
        let index = astream
            .get("index")
            .and_then(Value::as_u64)
            .unwrap_or(outdex as u64) as usize;
        let codec = astream
            .get("codec_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let channels = astream.get("channels").and_then(Value::as_u64).unwrap_or(2) as u32;
        let channel_layout = astream
            .get("channel_layout")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let tags = astream.get("tags");
        let language = tags
            .and_then(|t| t.get("language"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let title = tags
            .and_then(|t| t.get("title").or_else(|| t.get("TITLE")))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let profile = astream
            .get("profile")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let friendly_info = format!(
            "{index}: {codec} {channels}ch{}",
            if language.is_empty() {
                String::new()
            } else {
                format!(" ({language})")
            }
        );

        video.audio_tracks.push(AudioTrack {
            index,
            outdex: outdex + 1,
            codec,
            title,
            language,
            profile,
            enabled: true,
            original: true,
            channels,
            channel_layout,
            friendly_info,
            raw_info: Some(astream.clone()),
            dispositions: parse_dispositions(astream),
            ..AudioTrack::default()
        });
    }

    // Build initial subtitle tracks.
    let audio_count = video.audio_tracks.len();
    for (i, sstream) in streams.subtitle.iter().enumerate() {
        let index = sstream
            .get("index")
            .and_then(Value::as_u64)
            .unwrap_or(i as u64) as usize;
        let codec = sstream
            .get("codec_name")
            .and_then(Value::as_str)
            .unwrap_or("");
        let long_name = sstream
            .get("codec_long_name")
            .and_then(Value::as_str)
            .unwrap_or(codec)
            .to_string();
        let tags = sstream.get("tags");
        let language = tags
            .and_then(|t| t.get("language"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let title = tags
            .and_then(|t| t.get("title").or_else(|| t.get("TITLE")))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        video.subtitle_tracks.push(SubtitleTrack {
            index,
            outdex: 1 + audio_count + i,
            language,
            title,
            subtitle_type: SubtitleKind::from_codec_name(codec),
            dispositions: parse_dispositions(sstream),
            enabled: true,
            long_name,
            raw_info: Some(sstream.clone()),
            ..SubtitleTrack::default()
        });
    }

    // Build initial data tracks (skip attached_pic cover art which belongs to attachment_tracks).
    let sub_count = video.subtitle_tracks.len();
    for (next_data_outdex, dstream) in (1 + audio_count + sub_count..).zip(streams.data.iter()) {
        let index = dstream.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
        let codec_name = dstream
            .get("codec_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let title = dstream
            .get("tags")
            .and_then(|t| t.get("title").or_else(|| t.get("handler_name")))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        video.data_tracks.push(DataTrack {
            index,
            outdex: next_data_outdex,
            enabled: true,
            codec_name: codec_name.clone(),
            codec_type: "data".to_string(),
            title: title.clone(),
            friendly_info: format!("{index}: data ({codec_name}) {title}"),
            raw_info: Some(dstream.clone()),
            ..DataTrack::default()
        });
    }

    video.streams = streams;
    Ok(video)
}

/// Probe a video file (or concat text file) and populate a `Video` struct.
pub fn probe_video(config: &Config, source: &Path, work_path: PathBuf) -> Result<Video> {
    let is_concat = source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_lowercase().as_str(), "txt" | "concat"))
        .unwrap_or(false);
    let probe_target = if is_concat {
        let items = get_all_concat_items(source)?;
        items[0].clone()
    } else {
        source.to_path_buf()
    };
    let raw = probe_raw_json(&config.ffprobe_executable(), &probe_target)?;
    let mut video = parse_probe_json(&raw, source.to_path_buf(), work_path, is_concat)?;

    // Single-pass frame-level HDR10 & HDR10+ probe (skipped for 8-bit SDR streams).
    parse_hdr_and_hdr10plus_frames(&config.ffprobe_executable(), &probe_target, &mut video);

    Ok(video)
}

fn parse_hdr_and_hdr10plus_frames(ffprobe_exe: &str, source: &Path, video: &mut Video) {
    let need_hdr10 = video.hdr10_streams.is_empty();
    let source_str = source.to_string_lossy().to_string();
    for vstream in &video.streams.video {
        let bit_depth = vstream
            .get("bit_depth")
            .and_then(Value::as_u64)
            .unwrap_or(8);
        let primaries = vstream
            .get("color_primaries")
            .and_then(Value::as_str)
            .unwrap_or("");
        // Skip expensive frame decoding for standard 8-bit SDR streams.
        if bit_depth <= 8 && !primaries.starts_with("bt2020") {
            continue;
        }

        let idx = vstream.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
        let idx_str = idx.to_string();
        if let Ok((_code, stdout, _stderr)) = run_capture(
            ffprobe_exe,
            &[
                "-loglevel",
                "panic",
                "-select_streams",
                &idx_str,
                "-print_format",
                "json",
                "-show_frames",
                "-read_intervals",
                "%+#1",
                "-show_entries",
                "frame=color_space,color_primaries,color_transfer,side_data_list,pix_fmt",
                &source_str,
            ],
        ) {
            if let Ok(parsed) = serde_json::from_str::<Value>(&stdout) {
                if let Some(frames) = parsed.get("frames").and_then(Value::as_array) {
                    if need_hdr10 {
                        if let Some(frame) = frames.first() {
                            if let Some(list) =
                                frame.get("side_data_list").and_then(Value::as_array)
                            {
                                if let Ok((Some(md), cll)) = convert_mastering_display(list) {
                                    video.hdr10_streams.push(Hdr10Stream {
                                        index: idx,
                                        master_display: md,
                                        cll,
                                    });
                                }
                            }
                        }
                    }
                    let has_hdr10_plus = frames.iter().any(|frame| {
                        frame
                            .get("side_data_list")
                            .and_then(Value::as_array)
                            .map(|list| {
                                list.iter().any(|sd| {
                                    sd.get("side_data_type")
                                        .and_then(Value::as_str)
                                        .map(|s| s.contains("HDR10+"))
                                        .unwrap_or(false)
                                })
                            })
                            .unwrap_or(false)
                    });
                    if has_hdr10_plus && !video.hdr10_plus.contains(&idx) {
                        video.hdr10_plus.push(idx);
                    }
                }
            }
        }
    }
}

/// Parse FFmpeg `cropdetect` stderr output and return the union crop rectangle.
/// Discards invalid/negative detections (e.g. fully black frames) and never over-crops mixed content.
pub fn parse_cropdetect_output(stderr: &str, video_width: u32, video_height: u32) -> Option<Crop> {
    let mut detections: Vec<(u32, u32, u32, u32)> = Vec::new();
    for line in stderr.lines() {
        if !line.starts_with("[Parsed_cropdetect") {
            continue;
        }
        let Some(crop_part) = line.rsplit('=').next() else {
            continue;
        };
        let parts: Vec<&str> = crop_part.trim().split(':').collect();
        if parts.len() != 4 {
            continue;
        }
        let Ok(w) = parts[0].parse::<i64>() else {
            continue;
        };
        let Ok(h) = parts[1].parse::<i64>() else {
            continue;
        };
        let Ok(x) = parts[2].parse::<i64>() else {
            continue;
        };
        let Ok(y) = parts[3].parse::<i64>() else {
            continue;
        };
        if w <= 0 || h <= 0 || x < 0 || y < 0 {
            continue;
        }
        detections.push((w as u32, h as u32, x as u32, y as u32));
    }

    if detections.is_empty() {
        return None;
    }

    let left = detections.iter().map(|d| d.2).min()?;
    let top = detections.iter().map(|d| d.3).min()?;
    let content_right = detections.iter().map(|d| d.2.saturating_add(d.0)).max()?;
    let content_bottom = detections.iter().map(|d| d.3.saturating_add(d.1)).max()?;

    if content_right > video_width || content_bottom > video_height {
        return None;
    }

    let right = video_width - content_right;
    let bottom = video_height - content_bottom;
    Crop::from_margins(video_width, video_height, top, right, bottom, left)
}

/// Run FFmpeg `cropdetect=round=2` at a given timestamp.
pub fn run_auto_crop(
    config: &Config,
    source: &Path,
    video_width: u32,
    video_height: u32,
    input_track: usize,
    start_time: f64,
) -> Result<Option<Crop>> {
    run_auto_crop_fast(
        config,
        source,
        video_width,
        video_height,
        input_track,
        start_time,
        false,
    )
}

/// Run FFmpeg `cropdetect=round=2` with optional NVDEC CUDA acceleration and CPU fallback.
pub fn run_auto_crop_fast(
    config: &Config,
    source: &Path,
    video_width: u32,
    video_height: u32,
    input_track: usize,
    start_time: f64,
    use_cuda: bool,
) -> Result<Option<Crop>> {
    let start_str = format!("{start_time}");
    let source_str = source.to_string_lossy().to_string();
    let map_str = format!("0:{input_track}");
    let ffmpeg = config.ffmpeg_executable();

    if use_cuda {
        if let Ok((Some(0), _stdout, stderr)) = run_capture(
            &ffmpeg,
            &[
                "-y",
                "-hide_banner",
                "-hwaccel",
                "cuda",
                "-ss",
                &start_str,
                "-i",
                &source_str,
                "-map",
                &map_str,
                "-an",
                "-sn",
                "-dn",
                "-vf",
                "cropdetect=round=2",
                "-frames:v",
                "10",
                "-f",
                "null",
                "-",
            ],
        ) {
            if let Some(c) = parse_cropdetect_output(&stderr, video_width, video_height) {
                return Ok(Some(c));
            }
        }
    }

    let (_code, _stdout, stderr) = run_capture(
        &ffmpeg,
        &[
            "-y",
            "-hide_banner",
            "-ss",
            &start_str,
            "-i",
            &source_str,
            "-map",
            &map_str,
            "-an",
            "-sn",
            "-dn",
            "-vf",
            "cropdetect=round=2",
            "-frames:v",
            "10",
            "-f",
            "null",
            "-",
        ],
    )?;
    Ok(parse_cropdetect_output(&stderr, video_width, video_height))
}

/// Parse FFmpeg `idet` output to detect interlaced content (`Some("tff")`, `Some("bff")`, or `None`).
///
/// Prefers `Multi frame detection` whenever it contains frame counts to avoid false positives on
/// noisy or dark progressive masters where `Single frame detection` can misclassify grain/cuts.
pub fn parse_idet_output(stderr: &str) -> Option<&'static str> {
    static RE_TFF: OnceLock<Regex> = OnceLock::new();
    static RE_BFF: OnceLock<Regex> = OnceLock::new();
    static RE_PROG: OnceLock<Regex> = OnceLock::new();
    static RE_UNDET: OnceLock<Regex> = OnceLock::new();

    let re_tff = RE_TFF.get_or_init(|| match Regex::new(r"TFF:\s+(\d+)") {
        Ok(r) => r,
        Err(_) => std::process::abort(),
    });
    let re_bff = RE_BFF.get_or_init(|| match Regex::new(r"BFF:\s+(\d+)") {
        Ok(r) => r,
        Err(_) => std::process::abort(),
    });
    let re_prog = RE_PROG.get_or_init(|| match Regex::new(r"Progressive:\s+(\d+)") {
        Ok(r) => r,
        Err(_) => std::process::abort(),
    });
    let re_undet = RE_UNDET.get_or_init(|| match Regex::new(r"Undetermined:\s+(\d+)") {
        Ok(r) => r,
        Err(_) => std::process::abort(),
    });

    let parse_counts = |line: &str| -> (u64, u64, u64, u64) {
        let tff = re_tff
            .captures(line)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        let bff = re_bff
            .captures(line)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        let prog = re_prog
            .captures(line)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        let undet = re_undet
            .captures(line)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse().ok())
            .unwrap_or(0);
        (tff, bff, prog, undet)
    };

    let classify = |tff: u64, bff: u64, prog: u64| -> Option<&'static str> {
        if tff + bff > prog && tff + bff >= 5 {
            Some(if tff >= bff { "tff" } else { "bff" })
        } else {
            None
        }
    };

    let mut last_multi: Option<(u64, u64, u64, u64)> = None;
    let mut last_single: Option<(u64, u64, u64, u64)> = None;

    for line in stderr.lines() {
        if line.contains("Multi frame detection") {
            let counts = parse_counts(line);
            if counts.0 + counts.1 + counts.2 + counts.3 > 0 {
                last_multi = Some(counts);
            }
        } else if line.contains("Single frame detection") {
            let counts = parse_counts(line);
            if counts.0 + counts.1 + counts.2 + counts.3 > 0 {
                last_single = Some(counts);
            }
        }
    }

    if let Some((tff, bff, prog, _)) = last_multi {
        return classify(tff, bff, prog);
    }
    if let Some((tff, bff, prog, _)) = last_single {
        return classify(tff, bff, prog);
    }
    None
}

/// Run FFmpeg `idet` on the first 100 frames of `source`.
pub fn detect_interlaced(config: &Config, source: &Path) -> Result<Option<String>> {
    let source_str = source.to_string_lossy().to_string();
    let (_code, _stdout, stderr) = run_capture(
        &config.ffmpeg_executable(),
        &[
            "-hide_banner",
            "-i",
            &source_str,
            "-vf",
            "idet",
            "-frames:v",
            "100",
            "-an",
            "-sn",
            "-dn",
            "-f",
            "rawvideo",
            null_device(),
            "-y",
        ],
    )?;
    Ok(parse_idet_output(&stderr).map(ToString::to_string))
}

/// Build an FFmpeg command to render a single preview thumbnail image.
pub fn generate_thumbnail_command(
    ffmpeg_exe: &str,
    source: &Path,
    output: &Path,
    filter_args: &[String],
    start_time: f64,
    input_track: usize,
) -> Vec<String> {
    let mut cmd = vec![ffmpeg_exe.to_string()];
    if start_time > 0.0 {
        cmd.push("-ss".to_string());
        cmd.push(format!("{start_time}"));
    }
    cmd.extend([
        "-loglevel".to_string(),
        "warning".to_string(),
        "-i".to_string(),
        source.to_string_lossy().to_string(),
    ]);
    cmd.extend(filter_args.iter().cloned());
    if !filter_args.iter().any(|a| a == "-map") {
        cmd.push("-map".to_string());
        cmd.push(format!("0:{input_track}"));
    }
    cmd.extend([
        "-an".to_string(),
        "-y".to_string(),
        "-map_metadata".to_string(),
        "-1".to_string(),
        "-strict".to_string(),
        "unofficial".to_string(),
        "-frames:v".to_string(),
        "1".to_string(),
        "-update".to_string(),
        "1".to_string(),
        output.to_string_lossy().to_string(),
    ]);
    cmd
}

/// Extract a cover attachment stream via `-dump_attachment` with `image2pipe` fallback.
pub fn extract_cover_attachment(
    ffmpeg_exe: &str,
    source: &Path,
    stream_index: usize,
    work_dir: &Path,
    file_name: &str,
) -> Result<PathBuf> {
    fs::create_dir_all(work_dir)?;
    let output_path = work_dir.join(file_name);
    let source_str = source.to_string_lossy().to_string();
    let dump_flag = format!("-dump_attachment:{stream_index}");
    let dump_target = output_path.to_string_lossy().to_string();

    if run_capture(
        ffmpeg_exe,
        &["-y", &dump_flag, &dump_target, "-i", &source_str],
    )
    .is_ok()
        && output_path.exists()
        && output_path.metadata().map(|m| m.len() > 0).unwrap_or(false)
    {
        return Ok(output_path);
    }

    let map_str = format!("0:{stream_index}");
    let out = new_hidden_command(ffmpeg_exe)
        .args([
            "-y",
            "-i",
            &source_str,
            "-map",
            &map_str,
            "-c",
            "copy",
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| FerrumError::ProcessSpawn {
            program: ffmpeg_exe.to_string(),
            message: e.to_string(),
        })?;

    if !out.stdout.is_empty() {
        fs::write(&output_path, &out.stdout)?;
        return Ok(output_path);
    }

    Err(FerrumError::ProcessFailed {
        program: ffmpeg_exe.to_string(),
        code: out.status.code(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Parse a binary PPM (`P6`) image buffer directly into an RGBA buffer.
fn parse_ppm_p6_to_rgba(data: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut i = 0;
    let skip_ws_and_comments = |idx: &mut usize| {
        while *idx < data.len() {
            match data[*idx] {
                b' ' | b'\t' | b'\r' | b'\n' => *idx += 1,
                b'#' => {
                    while *idx < data.len() && data[*idx] != b'\n' {
                        *idx += 1;
                    }
                }
                _ => break,
            }
        }
    };
    let read_token = |idx: &mut usize| -> Option<&[u8]> {
        skip_ws_and_comments(idx);
        let start = *idx;
        while *idx < data.len() && !matches!(data[*idx], b' ' | b'\t' | b'\r' | b'\n' | b'#') {
            *idx += 1;
        }
        (start < *idx).then_some(&data[start..*idx])
    };

    if read_token(&mut i)? != b"P6" {
        return None;
    }
    let width: usize = std::str::from_utf8(read_token(&mut i)?).ok()?.parse().ok()?;
    let height: usize = std::str::from_utf8(read_token(&mut i)?).ok()?.parse().ok()?;
    let maxval: usize = std::str::from_utf8(read_token(&mut i)?).ok()?.parse().ok()?;
    if width == 0 || height == 0 || maxval != 255 || i >= data.len() {
        return None;
    }
    // Handle either LF/space or CRLF separating header from binary RGB payload.
    if data[i] == b'\r' && data.get(i + 1) == Some(&b'\n') {
        i += 2;
    } else {
        i += 1;
    }
    let rgb_len = width.checked_mul(height)?.checked_mul(3)?;
    let rgb = data.get(i..i.checked_add(rgb_len)?)?;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for px in rgb.as_chunks::<3>().0 {
        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    Some((width, height, rgba))
}

/// Render a preview frame directly in memory via FFmpeg `image2pipe` PPM (no disk I/O or JPEG).
/// When `use_cuda` is true, tries NVDEC (`-hwaccel cuda`) first and falls back to CPU.
pub fn render_thumbnail_rgba(
    config: &Config,
    source: &Path,
    max_width: u32,
    start_time: f64,
    input_track: usize,
    use_cuda: bool,
) -> Result<(usize, usize, Vec<u8>)> {
    render_preview_rgba_filtered(config, source, max_width, start_time, input_track, None, use_cuda)
}

/// Render a filter-aware preview frame directly in memory via FFmpeg `image2pipe` PPM.
/// If `filter_chain` is provided, it is applied before downscaling to `max_width`.
/// When `use_cuda` is true, tries NVDEC (`-hwaccel cuda`) first and falls back to CPU.
pub fn render_preview_rgba_filtered(
    config: &Config,
    source: &Path,
    max_width: u32,
    start_time: f64,
    input_track: usize,
    filter_chain: Option<&str>,
    use_cuda: bool,
) -> Result<(usize, usize, Vec<u8>)> {
    let ffmpeg = config.ffmpeg_executable();
    let start_str = format!("{start_time}");
    let source_str = source.to_string_lossy().to_string();
    let map_str = format!("0:{input_track}");
    let scale_str = match filter_chain.map(str::trim).filter(|s| !s.is_empty()) {
        Some(fc) => format!("{fc},scale='min({max_width},iw)':-2"),
        None => format!("scale='min({max_width},iw)':-2"),
    };

    let mut last_err = String::new();
    let mut run_once = |cuda: bool| -> Option<(usize, usize, Vec<u8>)> {
        let mut cmd = new_hidden_command(&ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error"]);
        if cuda {
            cmd.args(["-hwaccel", "cuda"]);
        }
        cmd.args([
            "-ss",
            &start_str,
            "-i",
            &source_str,
            "-map",
            &map_str,
            "-vf",
            &scale_str,
            "-an",
            "-sn",
            "-dn",
            "-frames:v",
            "1",
            "-pix_fmt",
            "rgb24",
            "-f",
            "image2pipe",
            "-vcodec",
            "ppm",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

        let out = match cmd.output() {
            Ok(o) => o,
            Err(e) => {
                last_err = format!("spawn failed: {e}");
                return None;
            }
        };
        if !out.status.success() || out.stdout.is_empty() {
            last_err = format!(
                "exit={:?} stdout={}B stderr={}",
                out.status.code(),
                out.stdout.len(),
                String::from_utf8_lossy(&out.stderr).trim()
            );
            return None;
        }
        match parse_ppm_p6_to_rgba(&out.stdout) {
            Some(img) => Some(img),
            None => {
                let head = &out.stdout[..out.stdout.len().min(32)];
                last_err = format!(
                    "PPM parse failed (len={}, head={head:?})",
                    out.stdout.len()
                );
                None
            }
        }
    };

    if use_cuda {
        if let Some(img) = run_once(true) {
            return Ok(img);
        }
    }
    if let Some(img) = run_once(false) {
        return Ok(img);
    }

    Err(FerrumError::ProcessFailed {
        program: ffmpeg,
        code: None,
        stderr: if last_err.is_empty() {
            "Failed to render in-memory PPM preview frame".to_string()
        } else {
            last_err
        },
    })
}

/// Extract HDR10+ dynamic metadata JSON from an HEVC stream via `ffmpeg | hdr10plus_tool`.
pub fn extract_hdr10plus_metadata(
    config: &Config,
    source: &Path,
    track: usize,
    output_json: &Path,
) -> Result<PathBuf> {
    let tool = config
        .hdr10plus_parser
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "hdr10plus_tool".to_string());
    let ffmpeg = config.ffmpeg_executable();
    let map_str = format!("0:{track}");
    let source_str = source.to_string_lossy().to_string();
    let out_str = output_json.to_string_lossy().to_string();

    if let Some(parent) = output_json.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut ff_child = new_hidden_command(&ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &source_str,
            "-map",
            &map_str,
            "-c:v",
            "copy",
            "-bsf:v",
            "hevc_mp4toannexb",
            "-f",
            "hevc",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| FerrumError::ProcessSpawn {
            program: ffmpeg.clone(),
            message: e.to_string(),
        })?;

    let ff_stdout = ff_child
        .stdout
        .take()
        .ok_or_else(|| FerrumError::ProcessFailed {
            program: ffmpeg.clone(),
            code: None,
            stderr: "Failed to capture FFmpeg stdout pipe".to_string(),
        })?;

    let parser_out = new_hidden_command(&tool)
        .args(["extract", "-", "-o", &out_str])
        .stdin(ff_stdout)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| {
            let _ = ff_child.kill();
            let _ = ff_child.wait();
            FerrumError::MissingTool {
                tool_name: "hdr10plus_tool".to_string(),
                hint: format!(
                    "Failed to run '{tool}': {e}. Install hdr10plus_tool via Settings -> Tools."
                ),
            }
        })?;

    let ff_status = ff_child.wait().ok();
    if !parser_out.status.success() || !output_json.exists() {
        return Err(FerrumError::ProcessFailed {
            program: tool,
            code: parser_out.status.code().or_else(|| ff_status.and_then(|s| s.code())),
            stderr: String::from_utf8_lossy(&parser_out.stderr).into_owned(),
        });
    }
    Ok(output_json.to_path_buf())
}

/// Extract a PGS/bitmap subtitle stream and run Tesseract OCR over its frames to produce an SRT file.
/// Falls back cleanly with `FerrumError::MissingTool` if Tesseract is not installed.
pub fn ocr_pgs_subtitle(
    config: &Config,
    source: &Path,
    track: usize,
    output_srt: &Path,
) -> Result<PathBuf> {
    let tesseract = config
        .tesseract_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "tesseract".to_string());

    // Quick availability check for Tesseract before running heavy extraction.
    run_capture(&tesseract, &["--version"]).map_err(|e| FerrumError::MissingTool {
        tool_name: "tesseract".to_string(),
        hint: format!(
            "Tesseract OCR is required to convert PGS subtitles to SRT ({e}). Install Tesseract OCR and set its path in Settings."
        ),
    })?;

    if let Some(parent) = output_srt.parent() {
        fs::create_dir_all(parent)?;
    }

    // Attempt direct FFmpeg OCR filter first if compiled with libtesseract.
    let ffmpeg = config.ffmpeg_executable();
    let source_str = source.to_string_lossy().to_string();
    let out_str = output_srt.to_string_lossy().to_string();
    let temp_sup = output_srt.with_extension("sup");
    let _ = extract_subtitle_track(config, source, track, &temp_sup, true)?;

    // Render subtitle frames as PNGs into a temporary directory and OCR each image with Tesseract.
    let frames_dir = output_srt.with_extension("pgs_frames");
    let _ = fs::remove_dir_all(&frames_dir);
    fs::create_dir_all(&frames_dir)?;

    let frame_pattern = frames_dir.join("sub_%04d.png").to_string_lossy().to_string();
    let filter = format!(
        "color=c=black:s=1920x1080:d=1[bg];[bg][0:{track}]overlay=shortest=0"
    );
    let (code, _stdout, stderr) = run_capture(
        &ffmpeg,
        &[
            "-y",
            "-hide_banner",
            "-i",
            &source_str,
            "-filter_complex",
            &filter,
            "-fps_mode",
            "passthrough",
            "-frames:v",
            "500",
            &frame_pattern,
        ],
    )?;

    let mut pngs: Vec<PathBuf> = fs::read_dir(&frames_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("png"))
        .collect();
    pngs.sort();

    if pngs.is_empty() {
        let _ = fs::remove_dir_all(&frames_dir);
        let _ = fs::remove_file(&temp_sup);
        return Err(FerrumError::ProcessFailed {
            program: ffmpeg,
            code,
            stderr: format!("No PGS subtitle frames extracted: {stderr}"),
        });
    }

    let mut srt = String::new();
    let mut cue_idx = 1usize;
    for png in &pngs {
        let png_str = png.to_string_lossy().to_string();
        if let Ok((Some(0), stdout, _)) = run_capture(&tesseract, &[&png_str, "stdout", "--psm", "6"])
        {
            let text = stdout.trim();
            if !text.is_empty() {
                let start_s = (cue_idx - 1) * 3;
                let end_s = start_s + 3;
                let fmt_t = |s: usize| {
                    let h = s / 3600;
                    let m = (s % 3600) / 60;
                    let sec = s % 60;
                    format!("{h:02}:{m:02}:{sec:02},000")
                };
                srt.push_str(&format!(
                    "{cue_idx}\n{} --> {}\n{text}\n\n",
                    fmt_t(start_s),
                    fmt_t(end_s)
                ));
                cue_idx += 1;
            }
        }
    }

    let _ = fs::remove_dir_all(&frames_dir);
    let _ = fs::remove_file(&temp_sup);

    fs::write(&out_str, srt)?;
    Ok(output_srt.to_path_buf())
}

/// Extract a subtitle track to disk using FFmpeg (`-c:s copy` or `srt` conversion for text subs).
pub fn extract_subtitle_track(
    config: &Config,
    source: &Path,
    stream_index: usize,
    output_path: &Path,
    copy_codec: bool,
) -> Result<PathBuf> {
    let ffmpeg = config.ffmpeg_executable();
    let source_str = source.to_string_lossy().to_string();
    let map_str = format!("0:{stream_index}");
    let out_str = output_path.to_string_lossy().to_string();
    let codec = if copy_codec { "copy" } else { "srt" };
    let (code, _stdout, stderr) = run_capture(
        &ffmpeg,
        &[
            "-y",
            "-hide_banner",
            "-i",
            &source_str,
            "-map",
            &map_str,
            "-c:s",
            codec,
            &out_str,
        ],
    )?;
    if code != Some(0) || !output_path.exists() {
        return Err(FerrumError::ProcessFailed {
            program: ffmpeg,
            code,
            stderr,
        });
    }
    Ok(output_path.to_path_buf())
}

/// Execute a thumbnail command and return the output image path on success.
pub fn render_thumbnail(
    config: &Config,
    source: &Path,
    output: &Path,
    filter_args: &[String],
    start_time: f64,
    input_track: usize,
) -> Result<PathBuf> {
    let cmd = generate_thumbnail_command(
        &config.ffmpeg_executable(),
        source,
        output,
        filter_args,
        start_time,
        input_track,
    );
    let Some((exe, args)) = cmd.split_first() else {
        return Err(FerrumError::InvalidArguments(
            "Empty thumbnail command".to_string(),
        ));
    };
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _stdout, stderr) = run_capture(exe, &arg_refs)?;
    if code != Some(0) || !output.exists() {
        return Err(FerrumError::ProcessFailed {
            program: exe.clone(),
            code,
            stderr,
        });
    }
    Ok(output.to_path_buf())
}
