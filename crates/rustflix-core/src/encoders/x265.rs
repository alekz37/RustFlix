use uuid::Uuid;

use crate::config::Config;
use crate::error::Result;
use crate::ffmpeg::hdr_metadata::{
    chromaloc_index, is_hdr_bit_depth, map_color_matrix, map_color_primaries, map_color_transfer,
    MasterDisplay,
};
use crate::ffmpeg::helpers::{generate_all, hevc_tag_args};
use crate::models::encoders::X265Settings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::{null_device, path_to_posix_string, quote_x265_value, split_extra_args};

pub fn build(
    video: &Video,
    settings: &X265Settings,
    config: &Config,
    opencl: bool,
) -> Result<Vec<CommandSpec>> {
    let base = generate_all(
        video,
        config,
        "libx265",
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

    beginning.extend(hevc_tag_args(video.video_settings.output_path.as_deref()));

    if !settings.tune.is_empty() && settings.tune != "default" {
        beginning.extend(["-tune:v".to_string(), settings.tune.clone()]);
    }
    if !settings.profile.is_empty() && settings.profile != "default" {
        beginning.extend(["-profile:v".to_string(), settings.profile.clone()]);
    }
    if let Some(gop) = settings.gop.filter(|&g| g > 0) {
        beginning.extend(["-g".to_string(), gop.to_string()]);
    }

    let mut x265_params = settings.x265_params.clone();
    x265_params.push(format!("aq-mode={}", settings.aq_mode));
    x265_params.push(format!(
        "repeat-headers={}",
        if settings.repeat_headers { "1" } else { "0" }
    ));
    x265_params.push(format!(
        "{}strong-intra-smoothing=1",
        if settings.intra_smoothing { "" } else { "no-" }
    ));
    x265_params.push(format!("bframes={}", settings.bframes));
    x265_params.push(format!("b-adapt={}", settings.b_adapt));
    x265_params.push(format!("frame-threads={}", settings.frame_threads));

    let vs = &video.video_settings;
    if !vs.remove_hdr {
        if let Some(ref cp) = vs.color_primaries {
            if !cp.is_empty() {
                x265_params.push(format!("colorprim={cp}"));
            }
        } else if let Some(cp) = video.color_primaries().and_then(map_color_primaries) {
            x265_params.push(format!("colorprim={cp}"));
        }

        if let Some(ref ct) = vs.color_transfer {
            if !ct.is_empty() {
                x265_params.push(format!("transfer={ct}"));
            }
        } else if let Some(ct) = video.color_transfer().and_then(map_color_transfer) {
            x265_params.push(format!("transfer={ct}"));
        }

        if let Some(ref cs) = vs.color_space {
            if !cs.is_empty() {
                x265_params.push(format!("colormatrix={cs}"));
            }
        } else if let Some(cs) = video.color_space().and_then(map_color_matrix) {
            x265_params.push(format!("colormatrix={cs}"));
        }

        if is_hdr_bit_depth(&settings.pix_fmt) {
            let mut hdr10 = settings.hdr10;
            x265_params.push(format!(
                "hdr10_opt={}",
                if settings.hdr10_opt { "1" } else { "0" }
            ));
            if let Some(md) = video.master_display().and_then(MasterDisplay::from_data) {
                hdr10 = true;
                x265_params.push(format!("master-display={}", md.to_x265()));
            }
            if let Some(cll) = video.cll() {
                hdr10 = true;
                x265_params.push(format!("max-cll={cll}"));
            }
            x265_params.push(format!("hdr10={}", if hdr10 { "1" } else { "0" }));
        }

        if let Some(cloc) = video.chroma_location().and_then(chromaloc_index) {
            x265_params.push(format!("chromaloc={cloc}"));
        }
    }

    if !settings.hdr10plus_metadata.is_empty() {
        x265_params.push(format!("dhdr10-info='{}'", settings.hdr10plus_metadata));
        if settings.dhdr10_opt {
            x265_params.push("dhdr10_opt=1".to_string());
        }
    }

    if settings.intra_encoding {
        x265_params.push("keyint=1".to_string());
    }
    if settings.intra_refresh {
        x265_params.push("intra-refresh=1".to_string());
    }
    if settings.lossless {
        x265_params.push("lossless=1".to_string());
    }

    if let (Some(maxrate), Some(bufsize)) = (vs.maxrate, vs.bufsize) {
        if maxrate > 0 && bufsize > 0 {
            x265_params.push(format!("vbv-maxrate={maxrate}"));
            x265_params.push(format!("vbv-bufsize={bufsize}"));
        }
    }

    let pass_log_path = video
        .work_path
        .join(format!("pass_log_file_{}.log", Uuid::new_v4().simple()));
    let pass_log_quoted = quote_x265_value(&path_to_posix_string(&pass_log_path));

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

    let params_arg = |extra_params: &[String]| -> Vec<String> {
        let mut all = x265_params.clone();
        all.extend(extra_params.iter().cloned());
        if all.is_empty() {
            Vec::new()
        } else {
            vec!["-x265-params".to_string(), all.join(":")]
        }
    };

    if settings.lossless {
        let mut cmd = beginning;
        cmd.extend(params_arg(&[]));
        cmd.extend(["-preset:v".to_string(), settings.preset.clone()]);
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
                let mut cmd1 = beginning.clone();
                cmd1.extend(params_arg(&[
                    "pass=1".to_string(),
                    "no-slow-firstpass=1".to_string(),
                    format!("stats={pass_log_quoted}"),
                ]));
                cmd1.extend([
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
                cmd2.extend(params_arg(&[
                    "pass=2".to_string(),
                    format!("stats={pass_log_quoted}"),
                ]));
                cmd2.extend([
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
            cmd.extend(params_arg(&[]));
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
        cmd.extend(params_arg(&[]));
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
