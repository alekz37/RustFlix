use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::helpers::{generate_all, generate_color_details};
use crate::ffmpeg::nvenc::{can_use_cuda_pipeline, nvenc_advanced_args, uses_cq};
use crate::models::encoders::Av1NvencSettings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::split_extra_args;

pub fn build(
    video: &Video,
    settings: &Av1NvencSettings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let use_cuda_vram = settings.hw_accel
        && config.prefer_cuda_pipeline == Some(true)
        && can_use_cuda_pipeline(video, &settings.pix_fmt);
    let start_extra: Vec<String> = if settings.hw_accel {
        if use_cuda_vram {
            vec![
                "-hwaccel".to_string(),
                "cuda".to_string(),
                "-hwaccel_output_format".to_string(),
                "cuda".to_string(),
                "-extra_hw_frames".to_string(),
                "8".to_string(),
            ]
        } else {
            vec!["-hwaccel".to_string(), "auto".to_string()]
        }
    } else {
        Vec::new()
    };

    let base = generate_all(
        video,
        config,
        "av1_nvenc",
        true,
        true,
        false,
        false,
        "nv12",
        opencl,
        &start_extra,
    )?;
    let mut beginning = base.beginning;
    let ending = base.ending;

    if !settings.tune.is_empty() {
        beginning.extend(["-tune:v".to_string(), settings.tune.clone()]);
    }
    beginning.extend(generate_color_details(video));
    beginning.extend([
        "-spatial-aq:v".to_string(),
        settings.spatial_aq.to_string(),
        "-temporal-aq:v".to_string(),
        settings.temporal_aq.to_string(),
        "-tier:v".to_string(),
        settings.tier.clone(),
        "-rc-lookahead:v".to_string(),
        settings.rc_lookahead.to_string(),
        "-gpu".to_string(),
        settings.gpu.to_string(),
        "-b_ref_mode".to_string(),
        settings.b_ref_mode.clone(),
    ]);

    if settings.multipass != "disabled" {
        beginning.extend(["-multipass:v".to_string(), settings.multipass.clone()]);
    }
    if let Some(ref rc) = settings.rc {
        if !rc.is_empty() {
            beginning.extend(["-rc:v".to_string(), rc.clone()]);
        }
    }
    if let Some(ref level) = settings.level {
        if !level.is_empty() {
            beginning.extend(["-level:v".to_string(), level.clone()]);
        }
    }
    if settings.aq_strength != 8 {
        beginning.extend([
            "-aq-strength:v".to_string(),
            settings.aq_strength.to_string(),
        ]);
    }

    let split_encode_mode = if config.prefer_cuda_pipeline == Some(true)
        && settings.split_encode_mode == "default"
    {
        "forced"
    } else {
        settings.split_encode_mode.as_str()
    };
    beginning.extend(nvenc_advanced_args(
        &settings.tf_level,
        &settings.lookahead_level,
        split_encode_mode,
        settings.weighted_pred,
        false,
        settings.no_scenecut,
    ));

    let cq_mode = uses_cq(settings.bitrate.as_deref(), settings.cq);
    if cq_mode && settings.rc.as_deref().map(|r| r.is_empty()).unwrap_or(true) {
        beginning.extend(["-rc:v".to_string(), "vbr".to_string()]);
    }

    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };

    if cq_mode {
        let mut cmd = beginning;
        cmd.extend([
            "-cq:v".to_string(),
            settings.cq.to_string(),
            "-b:v".to_string(),
            "0".to_string(),
            "-preset:v".to_string(),
            settings.preset.clone(),
        ]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(
            cmd,
            "Constant quality encode",
            "ffmpeg",
        )]);
    }

    if settings
        .bitrate
        .as_deref()
        .map(|b| b.trim().is_empty())
        .unwrap_or(true)
    {
        let qp = settings.qp.unwrap_or(28.0);
        let mut cmd = beginning;
        cmd.extend([
            "-qp:v".to_string(),
            format!("{}", qp as i64),
            "-preset:v".to_string(),
            settings.preset.clone(),
        ]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(cmd, "Single QP encode", "ffmpeg")]);
    }

    let bitrate = settings.bitrate.clone().unwrap_or_default();
    let mut cmd = beginning;
    cmd.extend([
        "-b:v".to_string(),
        bitrate,
        "-preset:v".to_string(),
        settings.preset.clone(),
    ]);
    cmd.extend(extra);
    cmd.extend(ending);
    Ok(vec![CommandSpec::new(cmd, "Bitrate encode", "ffmpeg")])
}
