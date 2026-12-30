use crate::config::Config;
use crate::error::Result;
use crate::models::encoders::RigayaSettings;
use crate::models::video::{CommandSpec, Video};
use crate::path_utils::split_extra_args;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RigayaFamily {
    NVEncC,
    QSVEncC,
    VCEEncC,
}

impl RigayaFamily {
    pub fn exe_name(self) -> &'static str {
        match self {
            RigayaFamily::NVEncC => "NVEncC64",
            RigayaFamily::QSVEncC => "QSVEncC64",
            RigayaFamily::VCEEncC => "VCEEncC64",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RigayaFamily::NVEncC => "NVEncC",
            RigayaFamily::QSVEncC => "QSVEncC",
            RigayaFamily::VCEEncC => "VCEEncC",
        }
    }
}

enum BitrateSpec {
    Unspecified,
    Zero,
    Positive(String),
}

fn parse_bitrate_spec(raw: Option<&str>) -> BitrateSpec {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return BitrateSpec::Unspecified;
    };
    let num_part = s.trim_end_matches(['k', 'K']);
    if let Ok(val) = num_part.parse::<f64>() {
        if val <= 0.0 {
            return BitrateSpec::Zero;
        }
    }
    BitrateSpec::Positive(s.to_string())
}

fn resolve_exe(config: &Config, family: RigayaFamily) -> String {
    let configured = match family {
        RigayaFamily::NVEncC => config.nvencc.as_ref(),
        RigayaFamily::QSVEncC => config.qsvencc.as_ref(),
        RigayaFamily::VCEEncC => config.vceencc.as_ref(),
    };
    configured
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| family.exe_name().to_string())
}

pub fn build_rigaya(
    video: &Video,
    s: &RigayaSettings,
    config: &Config,
    family: RigayaFamily,
    codec: &str,
) -> Result<Vec<CommandSpec>> {
    let exe = resolve_exe(config, family);
    let effective_preset = if family != RigayaFamily::NVEncC
        && matches!(
            s.preset.as_str(),
            "P1" | "P2" | "P3" | "P4" | "P5" | "P6" | "P7" | "quality" | "performance"
        )
    {
        "balanced"
    } else {
        s.preset.as_str()
    };
    let mut cmd = vec![
        exe.clone(),
        "-i".to_string(),
        video.source.to_string_lossy().to_string(),
        "--codec".to_string(),
        codec.to_string(),
        "--preset".to_string(),
        effective_preset.to_string(),
    ];

    let is_cqp = s.rc_mode == "cqp"
        || (s.rc_mode != "vbr" && s.rc_mode != "qvbr" && s.bitrate.is_none());

    if s.device > 0 {
        cmd.extend(["--device".to_string(), s.device.to_string()]);
    }
    if family == RigayaFamily::NVEncC
        && !s.tune.is_empty()
        && s.tune != "default"
        && !(is_cqp && s.tune == "uhq")
    {
        cmd.extend(["--tune".to_string(), s.tune.clone()]);
    }
    if !s.profile.is_empty() && s.profile != "auto" {
        cmd.extend(["--profile".to_string(), s.profile.clone()]);
    }
    if codec == "hevc" && !s.tier.is_empty() && s.tier != "auto" {
        cmd.extend(["--tier".to_string(), s.tier.clone()]);
    }
    if !s.level.is_empty() && s.level != "auto" {
        cmd.extend(["--level".to_string(), s.level.clone()]);
    }

    if s.output_depth == 10 {
        cmd.extend(["--output-depth".to_string(), "10".to_string()]);
    }

    if is_cqp {
        cmd.extend(["--cqp".to_string(), s.cqp.clone()]);
    } else if s.rc_mode == "qvbr" {
        let q = s.qvbr_quality.unwrap_or(24.0);
        cmd.extend(["--qvbr".to_string(), format!("{q}")]);
        let br_spec = parse_bitrate_spec(s.vbr_target.as_deref().or(s.bitrate.as_deref()));
        if let BitrateSpec::Positive(br) = br_spec {
            cmd.extend(["--max-bitrate".to_string(), br]);
        }
    } else {
        let br_spec = parse_bitrate_spec(s.vbr_target.as_deref().or(s.bitrate.as_deref()));
        if let Some(q) = s.qvbr_quality {
            if family == RigayaFamily::NVEncC {
                let target = match br_spec {
                    BitrateSpec::Positive(br) => br,
                    BitrateSpec::Zero | BitrateSpec::Unspecified => "0".to_string(),
                };
                cmd.extend([
                    "--vbr".to_string(),
                    target,
                    "--vbr-quality".to_string(),
                    format!("{q}"),
                ]);
            } else {
                cmd.extend(["--qvbr".to_string(), format!("{q}")]);
                if let BitrateSpec::Positive(br) = br_spec {
                    cmd.extend(["--max-bitrate".to_string(), br]);
                }
            }
        } else {
            let target = match br_spec {
                BitrateSpec::Positive(br) => br,
                BitrateSpec::Zero => "0".to_string(),
                BitrateSpec::Unspecified => "6000".to_string(),
            };
            cmd.extend(["--vbr".to_string(), target]);
        }
    }

    if let Some(min_q) = s.min_q.as_deref().filter(|v| !v.trim().is_empty()) {
        cmd.extend(["--qp-min".to_string(), min_q.to_string()]);
    }
    if let Some(init_q) = s.init_q.as_deref().filter(|v| !v.trim().is_empty()) {
        cmd.extend(["--qp-init".to_string(), init_q.to_string()]);
    }
    if let Some(max_q) = s.max_q.as_deref().filter(|v| !v.trim().is_empty()) {
        cmd.extend(["--qp-max".to_string(), max_q.to_string()]);
    }

    if family == RigayaFamily::NVEncC {
        if !is_cqp {
            match s.aq.as_str() {
                "spatial" => cmd.push("--aq".to_string()),
                "temporal" => cmd.push("--aq-temporal".to_string()),
                "both" => {
                    cmd.push("--aq".to_string());
                    cmd.push("--aq-temporal".to_string());
                }
                _ => {}
            }
            if s.aq != "off" && s.aq_strength > 0 {
                cmd.extend(["--aq-strength".to_string(), s.aq_strength.to_string()]);
            }
            if !s.multipass.is_empty() && s.multipass != "none" {
                cmd.extend(["--multipass".to_string(), s.multipass.clone()]);
            }
        }
        if !s.mv_precision.is_empty() && s.mv_precision != "auto" {
            cmd.extend(["--mv-precision".to_string(), s.mv_precision.clone()]);
        }
        if !s.b_ref_mode.is_empty() && s.b_ref_mode != "disabled" {
            cmd.extend(["--bref-mode".to_string(), s.b_ref_mode.clone()]);
        }
    }

    if s.lookahead > 0 && !(family == RigayaFamily::NVEncC && is_cqp) {
        cmd.extend(["--lookahead".to_string(), s.lookahead.to_string()]);
    }
    if let Some(bf) = s.b_frames {
        let effective_bf =
            if family == RigayaFamily::NVEncC && codec == "hevc" && s.tune == "uhq" && !is_cqp {
                bf.max(4)
            } else {
                bf
            };
        cmd.extend(["--bframes".to_string(), effective_bf.to_string()]);
    }
    if let Some(rf) = s.ref_frames {
        cmd.extend(["--ref".to_string(), rf.to_string()]);
    }
    if s.metrics {
        cmd.push("--psnr".to_string());
        cmd.push("--ssim".to_string());
    }

    // Trim / Seek
    let vs = &video.video_settings;
    if vs.start_time > 0.0 {
        cmd.extend(["--seek".to_string(), format!("{}", vs.start_time)]);
    }
    let emit_end_time = vs.end_time > 0.0
        && (video.duration <= 0.0
            || ((video.duration - vs.end_time).abs() > 0.05 && vs.end_time < video.duration));
    if emit_end_time {
        cmd.extend(["--seekto".to_string(), format!("{}", vs.end_time)]);
    }
    if let Some(ref sfps) = vs.source_fps {
        if !sfps.trim().is_empty() {
            cmd.extend(["--fps".to_string(), sfps.clone()]);
        }
    }

    // Crop & Output Resolution
    if let Some(c) = vs.crop.filter(|c| !c.is_zero()) {
        cmd.extend([
            "--crop".to_string(),
            format!("{},{},{},{}", c.left, c.top, c.right, c.bottom),
        ]);
    }
    let out_dims = video.output_dimensions();
    if let Some((ow, oh)) = out_dims {
        cmd.extend(["--output-res".to_string(), format!("{ow}x{oh}")]);
    }
    let (in_w, in_h) = (video.width(), video.height());
    let is_resizing = out_dims.is_some_and(|(ow, oh)| ow != in_w || oh != in_h);
    let is_downscale_or_same =
        out_dims.is_some_and(|(ow, oh)| in_w > 0 && in_h > 0 && ow <= in_w && oh <= in_h);
    if family == RigayaFamily::NVEncC
        && is_resizing
        && !s.vpp_resize_algo.is_empty()
        && s.vpp_resize_algo != "auto"
    {
        let resize_opt = match s.vpp_resize_algo.as_str() {
            "ngx-vsr" | "nvvfx-superres" if is_downscale_or_same => "algo=spline36".to_string(),
            "ngx-vsr" => format!("algo=ngx-vsr,vsr-quality={}", s.vsr_quality.clamp(1, 4)),
            "nvvfx-superres" => format!(
                "algo=nvvfx-superres,superres-mode={},superres-strength={:.2}",
                s.superres_mode.min(1),
                s.superres_strength.clamp(0.0, 1.0)
            ),
            other => format!("algo={other}"),
        };
        cmd.extend(["--vpp-resize".to_string(), resize_opt]);
    }

    // Rotation, Flips & Deinterlace
    if vs.rotate != 0 {
        cmd.extend([
            "--vpp-rotate".to_string(),
            (vs.rotate as u32 * 90).to_string(),
        ]);
    }
    if vs.vertical_flip || vs.horizontal_flip {
        let flip_x = if vs.horizontal_flip { "true" } else { "false" };
        let flip_y = if vs.vertical_flip { "true" } else { "false" };
        cmd.extend([
            "--vpp-transform".to_string(),
            format!("flip_x={flip_x},flip_y={flip_y}"),
        ]);
    }
    if vs.deinterlace {
        cmd.push("--vpp-yadif".to_string());
    }

    // Metadata & Chapters
    if vs.remove_metadata {
        cmd.extend([
            "--video-metadata".to_string(),
            "clear".to_string(),
            "--metadata".to_string(),
            "clear".to_string(),
        ]);
    } else if vs.remove_hdr {
        cmd.extend([
            "--video-metadata".to_string(),
            "clear".to_string(),
            "--metadata".to_string(),
            "copy".to_string(),
        ]);
    } else {
        cmd.extend([
            "--video-metadata".to_string(),
            "copy".to_string(),
            "--metadata".to_string(),
            "copy".to_string(),
        ]);
    }
    if !vs.video_title.is_empty() {
        cmd.extend(["--metadata".to_string(), format!("title={}", vs.video_title)]);
    }
    if vs.copy_chapters {
        cmd.push("--chapter-copy".to_string());
    }

    // Color metadata & HDR10+ / Dolby Vision passthrough
    if !vs.remove_hdr {
        let colorprim = vs
            .color_primaries
            .as_deref()
            .filter(|v| !v.is_empty())
            .or_else(|| video.color_primaries());
        let transfer = vs
            .color_transfer
            .as_deref()
            .filter(|v| !v.is_empty())
            .or_else(|| video.color_transfer());
        let colormatrix = vs
            .color_space
            .as_deref()
            .filter(|v| !v.is_empty())
            .or_else(|| video.color_space());
        if let Some(cp) = colorprim {
            cmd.extend(["--colorprim".to_string(), cp.to_string()]);
        }
        if let Some(tr) = transfer {
            cmd.extend(["--transfer".to_string(), tr.to_string()]);
        }
        if let Some(cm) = colormatrix {
            cmd.extend(["--colormatrix".to_string(), cm.to_string()]);
        }
        let is_hdr10 = video.master_display().is_some()
            || video.cll().is_some()
            || matches!(transfer, Some("smpte2084"));
        if is_hdr10 {
            cmd.extend([
                "--master-display".to_string(),
                "copy".to_string(),
                "--max-cll".to_string(),
                "copy".to_string(),
            ]);
        }
        let has_hdr10_plus_side_data = video
            .current_video_stream()
            .and_then(|st| st.get("side_data_list"))
            .and_then(serde_json::Value::as_array)
            .map(|list| {
                list.iter().any(|sd| {
                    sd.get("side_data_type")
                        .and_then(serde_json::Value::as_str)
                        .map(|t| t.contains("2094-40") || t.contains("HDR10+"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if !video.hdr10_plus.is_empty() || has_hdr10_plus_side_data {
            cmd.extend(["--dhdr10-info".to_string(), "copy".to_string()]);
        }
        let has_dovi = video
            .current_video_stream()
            .and_then(|st| st.get("side_data_list"))
            .and_then(serde_json::Value::as_array)
            .map(|list| {
                list.iter().any(|sd| {
                    sd.get("side_data_type")
                        .and_then(serde_json::Value::as_str)
                        .map(|t| t.contains("DOVI") || t.contains("Dolby Vision"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if has_dovi && family == RigayaFamily::NVEncC {
            cmd.extend([
                "--dolby-vision-rpu".to_string(),
                "copy".to_string(),
                "--dolby-vision-profile".to_string(),
                "copy".to_string(),
            ]);
            if vs.crop.is_some_and(|c| !c.is_zero()) {
                cmd.extend(["--dolby-vision-rpu-prm".to_string(), "crop=true".to_string()]);
            }
        }
    }

    // Dual NVENC / Split encode / Parallel chunks for RTX 40xx/50xx on NVEncC
    if family == RigayaFamily::NVEncC {
        if s.split_mode == "parallel" {
            cmd.extend(["--parallel".to_string(), "auto".to_string()]);
        } else if s.split_mode == "none" || (!s.split_enc && s.split_mode == "split") {
            // Explicitly disabled
        } else if codec == "hevc" || codec == "av1" {
            let mode = match s.split_mode.as_str() {
                "auto" => "auto",
                "forced_2" | "forced_3" | "forced_4" | "auto_forced" => s.split_mode.as_str(),
                _ => "auto_forced",
            };
            if s.split_enc
                || s.split_mode != "split"
                || config.prefer_cuda_pipeline == Some(true)
            {
                cmd.extend(["--split-enc".to_string(), mode.to_string()]);
            }
        }
        if !s.extra.contains("--output-buf") {
            cmd.extend(["--output-buf".to_string(), "64".to_string()]);
        }
        if !s.extra.contains("--output-thread") {
            cmd.extend(["--output-thread".to_string(), "1".to_string()]);
        }
    }

    // Per-track Audio & Subtitle mapping (1-based indices within source audio/subtitle streams)
    let enabled_audio_ids: Vec<String> = video
        .audio_tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.enabled)
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    if !enabled_audio_ids.is_empty() {
        cmd.push("--audio-copy".to_string());
        cmd.push(enabled_audio_ids.join(","));
    }

    let is_mp4 = video
        .video_settings
        .output_path
        .as_deref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "mp4" | "m4v" | "mov"))
        .unwrap_or(false);
    let enabled_sub_ids: Vec<String> = video
        .subtitle_tracks
        .iter()
        .filter(|t| !t.external)
        .enumerate()
        .filter(|(_, t)| t.enabled && !t.burn_in && (!is_mp4 || t.is_mp4_copy_compatible()))
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    if !enabled_sub_ids.is_empty() {
        cmd.push("--sub-copy".to_string());
        cmd.push(enabled_sub_ids.join(","));
    }

    // Hardware decoding
    if s.hw_decode {
        cmd.push("--avhw".to_string());
    }

    if !s.extra.trim().is_empty() {
        cmd.extend(split_extra_args(&s.extra)?);
    }

    if let Some(ref out) = video.video_settings.output_path {
        cmd.extend(["-o".to_string(), out.to_string_lossy().to_string()]);
    }

    Ok(vec![CommandSpec::new(
        cmd,
        format!("{} {} encode", family.label(), codec.to_uppercase()),
        exe,
    )])
}
