use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::helpers::{generate_all, generate_color_details, hevc_tag_args};
use crate::ffmpeg::vaapi::{vaapi_level_args, vaapi_rate_control_args, vaapi_sw_format};
use crate::models::encoders::{VaapiH264Settings, VaapiHevcSettings};
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::split_extra_args;

pub fn build_h264(
    video: &Video,
    settings: &VaapiH264Settings,
    config: &Config,
) -> Result<Vec<CommandSpec>> {
    let start_extra = vec![
        "-init_hw_device".to_string(),
        format!("vaapi=hwdev:{}", settings.vaapi_device),
        "-hwaccel".to_string(),
        "vaapi".to_string(),
        "-hwaccel_device".to_string(),
        "hwdev".to_string(),
    ];
    let base = generate_all(
        video,
        config,
        "h264_vaapi",
        true,
        true,
        false,
        true,
        "nv12",
        false,
        &start_extra,
    )?;
    let mut beginning = base.beginning;
    beginning.extend([
        "-async_depth".to_string(),
        settings.async_depth.to_string(),
        "-b_depth".to_string(),
        settings.b_depth.to_string(),
        "-idr_interval".to_string(),
        settings.idr_interval.to_string(),
    ]);
    beginning.extend(generate_color_details(video));
    beginning.extend(["-filter_hw_device".to_string(), "hwdev".to_string()]);
    if settings.aud {
        beginning.extend(["-aud".to_string(), "1".to_string()]);
    }
    if settings.low_power {
        beginning.extend(["-low_power".to_string(), "1".to_string()]);
    }
    beginning.extend(vaapi_level_args(settings.level.as_deref()));

    let rc = vaapi_rate_control_args(
        &settings.rc_mode,
        settings.bitrate.as_deref(),
        settings.qp,
        true,
    );
    let pass_type = if settings
        .bitrate
        .as_deref()
        .map(|b| !b.trim().is_empty())
        .unwrap_or(false)
    {
        "bitrate"
    } else {
        "QP"
    };
    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };
    beginning.extend(rc);
    beginning.extend(extra);
    beginning.extend(base.ending);
    Ok(vec![CommandSpec::new(beginning, pass_type, "ffmpeg")])
}

pub fn build_hevc(
    video: &Video,
    settings: &VaapiHevcSettings,
    config: &Config,
) -> Result<Vec<CommandSpec>> {
    let sw_fmt = vaapi_sw_format(&settings.bit_depth);
    let start_extra = vec![
        "-init_hw_device".to_string(),
        format!("vaapi=hwdev:{}", settings.vaapi_device),
        "-hwaccel".to_string(),
        "vaapi".to_string(),
        "-hwaccel_device".to_string(),
        "hwdev".to_string(),
    ];
    let base = generate_all(
        video,
        config,
        "hevc_vaapi",
        true,
        true,
        false,
        true,
        sw_fmt,
        false,
        &start_extra,
    )?;
    let mut beginning = base.beginning;
    beginning.extend([
        "-async_depth".to_string(),
        settings.async_depth.to_string(),
        "-b_depth".to_string(),
        settings.b_depth.to_string(),
        "-idr_interval".to_string(),
        settings.idr_interval.to_string(),
    ]);
    beginning.extend(hevc_tag_args(video.video_settings.output_path.as_deref()));
    beginning.extend(generate_color_details(video));
    beginning.extend(["-filter_hw_device".to_string(), "hwdev".to_string()]);
    if settings.aud {
        beginning.extend(["-aud".to_string(), "1".to_string()]);
    }
    if settings.low_power {
        beginning.extend(["-low_power".to_string(), "1".to_string()]);
    }
    beginning.extend(vaapi_level_args(settings.level.as_deref()));
    beginning.extend([
        "-profile:v".to_string(),
        if sw_fmt == "p010le" { "main10" } else { "main" }.to_string(),
    ]);

    let rc = vaapi_rate_control_args(
        &settings.rc_mode,
        settings.bitrate.as_deref(),
        settings.qp,
        true,
    );
    let pass_type = if settings
        .bitrate
        .as_deref()
        .map(|b| !b.trim().is_empty())
        .unwrap_or(false)
    {
        "bitrate"
    } else {
        "QP"
    };
    let extra = if settings.extra.trim().is_empty() {
        Vec::new()
    } else {
        split_extra_args(&settings.extra)?
    };
    beginning.extend(rc);
    beginning.extend(extra);
    beginning.extend(base.ending);
    Ok(vec![CommandSpec::new(beginning, pass_type, "ffmpeg")])
}
