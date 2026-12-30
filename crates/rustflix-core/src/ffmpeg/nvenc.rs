/// Optional advanced NVENC CLI arguments (nothing emitted for default values).
#[allow(clippy::too_many_arguments)]
pub fn nvenc_advanced_args(
    tf_level: &str,
    lookahead_level: &str,
    split_encode_mode: &str,
    weighted_pred: bool,
    unidir_b: bool,
    no_scenecut: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    if tf_level != "default" {
        args.push("-tf_level".to_string());
        args.push(tf_level.to_string());
    }
    if lookahead_level != "default" {
        args.push("-lookahead_level".to_string());
        args.push(lookahead_level.to_string());
    }
    if split_encode_mode != "default" {
        args.push("-split_encode_mode".to_string());
        args.push(split_encode_mode.to_string());
    }
    if weighted_pred {
        args.push("-weighted_pred".to_string());
        args.push("1".to_string());
        args.push("-bf".to_string());
        args.push("0".to_string());
    }
    if unidir_b {
        args.push("-unidir_b".to_string());
        args.push("1".to_string());
    }
    if no_scenecut {
        args.push("-no-scenecut".to_string());
        args.push("1".to_string());
    }
    args
}

use crate::models::video::Video;

pub fn uses_cq(bitrate: Option<&str>, cq: i32) -> bool {
    bitrate.map(|b| b.trim().is_empty()).unwrap_or(true) && cq > 0
}

/// Map target pixel format to the CUDA hardware frame format accepted by `scale_cuda`.
pub fn cuda_format_for_pix_fmt(pix_fmt: &str) -> Option<&'static str> {
    match pix_fmt {
        "p010le" | "p010" | "yuv420p10le" => Some("p010le"),
        "nv12" | "yuv420p" | "" => Some("nv12"),
        _ => None,
    }
}

/// Returns true when the source stream and active video filters can run completely in GPU VRAM
/// via `-hwaccel cuda -hwaccel_output_format cuda` + CUDA filters (`scale_cuda`, `yadif_cuda`,
/// `bwdif_cuda`, `transpose_cuda`).
pub fn can_use_cuda_pipeline(video: &Video, target_pix_fmt: &str) -> bool {
    if cuda_format_for_pix_fmt(target_pix_fmt).is_none() {
        return false;
    }

    let Some(stream) = video.current_video_stream() else {
        return false;
    };
    let codec = stream
        .get("codec_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let src_pix = stream
        .get("pix_fmt")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let bit_depth = stream
        .get("bit_depth")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_else(|| {
            if src_pix.contains("10") {
                10
            } else if src_pix.contains("12") {
                12
            } else {
                8
            }
        });

    let nvdec_supported = match codec.as_str() {
        // NVDEC does not decode 10-bit H.264 (Hi10P).
        "h264" => bit_depth <= 8 && !src_pix.contains("10") && !src_pix.contains("12"),
        "hevc" | "av1" | "vp9" => bit_depth <= 10,
        "vp8" | "mpeg2video" | "mpeg4" | "vc1" => true,
        _ => false,
    };
    if !nvdec_supported {
        return false;
    }

    // Require square pixels (non-square SAR requires CPU setsar or scale reset_sar edge cases).
    let sar = video.sar().trim();
    if !sar.is_empty() && sar != "1:1" && sar != "1/1" && sar != "0:1" && sar != "0/1" && sar != "N/A"
    {
        return false;
    }

    let vs = &video.video_settings;
    // Deinterlace is GPU-capable only for yadif / bwdif.
    if vs.deinterlace {
        let di = vs.deinterlace_filter.trim().to_lowercase();
        if !di.is_empty() && di != "yadif" && di != "bwdif" && di != "yadif_cuda" && di != "bwdif_cuda"
        {
            return false;
        }
    }

    !has_cpu_only_video_filters(video)
}

/// Returns true when any CPU-only video filter is active (excluding GPU-capable scaling,
/// yadif/bwdif deinterlace, and 90/180/270 rotate).
pub fn has_cpu_only_video_filters(video: &Video) -> bool {
    let vs = &video.video_settings;
    let has_opt = |o: &Option<String>| {
        o.as_deref()
            .is_some_and(|s| !s.trim().is_empty() && s.trim() != "none")
    };
    let has_burn_in = video.subtitle_tracks.iter().any(|t| t.enabled && t.burn_in);

    vs.crop.is_some_and(|c| !c.is_zero())
        || vs.vertical_flip
        || vs.horizontal_flip
        || vs.remove_hdr
        || vs.reverse_video
        || (vs.video_speed - 1.0).abs() > 1e-6
        || has_burn_in
        || has_opt(&vs.denoise)
        || has_opt(&vs.deblock)
        || has_opt(&vs.sharpen)
        || has_opt(&vs.unsharp)
        || has_opt(&vs.deflicker)
        || has_opt(&vs.pad_aspect)
        || has_opt(&vs.brightness)
        || has_opt(&vs.contrast)
        || has_opt(&vs.saturation)
        || has_opt(&vs.gamma)
        || has_opt(&vs.hue)
        || has_opt(&vs.vibrance)
        || has_opt(&vs.color_temperature)
        || has_opt(&vs.curves_preset)
        || has_opt(&vs.colorbalance)
        || has_opt(&vs.lut3d_path)
        || has_opt(&vs.custom_filters)
}

/// Legacy helper kept for compatibility — returns true if any CPU-only filter is active.
pub fn has_cpu_video_filters(video: &Video) -> bool {
    has_cpu_only_video_filters(video)
}
