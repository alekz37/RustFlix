use uuid::Uuid;

use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::helpers::{generate_all, generate_color_details};
use crate::models::encoders::AomAv1Settings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::{null_device, split_extra_args};

pub fn build(
    video: &Video,
    settings: &AomAv1Settings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libaom-av1",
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
        "-cpu-used".to_string(),
        settings.cpu_used.clone(),
        "-tile-rows".to_string(),
        settings.tile_rows.clone(),
        "-tile-columns".to_string(),
        settings.tile_columns.clone(),
        "-usage".to_string(),
        settings.usage.clone(),
    ]);
    beginning.extend(generate_color_details(video));

    if settings.row_mt.eq_ignore_ascii_case("enabled") {
        beginning.extend(["-row-mt".to_string(), "1".to_string()]);
    }
    if settings.tune != "default" {
        beginning.extend(["-tune".to_string(), settings.tune.clone()]);
    }
    if settings.denoise_noise_level > 0 && !settings.lossless {
        beginning.extend([
            "-denoise-noise-level".to_string(),
            settings.denoise_noise_level.to_string(),
        ]);
    }
    if settings.aq_mode != "default" {
        beginning.extend(["-aq-mode".to_string(), settings.aq_mode.clone()]);
    }

    let mut aom_params = settings.aom_params.clone();
    if settings.lossless {
        aom_params.push("lossless=1".to_string());
    }
    if !aom_params.is_empty() {
        beginning.extend(["-aom-params".to_string(), aom_params.join(":")]);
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
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(
            cmd,
            "Single Pass lossless",
            "ffmpeg",
        )]);
    }

    if let Some(ref bitrate) = settings.bitrate {
        if !bitrate.trim().is_empty() {
            let pass_log = video
                .work_path
                .join(format!("pass_log_file_{}", Uuid::new_v4().simple()));
            let pass_log_str = pass_log.to_string_lossy().to_string();

            let mut cmd1 = beginning.clone();
            cmd1.extend([
                "-passlogfile".to_string(),
                pass_log_str.clone(),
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
                "-passlogfile".to_string(),
                pass_log_str,
                "-b:v".to_string(),
                bitrate.clone(),
                "-pass".to_string(),
                "2".to_string(),
            ]);
            cmd2.extend(extra);
            cmd2.extend(ending);

            return Ok(vec![
                CommandSpec::new(cmd1, "First Pass bitrate", "ffmpeg"),
                CommandSpec::new(cmd2, "Second Pass bitrate", "ffmpeg"),
            ]);
        }
    }

    if let Some(crf) = settings.crf {
        if !settings.single_pass {
            let pass_log = video
                .work_path
                .join(format!("pass_log_file_{}", Uuid::new_v4().simple()));
            let pass_log_str = pass_log.to_string_lossy().to_string();

            let mut cmd1 = beginning.clone();
            cmd1.extend([
                "-passlogfile".to_string(),
                pass_log_str.clone(),
                "-crf".to_string(),
                format_f64(crf),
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
                "-passlogfile".to_string(),
                pass_log_str,
                "-crf".to_string(),
                format_f64(crf),
                "-pass".to_string(),
                "2".to_string(),
            ]);
            cmd2.extend(extra);
            cmd2.extend(ending);

            return Ok(vec![
                CommandSpec::new(cmd1, "First Pass CRF", "ffmpeg"),
                CommandSpec::new(cmd2, "Second Pass CRF", "ffmpeg"),
            ]);
        }
        let mut cmd = beginning;
        cmd.extend(["-crf".to_string(), format_f64(crf)]);
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(cmd, "Single Pass CRF", "ffmpeg")]);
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
