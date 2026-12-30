use uuid::Uuid;

use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::hdr_metadata::{is_hdr_bit_depth, MasterDisplay};
use crate::ffmpeg::helpers::{generate_all, generate_color_details};
use crate::models::encoders::Rav1eSettings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::{null_device, split_extra_args};

pub fn build(
    video: &Video,
    settings: &Rav1eSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "librav1e",
        true,
        true,
        false,
        false,
        "nv12",
        opencl,
        &[],
    )?;
    let mut beginning = base.beginning;
    let ending = base.ending;
    let output_fps = base.output_fps;

    beginning.extend([
        "-speed".to_string(),
        settings.speed.clone(),
        "-tile-columns".to_string(),
        settings.tile_columns.clone(),
        "-tile-rows".to_string(),
        settings.tile_rows.clone(),
        "-tiles".to_string(),
        settings.tiles.clone(),
    ]);
    beginning.extend(generate_color_details(video));

    let mut params = settings.rav1e_params.clone();
    if settings.tune != "default" {
        params.push(format!("tune={}", settings.tune));
    }
    if settings.photon_noise > 0 {
        params.push(format!("photon_noise={}", settings.photon_noise));
    }
    if !settings.scene_detection {
        params.push("no_scene_detection=true".to_string());
    }
    if !video.video_settings.remove_hdr && is_hdr_bit_depth(&settings.pix_fmt) {
        if let Some(md) = video.master_display().and_then(MasterDisplay::from_data) {
            params.push(format!("mastering_display={}", md.to_rav1e()));
        }
        if let Some(cll) = video.cll() {
            params.push(format!("content_light={cll}"));
        }
    }
    if !params.is_empty() {
        beginning.extend(["-rav1e-params".to_string(), params.join(":")]);
    }

    if !settings.single_pass {
        let pass_log = video
            .work_path
            .join(format!("pass_log_file_{}", Uuid::new_v4().simple()));
        beginning.extend([
            "-passlogfile".to_string(),
            pass_log.to_string_lossy().to_string(),
        ]);
    }

    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };
    let extra_both = if settings.extra_both_passes {
        extra.clone()
    } else {
        Vec::new()
    };

    if settings
        .bitrate
        .as_deref()
        .map(|b| b.trim().is_empty())
        .unwrap_or(true)
    {
        let qp = settings.qp.unwrap_or(80.0);
        let mut cmd = beginning;
        cmd.extend(["-qp".to_string(), format!("{}", qp as i64)]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(cmd, "QP", "ffmpeg")]);
    }

    let bitrate = settings.bitrate.clone().unwrap_or_default();
    if settings.single_pass {
        let mut cmd = beginning;
        cmd.extend(["-b:v".to_string(), bitrate]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(cmd, "bitrate", "ffmpeg")]);
    }

    let mut cmd1 = beginning.clone();
    cmd1.extend([
        "-b:v".to_string(),
        bitrate.clone(),
        "-pass".to_string(),
        "1".to_string(),
    ]);
    cmd1.extend(extra_both);
    cmd1.push("-an".to_string());
    cmd1.extend(output_fps);
    cmd1.extend([
        "-f".to_string(),
        "matroska".to_string(),
        null_device().to_string(),
    ]);

    let mut cmd2 = beginning;
    cmd2.extend([
        "-b:v".to_string(),
        bitrate,
        "-pass".to_string(),
        "2".to_string(),
    ]);
    cmd2.extend(extra);
    cmd2.extend(ending);

    Ok(vec![
        CommandSpec::new(cmd1, "First pass bitrate", "ffmpeg"),
        CommandSpec::new(cmd2, "Second pass bitrate", "ffmpeg"),
    ])
}
