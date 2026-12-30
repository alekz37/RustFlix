use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::helpers::{generate_all, generate_color_details};
use crate::models::encoders::{
    GifSettings, GifskiSettings, ModifySettings, SvtAv1AvifSettings, VaapiMpeg2Settings,
    VaapiVp9Settings, Vp9Settings, VvcSettings, WebpSettings,
};
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::split_extra_args;

fn push_extra(cmd: &mut Vec<String>, extra: &str) -> Result<()> {
    if !extra.trim().is_empty() {
        cmd.extend(split_extra_args(extra)?);
    }
    Ok(())
}

pub fn build_vp9(
    video: &Video,
    s: &Vp9Settings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libvpx-vp9",
        true,
        true,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut cmd = base.beginning;
    cmd.extend(generate_color_details(video));
    cmd.extend([
        "-quality".to_string(),
        s.quality.clone(),
        "-speed".to_string(),
        s.speed.to_string(),
        "-row-mt".to_string(),
        if s.row_mt { "1" } else { "0" }.to_string(),
        "-threads".to_string(),
        s.threads.to_string(),
        "-profile:v".to_string(),
        s.profile.to_string(),
    ]);
    if s.tile_columns >= 0 {
        cmd.extend(["-tile-columns".to_string(), s.tile_columns.to_string()]);
    }
    if s.tile_rows >= 0 {
        cmd.extend(["-tile-rows".to_string(), s.tile_rows.to_string()]);
    }
    if s.auto_alt_ref > 0 {
        cmd.extend(["-auto-alt-ref".to_string(), s.auto_alt_ref.to_string()]);
    }
    if s.lag_in_frames > 0 {
        cmd.extend(["-lag-in-frames".to_string(), s.lag_in_frames.to_string()]);
    }
    if let Some(br) = s.bitrate.as_deref().filter(|b| !b.trim().is_empty()) {
        cmd.extend(["-b:v".to_string(), br.to_string()]);
    } else {
        cmd.extend([
            "-crf".to_string(),
            format!("{}", s.crf),
            "-b:v".to_string(),
            "0".to_string(),
        ]);
    }
    if s.lossless {
        cmd.extend(["-lossless".to_string(), "1".to_string()]);
    }
    push_extra(&mut cmd, &s.extra)?;
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "VP9 encode", "ffmpeg")])
}

pub fn build_vvc(
    video: &Video,
    s: &VvcSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libvvenc",
        true,
        true,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut cmd = base.beginning;
    cmd.extend(generate_color_details(video));
    cmd.extend(["-preset".to_string(), s.preset.clone()]);
    if let Some(br) = s.bitrate.as_deref().filter(|b| !b.trim().is_empty()) {
        cmd.extend(["-b:v".to_string(), br.to_string()]);
    } else {
        cmd.extend(["-qp".to_string(), s.qp.to_string()]);
    }
    if !s.tier.is_empty() {
        cmd.extend(["-tier".to_string(), s.tier.clone()]);
    }
    if !s.level.is_empty() && s.level != "auto" {
        cmd.extend(["-level".to_string(), s.level.clone()]);
    }
    if s.period > 0 {
        cmd.extend(["-period".to_string(), s.period.to_string()]);
    }
    if s.ifp {
        cmd.extend(["-ifp".to_string(), "1".to_string()]);
    }
    if s.threads > 0 {
        cmd.extend(["-threads".to_string(), s.threads.to_string()]);
    }
    if !s.vvc_params.is_empty() {
        cmd.extend(["-vvenc-params".to_string(), s.vvc_params.join(":")]);
    }
    push_extra(&mut cmd, &s.extra)?;
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "VVC encode", "ffmpeg")])
}

pub fn build_svt_av1_avif(
    video: &Video,
    s: &SvtAv1AvifSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libsvtav1",
        false,
        false,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut cmd = base.beginning;
    cmd.extend([
        "-preset".to_string(),
        s.speed.clone(),
        "-crf".to_string(),
        s.crf.to_string(),
        "-frames:v".to_string(),
        "1".to_string(),
    ]);
    push_extra(&mut cmd, &s.extra)?;
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "AVIF encode", "ffmpeg")])
}

pub fn build_gif(
    video: &Video,
    s: &GifSettings,
    config: &Config,
    _opencl: bool,
) -> Result<Vec<CommandSpec>> {
    use crate::ffmpeg::filters::{generate_filter_complex, FilterParams};
    let vs = &video.video_settings;
    let fps_first = (vs.video_speed - 1.0).abs() <= f64::EPSILON;
    let fps_filter = format!("fps={}", s.fps);
    let max_scale = video
        .scale()
        .or_else(|| (s.max_width > 0).then(|| format!("'min({},iw)':-2", s.max_width)));
    let combined_custom = match (&vs.custom_filters, fps_first) {
        (Some(cf), false) if !cf.trim().is_empty() => Some(format!("{cf},{fps_filter}")),
        (None, false) => Some(fps_filter.clone()),
        (Some(cf), true) if !cf.trim().is_empty() => Some(cf.clone()),
        _ => None,
    };

    let params = FilterParams {
        selected_track: vs.selected_track,
        source_path: Some(video.source.to_string_lossy().to_string()),
        crop: vs.crop,
        scale: max_scale,
        scale_filter: "lanczos".to_string(),
        sar: Some(video.sar().to_string()),
        remove_hdr: vs.remove_hdr,
        rotate: vs.rotate,
        vertical_flip: vs.vertical_flip,
        horizontal_flip: vs.horizontal_flip,
        deinterlace: vs.deinterlace,
        deinterlace_filter: vs.deinterlace_filter.clone(),
        brightness: vs.brightness.clone(),
        contrast: vs.contrast.clone(),
        saturation: vs.saturation.clone(),
        gamma: vs.gamma.clone(),
        hue: vs.hue.clone(),
        sharpen: vs.sharpen.clone(),
        denoise: vs.denoise.clone(),
        deblock: vs.deblock.clone(),
        deblock_size: vs.deblock_size,
        tone_map: vs.tone_map.clone(),
        video_speed: vs.video_speed,
        reverse_video: vs.reverse_video,
        start_filters: fps_first.then_some(fps_filter.clone()),
        custom_filters: combined_custom,
        raw_filters: true,
        ..FilterParams::with_defaults()
    };

    let mut base_filters = generate_filter_complex(&params);
    if base_filters.is_empty() {
        base_filters = format!("[0:{}]{fps_filter}[v]", vs.selected_track);
    }

    let mut palette_opts = format!("stats_mode={}", s.stats_mode);
    if s.max_colors > 0 && s.max_colors != 256 {
        palette_opts.push_str(&format!(":max_colors={}", s.max_colors));
    }
    let filter_complex = format!(
        "{base_filters};[v]split[s0][s1];[s0]palettegen={palette_opts}[p];[s1][p]paletteuse=dither={}:diff_mode=rectangle[o]",
        s.dither
    );

    let mut cmd = vec![config.ffmpeg_executable(), "-y".to_string()];
    if vs.start_time > 0.0 {
        cmd.extend(["-ss".to_string(), format!("{}", vs.start_time)]);
    }
    let emit_end_time = vs.end_time > 0.0
        && (video.duration <= 0.0
            || ((video.duration - vs.end_time).abs() > 0.05 && vs.end_time < video.duration));
    if emit_end_time {
        cmd.extend(["-to".to_string(), format!("{}", vs.end_time)]);
    }
    if let Some(ref sfps) = vs.source_fps {
        if !sfps.trim().is_empty() {
            cmd.extend(["-r".to_string(), sfps.clone()]);
        }
    }
    cmd.extend([
        "-i".to_string(),
        video.source.to_string_lossy().to_string(),
        "-filter_complex".to_string(),
        filter_complex,
        "-map".to_string(),
        "[o]".to_string(),
        "-loop".to_string(),
        s.loop_count.to_string(),
    ]);
    push_extra(&mut cmd, &s.extra)?;
    if let Some(ref out) = vs.output_path {
        cmd.push(out.to_string_lossy().to_string());
    }
    Ok(vec![CommandSpec::new(cmd, "GIF encode", "ffmpeg")])
}

pub fn build_gifski(video: &Video, s: &GifskiSettings, config: &Config) -> Result<Vec<CommandSpec>> {
    use crate::ffmpeg::filters::{generate_filter_complex, FilterParams};
    let vs = &video.video_settings;
    let gifski = config
        .gifski
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "gifski".to_string());

    let custom_filters = match vs.custom_filters.as_deref().filter(|c| !c.trim().is_empty()) {
        Some(cf) => format!("{cf},fps={},format=yuv420p", s.fps),
        None => format!("fps={},format=yuv420p", s.fps),
    };
    let params = FilterParams {
        selected_track: vs.selected_track,
        source_path: Some(video.source.to_string_lossy().to_string()),
        crop: vs.crop,
        scale: video.scale(),
        scale_filter: "lanczos".to_string(),
        sar: Some(video.sar().to_string()),
        rotate: vs.rotate,
        vertical_flip: vs.vertical_flip,
        horizontal_flip: vs.horizontal_flip,
        video_speed: vs.video_speed,
        reverse_video: vs.reverse_video,
        deblock: vs.deblock.clone(),
        deblock_size: vs.deblock_size,
        brightness: vs.brightness.clone(),
        saturation: vs.saturation.clone(),
        contrast: vs.contrast.clone(),
        gamma: vs.gamma.clone(),
        hue: vs.hue.clone(),
        sharpen: vs.sharpen.clone(),
        denoise: vs.denoise.clone(),
        deinterlace: vs.deinterlace,
        deinterlace_filter: vs.deinterlace_filter.clone(),
        remove_hdr: vs.remove_hdr,
        tone_map: vs.tone_map.clone(),
        custom_filters: Some(custom_filters),
        raw_filters: true,
        ..FilterParams::with_defaults()
    };
    let filters = generate_filter_complex(&params);

    let mut ffmpeg_cmd = vec![config.ffmpeg_executable(), "-y".to_string()];
    if vs.start_time > 0.0 {
        ffmpeg_cmd.extend(["-ss".to_string(), format!("{}", vs.start_time)]);
    }
    let emit_end_time = vs.end_time > 0.0
        && (video.duration <= 0.0
            || ((video.duration - vs.end_time).abs() > 0.05 && vs.end_time < video.duration));
    if emit_end_time {
        ffmpeg_cmd.extend(["-to".to_string(), format!("{}", vs.end_time)]);
    }
    if let Some(ref sfps) = vs.source_fps {
        if !sfps.trim().is_empty() {
            ffmpeg_cmd.extend(["-r".to_string(), sfps.clone()]);
        }
    }
    ffmpeg_cmd.extend(["-i".to_string(), video.source.to_string_lossy().to_string()]);
    if !filters.is_empty() {
        ffmpeg_cmd.extend([
            "-filter_complex".to_string(),
            filters,
            "-map".to_string(),
            "[v]".to_string(),
        ]);
    } else {
        ffmpeg_cmd.extend(["-map".to_string(), format!("0:{}", vs.selected_track)]);
    }
    ffmpeg_cmd.extend(["-f".to_string(), "yuv4mpegpipe".to_string(), "-".to_string()]);

    let mut gifski_cmd = vec![
        gifski,
        "--fps".to_string(),
        s.fps.to_string(),
        "--quality".to_string(),
        s.quality.to_string(),
    ];
    if s.max_width > 0 {
        gifski_cmd.extend(["--width".to_string(), s.max_width.to_string()]);
    } else if video.width() > 0 {
        gifski_cmd.extend(["--width".to_string(), video.width().to_string()]);
    }
    if s.fast {
        gifski_cmd.push("--fast".to_string());
    }
    if s.once {
        gifski_cmd.push("--once".to_string());
    }
    if s.extra_quality {
        gifski_cmd.push("--extra".to_string());
    }
    push_extra(&mut gifski_cmd, &s.extra)?;
    if let Some(ref out) = vs.output_path {
        gifski_cmd.push("-o".to_string());
        gifski_cmd.push(out.to_string_lossy().to_string());
    }
    gifski_cmd.push("-".to_string());

    Ok(vec![CommandSpec::with_pipe(
        ffmpeg_cmd,
        gifski_cmd,
        "GIF (gifski)",
        "gifski",
    )])
}

pub fn build_webp(
    video: &Video,
    s: &WebpSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libwebp",
        false,
        false,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut cmd = base.beginning;
    cmd.extend([
        "-lossless".to_string(),
        if s.lossless { "1" } else { "0" }.to_string(),
        "-compression_level".to_string(),
        s.compression.to_string(),
        "-q:v".to_string(),
        s.quality.to_string(),
        "-loop".to_string(),
        s.loop_count.to_string(),
    ]);
    if !s.preset.is_empty() && s.preset != "default" {
        cmd.extend(["-preset".to_string(), s.preset.clone()]);
    }
    push_extra(&mut cmd, &s.extra)?;
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "WebP encode", "ffmpeg")])
}

pub fn build_modify(
    video: &Video,
    s: &ModifySettings,
    config: &Config,
) -> Result<Vec<CommandSpec>> {
    let vs = &video.video_settings;
    let audio = s.add_audio_track.trim();
    let subs = s.add_subtitle_track.trim();
    let has_audio = !audio.is_empty();
    let has_subs = !subs.is_empty();

    let mut cmd = vec![
        config.ffmpeg_executable(),
        "-y".to_string(),
        "-i".to_string(),
        video.source.to_string_lossy().to_string(),
    ];

    let label = match (has_audio, has_subs) {
        (true, true) => {
            cmd.extend([
                "-i".to_string(),
                audio.to_string(),
                "-i".to_string(),
                subs.to_string(),
                "-map".to_string(),
                "0".to_string(),
                "-map".to_string(),
                "1:a".to_string(),
                "-map".to_string(),
                "2:s".to_string(),
            ]);
            "Add audio and subtitle track"
        }
        (true, false) => {
            cmd.extend([
                "-i".to_string(),
                audio.to_string(),
                "-map".to_string(),
                "0".to_string(),
                "-map".to_string(),
                "1:a".to_string(),
            ]);
            "Add audio track"
        }
        (false, true) => {
            cmd.extend([
                "-i".to_string(),
                subs.to_string(),
                "-map".to_string(),
                "0".to_string(),
                "-map".to_string(),
                "1:s".to_string(),
            ]);
            "Add subtitle track"
        }
        (false, false) => {
            cmd.extend(["-map".to_string(), "0".to_string()]);
            "Modify remux"
        }
    };

    if !vs.video_title.is_empty() {
        cmd.extend(["-metadata".to_string(), format!("title={}", vs.video_title)]);
    }
    if !vs.video_track_title.is_empty() {
        cmd.extend([
            "-metadata:s:v:0".to_string(),
            format!("title={}", vs.video_track_title),
        ]);
    }
    cmd.extend(["-c".to_string(), "copy".to_string()]);
    if s.strip_metadata || vs.remove_metadata {
        cmd.extend(["-map_metadata".to_string(), "-1".to_string()]);
    }
    cmd.extend([
        "-map_chapters".to_string(),
        if vs.copy_chapters { "0" } else { "-1" }.to_string(),
    ]);
    if s.faststart || vs.faststart {
        let is_faststart_ext = vs
            .output_path
            .as_deref()
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .map(|e| crate::ffmpeg::helpers::HEVC_TAG_EXTENSIONS.contains(&e.to_lowercase().as_str()))
            .unwrap_or(false);
        if is_faststart_ext {
            cmd.extend(["-movflags".to_string(), "+faststart".to_string()]);
        }
    }
    push_extra(&mut cmd, &s.extra)?;
    if let Some(ref out) = vs.output_path {
        cmd.push(out.to_string_lossy().to_string());
    }
    Ok(vec![CommandSpec::new(cmd, label, "ffmpeg")])
}

pub fn build_vaapi_mpeg2(
    video: &Video,
    s: &VaapiMpeg2Settings,
    config: &Config,
) -> Result<Vec<CommandSpec>> {
    let start_extra = vec![
        "-hwaccel".to_string(),
        "vaapi".to_string(),
        "-hwaccel_device".to_string(),
        s.vaapi_device.clone(),
    ];
    let base = generate_all(
        video,
        config,
        "mpeg2_vaapi",
        true,
        true,
        false,
        true,
        "nv12",
        false,
        &start_extra,
    )?;
    let mut cmd = base.beginning;
    cmd.extend(["-rc_mode".to_string(), s.rc_mode.clone()]);
    if let Some(br) = s.bitrate.as_deref().filter(|b| !b.trim().is_empty()) {
        cmd.extend(["-b:v".to_string(), br.to_string()]);
    } else if let Some(qp) = s.qp {
        cmd.extend(["-qp".to_string(), qp.to_string()]);
    }
    push_extra(&mut cmd, &s.extra)?;
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "VAAPI MPEG2 encode", "ffmpeg")])
}

pub fn build_vaapi_vp9(
    video: &Video,
    s: &VaapiVp9Settings,
    config: &Config,
) -> Result<Vec<CommandSpec>> {
    let start_extra = vec![
        "-hwaccel".to_string(),
        "vaapi".to_string(),
        "-hwaccel_device".to_string(),
        s.vaapi_device.clone(),
    ];
    let base = generate_all(
        video,
        config,
        "vp9_vaapi",
        true,
        true,
        false,
        true,
        "nv12",
        false,
        &start_extra,
    )?;
    let mut cmd = base.beginning;
    cmd.extend(["-rc_mode".to_string(), s.rc_mode.clone()]);
    if let Some(br) = s.bitrate.as_deref().filter(|b| !b.trim().is_empty()) {
        cmd.extend(["-b:v".to_string(), br.to_string()]);
    } else if let Some(qp) = s.qp {
        cmd.extend(["-qp".to_string(), qp.to_string()]);
    }
    push_extra(&mut cmd, &s.extra)?;
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "VAAPI VP9 encode", "ffmpeg")])
}
