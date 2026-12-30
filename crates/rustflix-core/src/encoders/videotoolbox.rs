use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::helpers::{generate_all, generate_color_details, hevc_tag_args};
use crate::models::encoders::{H264VideoToolboxSettings, HevcVideoToolboxSettings};
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::split_extra_args;

fn bool_str(b: bool) -> String {
    if b { "true" } else { "false" }.to_string()
}

pub fn build_h264(
    video: &Video,
    settings: &H264VideoToolboxSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "h264_videotoolbox",
        true,
        true,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut beginning = base.beginning;
    beginning.extend(generate_color_details(video));

    let mut details = Vec::new();
    let profile_name = match settings.profile {
        1 => Some("baseline"),
        2 => Some("main"),
        3 => Some("high"),
        4 => Some("extended"),
        _ => None,
    };
    if let Some(p) = profile_name {
        details.extend(["-profile:v".to_string(), p.to_string()]);
    }
    details.extend([
        "-allow_sw".to_string(),
        bool_str(settings.allow_sw),
        "-require_sw".to_string(),
        bool_str(settings.require_sw),
        "-realtime".to_string(),
        bool_str(settings.realtime),
        "-frames_before".to_string(),
        bool_str(settings.frames_before),
        "-frames_after".to_string(),
        bool_str(settings.frames_after),
    ]);

    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };

    if let Some(ref br) = settings.bitrate {
        if !br.trim().is_empty() {
            beginning.extend(["-b:v".to_string(), br.clone()]);
            if settings.constant_bit_rate {
                beginning.extend(["-constant_bit_rate".to_string(), "true".to_string()]);
            }
            beginning.extend(details);
            beginning.extend(extra);
            beginning.extend(base.ending);
            return Ok(vec![CommandSpec::new(
                beginning,
                "Single pass bitrate",
                "ffmpeg",
            )]);
        }
    }

    beginning.extend(["-q:v".to_string(), settings.q.unwrap_or(50).to_string()]);
    beginning.extend(details);
    beginning.extend(extra);
    beginning.extend(base.ending);
    Ok(vec![CommandSpec::new(
        beginning,
        "Single pass constant quality",
        "ffmpeg",
    )])
}

pub fn build_hevc(
    video: &Video,
    settings: &HevcVideoToolboxSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "hevc_videotoolbox",
        true,
        true,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut beginning = base.beginning;
    beginning.extend(generate_color_details(video));
    beginning.extend(hevc_tag_args(video.video_settings.output_path.as_deref()));

    let mut details = Vec::new();
    if settings.profile == 1 || settings.profile == 2 {
        let is_ten_bit = matches!(settings.pix_fmt.as_str(), "p010le" | "yuv420p10le");
        details.extend([
            "-profile:v".to_string(),
            if is_ten_bit { "main10" } else { "main" }.to_string(),
        ]);
    }
    details.extend([
        "-allow_sw".to_string(),
        bool_str(settings.allow_sw),
        "-require_sw".to_string(),
        bool_str(settings.require_sw),
        "-realtime".to_string(),
        bool_str(settings.realtime),
        "-frames_before".to_string(),
        bool_str(settings.frames_before),
        "-frames_after".to_string(),
        bool_str(settings.frames_after),
    ]);

    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };

    if let Some(ref br) = settings.bitrate {
        if !br.trim().is_empty() {
            beginning.extend(["-b:v".to_string(), br.clone()]);
            if settings.constant_bit_rate {
                beginning.extend(["-constant_bit_rate".to_string(), "true".to_string()]);
            }
            beginning.extend(details);
            beginning.extend(extra);
            beginning.extend(base.ending);
            return Ok(vec![CommandSpec::new(
                beginning,
                "Single pass bitrate",
                "ffmpeg",
            )]);
        }
    }

    beginning.extend(["-q:v".to_string(), settings.q.unwrap_or(50).to_string()]);
    beginning.extend(details);
    beginning.extend(extra);
    beginning.extend(base.ending);
    Ok(vec![CommandSpec::new(
        beginning,
        "Single pass constant quality",
        "ffmpeg",
    )])
}
