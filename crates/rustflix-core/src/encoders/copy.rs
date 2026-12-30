use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::helpers::generate_all;
use crate::models::encoders::CopySettings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::split_extra_args;

const DISPLAY_MATRIX_EXTENSIONS: &[&str] = &["mp4", "mov", "mkv", "m4v"];

pub fn build(video: &Video, settings: &CopySettings, config: &Config) -> Result<Vec<CommandSpec>> {
    if video.current_video_stream().is_none() {
        return Ok(Vec::new());
    }

    let mut display_args = Vec::new();
    let supports_matrix = video
        .video_settings
        .output_path
        .as_deref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| DISPLAY_MATRIX_EXTENSIONS.contains(&e.to_lowercase().as_str()))
        .unwrap_or(false);

    if supports_matrix {
        let desired_rotation =
            (video.source_rotation() + (video.video_settings.rotate as u32 * 90)) % 360;
        display_args.extend([
            "-display_rotation:v:0".to_string(),
            desired_rotation.to_string(),
        ]);
        if video.video_settings.horizontal_flip {
            display_args.extend(["-display_hflip:v:0".to_string(), "1".to_string()]);
        }
        if video.video_settings.vertical_flip {
            display_args.extend(["-display_vflip:v:0".to_string(), "1".to_string()]);
        }
    }

    let base = generate_all(
        video,
        config,
        "copy",
        true,
        true,
        true,
        false,
        "nv12",
        false,
        &display_args,
    )?;

    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };

    let mut cmd = base.beginning;
    cmd.extend(extra);
    cmd.extend(base.ending);
    Ok(vec![CommandSpec::new(cmd, "No Video Encoding", "ffmpeg")])
}
