use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::attachments::{build_attachments, build_mp4_cover_inputs, build_mp4_cover_maps};
use crate::ffmpeg::audio::build_audio;
use crate::ffmpeg::filters::{generate_filters, FilterParams};
use crate::ffmpeg::subtitles::build_subtitle_with_outdex;
use crate::models::tracks::SubtitleKind;
use crate::models::video::Video;
use crate::path_utils::{null_device, sanitize_output_path};

pub const MP4_MUXER_EXTENSIONS: &[&str] = &["mp4", "m4v"];
pub const HEVC_TAG_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov"];

#[derive(Debug, Clone)]
pub struct GeneratedBase {
    pub beginning: Vec<String>,
    pub ending: Vec<String>,
    pub output_fps: Vec<String>,
}

/// Tag HEVC as `hvc1` for MP4/M4V/MOV so QuickTime, iOS, and Safari play it.
pub fn hevc_tag_args(output_path: Option<&Path>) -> Vec<String> {
    let is_mp4_family = output_path
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| HEVC_TAG_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false);
    if is_mp4_family {
        vec!["-tag:v".to_string(), "hvc1".to_string()]
    } else {
        Vec::new()
    }
}

pub fn generate_color_details(video: &Video) -> Vec<String> {
    let vs = &video.video_settings;
    if vs.remove_hdr {
        return vec![
            "-color_primaries".to_string(),
            "bt709".to_string(),
            "-color_trc".to_string(),
            "bt709".to_string(),
            "-colorspace".to_string(),
            "bt709".to_string(),
        ];
    }
    let mut details = Vec::new();
    if let Some(ref cp) = vs.color_primaries {
        if !cp.is_empty() {
            details.push("-color_primaries".to_string());
            details.push(cp.clone());
        }
    }
    if let Some(ref ct) = vs.color_transfer {
        if !ct.is_empty() {
            details.push("-color_trc".to_string());
            details.push(ct.clone());
        }
    }
    if let Some(ref cs) = vs.color_space {
        if !cs.is_empty() {
            details.push("-colorspace".to_string());
            details.push(cs.clone());
        }
    }
    details
}

/// Decide whether to emit `-max_interleave_delta 0` (`None` = auto).
pub fn use_strict_interleave(
    strict_interleave: Option<bool>,
    subtitles: &[String],
    cover: &[String],
    mapped_data: bool,
) -> bool {
    if let Some(explicit) = strict_interleave {
        return explicit;
    }
    let has_subtitles = subtitles.iter().any(|s| s == "-map");
    !(has_subtitles || !cover.is_empty() || mapped_data)
}

#[allow(clippy::too_many_arguments)]
pub fn generate_all(
    video: &Video,
    config: &Config,
    encoder: &str,
    audio: bool,
    subs: bool,
    disable_filters: bool,
    vaapi: bool,
    vaapi_format: &str,
    enable_opencl: bool,
    start_extra: &[String],
) -> Result<GeneratedBase> {
    let vs = &video.video_settings;
    let settings = &vs.video_encoder_settings;

    let audio_cmd = if audio {
        build_audio(&video.audio_tracks, 0, vs.reverse_video && !disable_filters)
    } else {
        Vec::new()
    };
    let enabled_audio_count = count_maps(&audio_cmd);
    let cuda_pipeline = start_extra
        .windows(2)
        .any(|w| w[0] == "-hwaccel_output_format" && w[1] == "cuda");
    let emit_end_time = vs.end_time > 0.0
        && (video.duration <= 0.0
            || ((video.duration - vs.end_time).abs() > 0.05 && vs.end_time < video.duration));

    // Assign file_index to external subtitle tracks and collect unique external paths.
    let mut subtitle_tracks = video.subtitle_tracks.clone();
    let mut extra_input_files: Vec<PathBuf> = Vec::new();
    for track in &mut subtitle_tracks {
        if track.external {
            if let Some(ref fp) = track.file_path {
                let pos = match extra_input_files.iter().position(|p| p == fp) {
                    Some(idx) => idx,
                    None => {
                        extra_input_files.push(fp.clone());
                        extra_input_files.len() - 1
                    }
                };
                track.file_index = pos + 1;
            }
        } else {
            track.file_index = 0;
        }
    }

    let mut subs_cmd = Vec::new();
    let mut burn_in_track = None;
    let mut burn_in_type = None;
    if subs {
        let built = build_subtitle_with_outdex(
            &subtitle_tracks,
            0,
            vs.output_path.as_deref(),
            1 + enabled_audio_count,
        );
        subs_cmd = built.args;
        burn_in_track = built.burn_in_track;
        burn_in_type = built.burn_in_type;

        let burn_in_is_external = subtitle_tracks
            .iter()
            .any(|t| t.burn_in && t.enabled && t.external);
        if burn_in_type == Some(SubtitleKind::Text) && !burn_in_is_external {
            if let Some(track_idx) = burn_in_track {
                if let Some(pos) = video.streams.subtitle.iter().position(|s| {
                    s.get("index").and_then(serde_json::Value::as_u64) == Some(track_idx as u64)
                }) {
                    burn_in_track = Some(pos);
                }
            }
        }
    }

    let mut burn_in_file_path: Option<PathBuf> = None;
    let mut burn_in_file_index = 0usize;
    if burn_in_track.is_some() {
        for track in &subtitle_tracks {
            if track.burn_in && track.enabled {
                if track.external {
                    burn_in_file_path = track.file_path.clone();
                    burn_in_file_index = track.file_index;
                }
                break;
            }
        }
    }

    let mapped_attachment_count = video
        .data_tracks
        .iter()
        .filter(|t| t.enabled && t.codec_type == "attachment")
        .count();

    let input_seek = vs.fast_seek || (!disable_filters && vs.reverse_video);
    let output_ext = vs
        .output_path
        .as_deref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase());
    let is_mp4_muxer = output_ext
        .as_deref()
        .map(|e| MP4_MUXER_EXTENSIONS.contains(&e))
        .unwrap_or(false);

    let (cover_inputs, cover_cmd) = if is_mp4_muxer {
        let output_side_start = if input_seek {
            None
        } else {
            Some(vs.start_time)
        };
        let (inputs, files) = build_mp4_cover_inputs(&video.attachment_tracks, output_side_start);
        let maps = build_mp4_cover_maps(files.len(), 1 + extra_input_files.len());
        (inputs, maps)
    } else {
        (
            Vec::new(),
            build_attachments(&video.attachment_tracks, mapped_attachment_count),
        )
    };

    let filters_cmd = if !disable_filters {
        let filter_source = match (&burn_in_file_path, burn_in_type) {
            (Some(fp), Some(SubtitleKind::Text)) => fp.to_string_lossy().to_string(),
            _ => video.source.to_string_lossy().to_string(),
        };
        let params = FilterParams {
            selected_track: vs.selected_track,
            source_path: Some(filter_source),
            crop: vs.crop,
            scale: video.scale(),
            scale_filter: "lanczos".to_string(),
            sar: Some(video.sar().to_string()),
            remove_hdr: vs.remove_hdr,
            cuda_pipeline,
            vaapi,
            vaapi_format: vaapi_format.to_string(),
            rotate: vs.rotate,
            vertical_flip: vs.vertical_flip,
            horizontal_flip: vs.horizontal_flip,
            burn_in_subtitle_track: burn_in_track,
            burn_in_subtitle_type: burn_in_type,
            burn_in_file_index,
            source_width: Some(video.width()),
            source_height: Some(video.height()),
            custom_filters: vs.custom_filters.clone(),
            start_filters: None,
            raw_filters: false,
            deinterlace: vs.deinterlace,
            deinterlace_filter: vs.deinterlace_filter.clone(),
            contrast: vs.contrast.clone(),
            brightness: vs.brightness.clone(),
            saturation: vs.saturation.clone(),
            gamma: vs.gamma.clone(),
            hue: vs.hue.clone(),
            sharpen: vs.sharpen.clone(),
            vibrance: vs.vibrance.clone(),
            colorbalance: vs.colorbalance.clone(),
            color_temperature: vs.color_temperature.clone(),
            curves_preset: vs.curves_preset.clone(),
            lut3d_path: vs.lut3d_path.clone(),
            unsharp: vs.unsharp.clone(),
            deflicker: vs.deflicker.clone(),
            pad_aspect: vs.pad_aspect.clone(),
            pad_color: vs.pad_color.clone(),
            enable_opencl,
            tone_map: vs.tone_map.clone(),
            video_speed: vs.video_speed,
            reverse_video: vs.reverse_video,
            deblock: vs.deblock.clone(),
            deblock_size: vs.deblock_size,
            denoise: vs.denoise.clone(),
            color_transfer: vs.color_transfer.clone(),
            color_primaries: vs.color_primaries.clone(),
            color_space: vs.color_space.clone(),
            source_pix_fmt: video.pix_fmt().map(ToString::to_string),
            target_pix_fmt: Some(settings.pix_fmt().to_string()),
        };
        generate_filters(&params)
    } else {
        Vec::new()
    };

    // Build extra inputs (external subtitles + MP4 cover inputs)
    let mut extra_inputs = Vec::new();
    for file_path in &extra_input_files {
        if input_seek {
            if vs.start_time > 0.0 {
                extra_inputs.push("-ss".to_string());
                extra_inputs.push(format!("{}", vs.start_time));
            }
            if emit_end_time {
                extra_inputs.push("-to".to_string());
                extra_inputs.push(format!("{}", vs.end_time));
            }
        }
        extra_inputs.push("-i".to_string());
        extra_inputs.push(file_path.to_string_lossy().to_string());
    }
    extra_inputs.extend(cover_inputs);

    // Beginning
    let mut beginning = vec![config.ffmpeg_executable()];
    beginning.extend(start_extra.iter().cloned());

    let uses_nlmeans_opencl = vs
        .denoise
        .as_deref()
        .map(|d| d.starts_with("nlmeans_opencl"))
        .unwrap_or(false);
    if enable_opencl && !disable_filters && (vs.remove_hdr || uses_nlmeans_opencl) {
        beginning.extend([
            "-init_hw_device".to_string(),
            "opencl:0.0=ocl".to_string(),
            "-filter_hw_device".to_string(),
            "ocl".to_string(),
        ]);
    }
    beginning.push("-y".to_string());

    if input_seek {
        if vs.start_time > 0.0 {
            beginning.push("-ss".to_string());
            beginning.push(format!("{}", vs.start_time));
        }
        if emit_end_time {
            beginning.push("-to".to_string());
            beginning.push(format!("{}", vs.end_time));
        }
    }

    if let Some(ref sfps) = vs.source_fps {
        if !sfps.trim().is_empty() {
            beginning.push("-r".to_string());
            beginning.push(sfps.clone());
        }
    }

    if video.concat {
        beginning.extend([
            "-f".to_string(),
            "concat".to_string(),
            "-safe".to_string(),
            "0".to_string(),
        ]);
    }

    beginning.push("-i".to_string());
    beginning.push(video.source.to_string_lossy().to_string());
    beginning.extend(extra_inputs);

    if !input_seek {
        if vs.start_time > 0.0 {
            beginning.push("-ss".to_string());
            beginning.push(format!("{}", vs.start_time));
        }
        if emit_end_time {
            beginning.push("-to".to_string());
            beginning.push(format!("{}", vs.end_time));
        }
    }

    if !vs.video_title.is_empty() {
        beginning.push("-metadata".to_string());
        beginning.push(format!("title={}", vs.video_title));
    }

    let max_mux = settings.max_muxing_queue_size();
    if !max_mux.is_empty() && max_mux != "default" {
        beginning.push("-max_muxing_queue_size".to_string());
        beginning.push(max_mux.to_string());
    }

    if filters_cmd.is_empty() {
        beginning.push("-map".to_string());
        beginning.push(format!("0:{}", vs.selected_track));
    }

    if let Some(ref vsync) = vs.vsync {
        if !vsync.trim().is_empty() {
            beginning.push("-fps_mode".to_string());
            beginning.push(vsync.clone());
        }
    }

    beginning.extend(filters_cmd);
    beginning.push("-c:v".to_string());
    beginning.push(encoder.to_string());
    if !cuda_pipeline && encoder != "copy" && !vaapi {
        beginning.push("-pix_fmt".to_string());
        beginning.push(settings.pix_fmt().to_string());
    }

    if let (Some(maxrate), Some(bufsize)) = (vs.maxrate, vs.bufsize) {
        if maxrate > 0 && bufsize > 0 {
            beginning.push("-maxrate:v".to_string());
            beginning.push(format!("{maxrate}k"));
            beginning.push("-bufsize:v".to_string());
            beginning.push(format!("{bufsize}k"));
        }
    }

    if !vs.video_track_title.is_empty() {
        beginning.push("-metadata:s:v:0".to_string());
        beginning.push(format!("title={}", vs.video_track_title));
    }

    if let Some(gop) = vs.gop_length {
        if gop > 0 {
            beginning.push("-g".to_string());
            beginning.push(gop.to_string());
        }
    }

    // Ending
    let mut ending = Vec::new();
    let source_has_rotation = video.source_rotation() > 0 && encoder != "copy";
    if source_has_rotation && !vs.remove_metadata {
        ending.push("-metadata:s:v".to_string());
        ending.push("rotate=0".to_string());
    }

    ending.push("-map_metadata".to_string());
    ending.push(if vs.remove_metadata { "-1" } else { "0" }.to_string());
    ending.push("-map_chapters".to_string());
    ending.push(if vs.copy_chapters { "0" } else { "-1" }.to_string());

    let mut output_fps = Vec::new();
    if let Some(ref ofps) = vs.output_fps {
        if !ofps.trim().is_empty() {
            output_fps = vec!["-r".to_string(), ofps.clone()];
            ending.extend(output_fps.clone());
        }
    }

    ending.extend(audio_cmd.iter().cloned());
    ending.extend(subs_cmd.iter().cloned());
    ending.extend(cover_cmd.iter().cloned());

    let mut mapped_data = false;
    let mut timecode: Option<String> = None;

    if !video.data_tracks.is_empty() {
        let mut has_data = false;
        let mut has_attachment = false;
        let mut next_outdex = 1 + count_maps(&audio_cmd) + count_maps(&subs_cmd);
        for track in &video.data_tracks {
            if !track.enabled {
                continue;
            }
            if is_mp4_muxer && !track.mp4_copyable() {
                if track.is_timecode() && timecode.is_none() {
                    timecode = track.timecode();
                }
                continue;
            }
            mapped_data = true;
            ending.push("-map".to_string());
            ending.push(format!("0:{}", track.index));
            let outdex = next_outdex;
            next_outdex += 1;

            if !track.title.is_empty() {
                ending.push(format!("-metadata:s:{outdex}"));
                ending.push(format!("title={}", track.title));
                ending.push(format!("-metadata:s:{outdex}"));
                ending.push(format!("handler={}", track.title));
            } else {
                ending.push(format!("-metadata:s:{outdex}"));
                ending.push("title=".to_string());
                ending.push(format!("-metadata:s:{outdex}"));
                ending.push("handler=".to_string());
            }

            if track.codec_type == "data" {
                has_data = true;
            } else if track.codec_type == "attachment" {
                has_attachment = true;
                if !track.mimetype.is_empty() {
                    ending.push(format!("-metadata:s:{outdex}"));
                    ending.push(format!("mimetype={}", track.mimetype));
                }
                if !track.filename.is_empty() {
                    ending.push(format!("-metadata:s:{outdex}"));
                    ending.push(format!("filename={}", track.filename));
                }
            }
        }
        if has_data {
            ending.push("-c:d".to_string());
            ending.push("copy".to_string());
        }
        if has_attachment {
            ending.push("-c:t".to_string());
            ending.push("copy".to_string());
        }
    } else if vs.copy_data {
        mapped_data = true;
        ending.extend([
            "-map".to_string(),
            "0:d".to_string(),
            "-c:d".to_string(),
            "copy".to_string(),
        ]);
    }

    if !mapped_data {
        ending.push("-dn".to_string());
    }

    if let Some(tc) = timecode {
        ending.push("-timecode".to_string());
        ending.push(tc);
    }

    let is_faststart_ext = output_ext
        .as_deref()
        .map(|e| HEVC_TAG_EXTENSIONS.contains(&e))
        .unwrap_or(false);
    if vs.faststart && is_faststart_ext {
        ending.push("-movflags".to_string());
        ending.push("+faststart".to_string());
    }

    if use_strict_interleave(vs.strict_interleave, &subs_cmd, &cover_cmd, mapped_data) {
        ending.push("-max_interleave_delta".to_string());
        ending.push("0".to_string());
    }

    if let Some(ref out_path) = vs.output_path {
        ending.push(sanitize_output_path(out_path).to_string_lossy().to_string());
    } else {
        ending.push(null_device().to_string());
    }

    Ok(GeneratedBase {
        beginning,
        ending,
        output_fps,
    })
}

fn count_maps(args: &[String]) -> usize {
    args.iter().filter(|a| a.as_str() == "-map").count()
}
