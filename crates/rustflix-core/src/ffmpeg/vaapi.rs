const QUALITY_MODES: &[&str] = &["CQP", "ICQ"];
const BITRATE_MODES: &[&str] = &["CBR", "VBR", "AVBR"];

/// Software pixel format frames are converted to before `hwupload`.
pub fn vaapi_sw_format(bit_depth: &str) -> &'static str {
    if bit_depth.starts_with("10") {
        "p010le"
    } else {
        "nv12"
    }
}

pub fn vaapi_level_args(level: Option<&str>) -> Vec<String> {
    match level {
        Some(l) if !l.trim().is_empty() && l.to_lowercase() != "auto" => {
            vec!["-level".to_string(), l.to_string()]
        }
        _ => Vec::new(),
    }
}

/// Rate control arguments for `*_vaapi` encoders.
pub fn vaapi_rate_control_args(
    rc_mode: &str,
    bitrate: Option<&str>,
    qp: Option<i32>,
    explicit_qp: bool,
) -> Vec<String> {
    let mut mode = if rc_mode.trim().is_empty() {
        "auto"
    } else {
        rc_mode
    };
    let has_bitrate = bitrate.map(|b| !b.trim().is_empty()).unwrap_or(false);
    let has_quality = qp.is_some();

    let mut args = Vec::new();
    if (QUALITY_MODES.contains(&mode) && !has_quality)
        || ((BITRATE_MODES.contains(&mode) || mode == "QVBR") && !has_bitrate)
    {
        mode = "fallback";
    }
    if mode != "fallback" {
        args.push("-rc_mode".to_string());
        args.push(mode.to_string());
    }

    if has_bitrate && !QUALITY_MODES.contains(&mode) {
        if let Some(br) = bitrate {
            args.push("-b:v".to_string());
            args.push(br.to_string());
        }
    }

    let use_quality = has_quality
        && (QUALITY_MODES.contains(&mode)
            || mode == "QVBR"
            || ((mode == "auto" || mode == "fallback") && !has_bitrate));
    if use_quality {
        if let Some(q) = qp {
            if mode == "ICQ" || mode == "QVBR" || !explicit_qp {
                args.push("-global_quality".to_string());
            } else {
                args.push("-qp".to_string());
            }
            args.push(q.to_string());
        }
    }

    args
}
