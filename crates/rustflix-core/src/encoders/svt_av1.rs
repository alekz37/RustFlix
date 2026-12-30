use uuid::Uuid;

use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::hdr_metadata::{is_hdr_bit_depth, MasterDisplay};
use crate::ffmpeg::helpers::{generate_all, generate_color_details};
use crate::models::encoders::SvtAv1Settings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::{null_device, split_extra_args};

pub fn build(
    video: &Video,
    settings: &SvtAv1Settings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libsvtav1",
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

    beginning.extend(["-preset".to_string(), settings.speed.clone()]);
    beginning.extend(generate_color_details(video));

    let mut params = settings.svtav1_params.clone();
    if settings.tune != "1" {
        params.push(format!("tune={}", settings.tune));
    }
    if settings.film_grain > 0 && !settings.lossless {
        params.push(format!("film-grain={}", settings.film_grain));
        if settings.film_grain_denoise {
            params.push("film-grain-denoise=1".to_string());
        }
    }
    if settings.sharpness != "0" {
        params.push(format!("sharpness={}", settings.sharpness));
    }
    if settings.fast_decode != "0" {
        params.push(format!("fast-decode={}", settings.fast_decode));
    }
    if settings.enable_variance_boost {
        params.push("enable-variance-boost=1".to_string());
        if settings.variance_boost_strength != "2" {
            params.push(format!(
                "variance-boost-strength={}",
                settings.variance_boost_strength
            ));
        }
        if settings.variance_octile != "5" {
            params.push(format!("variance-octile={}", settings.variance_octile));
        }
    }
    if settings.enable_tf != "1" {
        params.push(format!("enable-tf={}", settings.enable_tf));
    }
    if settings.startup_mg_size != "0" {
        params.push(format!("startup-mg-size={}", settings.startup_mg_size));
    }
    if settings.enable_qm {
        params.push("enable-qm=1".to_string());
        if settings.qm_min != "8" {
            params.push(format!("qm-min={}", settings.qm_min));
        }
        if settings.qm_max != "15" {
            params.push(format!("qm-max={}", settings.qm_max));
        }
    }

    params.extend([
        format!("tile-columns={}", settings.tile_columns),
        format!("tile-rows={}", settings.tile_rows),
        format!("scd={}", if settings.scene_detection { 1 } else { 0 }),
    ]);

    let vs = &video.video_settings;
    if !vs.remove_hdr {
        if vs.color_primaries.as_deref() == Some("bt2020")
            || video.color_primaries() == Some("bt2020")
        {
            params.push("color-primaries=9".to_string());
        }
        if vs.color_transfer.as_deref() == Some("smpte2084")
            || video.color_transfer() == Some("smpte2084")
        {
            params.push("transfer-characteristics=16".to_string());
        }
        let has_bt2020_matrix = vs
            .color_space
            .as_deref()
            .map(|c| c.contains("bt2020"))
            .unwrap_or(false)
            || video
                .color_space()
                .map(|c| c.contains("bt2020"))
                .unwrap_or(false);
        if has_bt2020_matrix {
            params.push("matrix-coefficients=9".to_string());
        }

        if is_hdr_bit_depth(&settings.pix_fmt) {
            let mut enable_hdr = false;
            if let Some(md) = video.master_display().and_then(MasterDisplay::from_data) {
                params.push(format!("mastering-display={}", md.to_svt_av1()));
                enable_hdr = true;
            }
            if let Some(cll) = video.cll() {
                params.push(format!("content-light={cll}"));
                enable_hdr = true;
            }
            if enable_hdr {
                params.push("enable-hdr=1".to_string());
            }
        }
    }

    if settings.lossless {
        params.push("lossless=1".to_string());
    }

    if !params.is_empty() {
        beginning.extend(["-svtav1-params".to_string(), params.join(":")]);
    }

    if !settings.single_pass {
        let pass_log = format!("pass_log_file_{}", Uuid::new_v4().simple());
        beginning.extend(["-passlogfile".to_string(), pass_log]);
    }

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
            "Single pass lossless",
            "ffmpeg",
        )]);
    }

    let has_bitrate = settings
        .bitrate
        .as_deref()
        .map(|b| !b.trim().is_empty())
        .unwrap_or(false);

    // SVT-AV1 does not support CRF with multi-pass.
    if settings.single_pass || (!has_bitrate && settings.qp_mode == "crf") {
        let mut cmd = beginning;
        if let Some(br) = settings.bitrate.as_ref().filter(|b| !b.trim().is_empty()) {
            cmd.extend(["-b:v".to_string(), br.clone()]);
        } else if let Some(qp) = settings.qp {
            cmd.extend([format!("-{}", settings.qp_mode), format_f64(qp)]);
        } else {
            return Ok(Vec::new());
        }
        cmd.extend(extra);
        cmd.extend(ending);
        return Ok(vec![CommandSpec::new(cmd, pass_type, "ffmpeg")]);
    }

    let (mut cmd1, mut cmd2) = (beginning.clone(), beginning);
    if let Some(br) = settings.bitrate.as_ref().filter(|b| !b.trim().is_empty()) {
        cmd1.extend([
            "-b:v".to_string(),
            br.clone(),
            "-pass".to_string(),
            "1".to_string(),
        ]);
        cmd2.extend([
            "-b:v".to_string(),
            br.clone(),
            "-pass".to_string(),
            "2".to_string(),
        ]);
    } else if let Some(qp) = settings.qp {
        cmd1.extend([
            format!("-{}", settings.qp_mode),
            format_f64(qp),
            "-pass".to_string(),
            "1".to_string(),
        ]);
        cmd2.extend([
            format!("-{}", settings.qp_mode),
            format_f64(qp),
            "-pass".to_string(),
            "2".to_string(),
        ]);
    } else {
        return Ok(Vec::new());
    }

    cmd1.extend(extra_both);
    cmd1.push("-an".to_string());
    cmd1.extend(output_fps);
    cmd1.extend([
        "-f".to_string(),
        "matroska".to_string(),
        null_device().to_string(),
    ]);

    cmd2.extend(extra);
    cmd2.extend(ending);

    Ok(vec![
        CommandSpec::new(cmd1, format!("First pass {pass_type}"), "ffmpeg"),
        CommandSpec::new(cmd2, format!("Second pass {pass_type}"), "ffmpeg"),
    ])
}

fn format_f64(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
