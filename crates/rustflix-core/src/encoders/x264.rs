use uuid::Uuid;

use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::hdr_metadata::{is_hdr_bit_depth, MasterDisplay};
use crate::ffmpeg::helpers::{generate_all, generate_color_details};
use crate::models::encoders::X264Settings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::{null_device, split_extra_args};

pub fn build(
    video: &Video,
    settings: &X264Settings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libx264",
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

    if let Some(ref tune) = settings.tune {
        if !tune.is_empty() && tune != "default" {
            beginning.extend(["-tune:v".to_string(), tune.clone()]);
        }
    }

    beginning.extend(generate_color_details(video));

    // libx264 refuses lossless (-qp 0) with non-high444 profiles.
    if !settings.profile.is_empty()
        && settings.profile != "default"
        && (!settings.lossless || settings.profile == "high444")
    {
        beginning.extend(["-profile:v".to_string(), settings.profile.clone()]);
    }

    if !settings.aq_mode.is_empty() && settings.aq_mode != "default" {
        let code = match settings.aq_mode.as_str() {
            "none" => Some("0"),
            "variance" => Some("1"),
            "autovariance" => Some("2"),
            "autovariance-biased" => Some("3"),
            _ => None,
        };
        if let Some(c) = code {
            beginning.extend(["-aq-mode".to_string(), c.to_string()]);
        }
    }

    if let Some(ref psy) = settings.psy_rd {
        if !psy.trim().is_empty() {
            beginning.extend(["-psy-rd".to_string(), psy.clone()]);
        }
    }

    if !settings.level.is_empty() && settings.level != "auto" {
        beginning.extend(["-level".to_string(), settings.level.clone()]);
    }

    let mut x264_params = settings.x264_params.clone();
    if !video.video_settings.remove_hdr && is_hdr_bit_depth(&settings.pix_fmt) {
        if let Some(md) = video.master_display().and_then(MasterDisplay::from_data) {
            x264_params.push(format!("mastering-display={}", md.to_x265()));
        }
        if let Some(cll) = video.cll() {
            x264_params.push(format!("cll={cll}"));
        }
    }
    if !x264_params.is_empty() {
        beginning.extend(["-x264-params".to_string(), x264_params.join(":")]);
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

    if settings.lossless {
        let mut cmd = beginning;
        cmd.extend([
            "-qp".to_string(),
            "0".to_string(),
            "-preset:v".to_string(),
            settings.preset.clone(),
        ]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(
            cmd,
            "Single pass lossless",
            "ffmpeg",
        )]);
    }

    if let Some(ref bitrate) = settings.bitrate {
        if !bitrate.trim().is_empty() {
            if settings.bitrate_passes == 2 {
                let pass_log = video
                    .work_path
                    .join(format!("pass_log_file_{}", Uuid::new_v4().simple()));
                let pass_log_str = pass_log.to_string_lossy().to_string();

                let mut cmd1 = beginning.clone();
                cmd1.extend([
                    "-pass".to_string(),
                    "1".to_string(),
                    "-passlogfile".to_string(),
                    pass_log_str.clone(),
                    "-b:v".to_string(),
                    bitrate.clone(),
                    "-preset:v".to_string(),
                    settings.preset.clone(),
                ]);
                cmd1.extend(extra_both);
                cmd1.extend(["-an".to_string(), "-sn".to_string(), "-dn".to_string()]);
                cmd1.extend(output_fps);
                cmd1.extend([
                    "-f".to_string(),
                    "null".to_string(),
                    null_device().to_string(),
                ]);

                let mut cmd2 = beginning;
                cmd2.extend([
                    "-pass".to_string(),
                    "2".to_string(),
                    "-passlogfile".to_string(),
                    pass_log_str,
                    "-b:v".to_string(),
                    bitrate.clone(),
                    "-preset:v".to_string(),
                    settings.preset.clone(),
                ]);
                cmd2.extend(extra);
                cmd2.extend(ending);

                return Ok(vec![
                    CommandSpec::new(cmd1, "First pass bitrate", "ffmpeg"),
                    CommandSpec::new(cmd2, "Second pass bitrate", "ffmpeg"),
                ]);
            }
            let mut cmd = beginning;
            cmd.extend([
                "-b:v".to_string(),
                bitrate.clone(),
                "-preset:v".to_string(),
                settings.preset.clone(),
            ]);
            cmd.extend(extra);
            cmd.extend(ending);
            return Ok(vec![CommandSpec::new(cmd, "Single pass bitrate", "ffmpeg")]);
        }
    }

    if let Some(crf) = settings.crf {
        let mut cmd = beginning;
        cmd.extend([
            "-crf:v".to_string(),
            format_f64(crf),
            "-preset:v".to_string(),
            settings.preset.clone(),
        ]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(cmd, "Single pass CRF", "ffmpeg")]);
    }

    Ok(Vec::new())
}

fn format_f64(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
