use crate::models::tracks::SubtitleKind;
use crate::models::video::Crop;
use crate::path_utils::{quoted_path, validate_ffmpeg_color};

#[derive(Debug, Clone, Default)]
pub struct FilterParams {
    pub selected_track: usize,
    pub source_path: Option<String>,
    pub crop: Option<Crop>,
    pub scale: Option<String>,
    pub scale_filter: String,
    pub sar: Option<String>,
    pub remove_hdr: bool,
    pub cuda_pipeline: bool,
    pub vaapi: bool,
    pub vaapi_format: String,
    pub rotate: u8,
    pub vertical_flip: bool,
    pub horizontal_flip: bool,
    pub burn_in_subtitle_track: Option<usize>,
    pub burn_in_subtitle_type: Option<SubtitleKind>,
    pub burn_in_file_index: usize,
    pub source_width: Option<u32>,
    pub source_height: Option<u32>,
    pub custom_filters: Option<String>,
    pub start_filters: Option<String>,
    pub raw_filters: bool,
    pub deinterlace: bool,
    pub deinterlace_filter: String,
    pub contrast: Option<String>,
    pub brightness: Option<String>,
    pub saturation: Option<String>,
    pub gamma: Option<String>,
    pub hue: Option<String>,
    pub sharpen: Option<String>,
    pub vibrance: Option<String>,
    pub colorbalance: Option<String>,
    pub color_temperature: Option<String>,
    pub curves_preset: Option<String>,
    pub lut3d_path: Option<String>,
    pub unsharp: Option<String>,
    pub deflicker: Option<String>,
    pub pad_aspect: Option<String>,
    pub pad_color: String,
    pub enable_opencl: bool,
    pub tone_map: String,
    pub video_speed: f64,
    pub reverse_video: bool,
    pub deblock: Option<String>,
    pub deblock_size: u32,
    pub denoise: Option<String>,
    pub color_transfer: Option<String>,
    pub color_primaries: Option<String>,
    pub color_space: Option<String>,
    pub source_pix_fmt: Option<String>,
    pub target_pix_fmt: Option<String>,
}

impl FilterParams {
    pub fn with_defaults() -> Self {
        Self {
            scale_filter: "lanczos".to_string(),
            vaapi_format: "nv12".to_string(),
            deinterlace_filter: "yadif".to_string(),
            pad_color: "black".to_string(),
            tone_map: "hable".to_string(),
            video_speed: 1.0,
            deblock_size: 4,
            ..Self::default()
        }
    }
}

fn subtitle_original_size(
    source_width: Option<u32>,
    source_height: Option<u32>,
    crop: Option<&Crop>,
    rotate: u8,
    pad_aspect: Option<&str>,
) -> String {
    if let Some(pa) = pad_aspect {
        if !pa.is_empty() && pa != "none" {
            return String::new();
        }
    }
    let (mut width, mut height) = match crop {
        Some(c) if c.width > 0 && c.height > 0 => (c.width, c.height),
        _ => match (source_width, source_height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => (w, h),
            _ => return String::new(),
        },
    };
    if rotate == 1 || rotate == 3 {
        std::mem::swap(&mut width, &mut height);
    }
    format!(":original_size={width}x{height}")
}

/// Build the `-filter_complex` string and return either raw string (when `raw_filters`) or `["-filter_complex", ..., "-map", "[v]"]`.
pub fn generate_filters(params: &FilterParams) -> Vec<String> {
    let raw = generate_filter_complex(params);
    if params.raw_filters {
        if raw.is_empty() {
            Vec::new()
        } else {
            vec![raw]
        }
    } else if raw.is_empty() {
        Vec::new()
    } else {
        vec![
            "-filter_complex".to_string(),
            raw,
            "-map".to_string(),
            "[v]".to_string(),
        ]
    }
}

/// Generate the exact FFmpeg `-filter_complex` expression matching FastFlix's filter order.
pub fn generate_filter_complex(p: &FilterParams) -> String {
    if p.cuda_pipeline {
        return generate_cuda_filter_complex(p);
    }

    let mut filter_list: Vec<String> = Vec::new();

    if let Some(ref sf) = p.start_filters {
        if !sf.trim().is_empty() {
            filter_list.push(sf.clone());
        }
    }
    if p.deinterlace {
        let di = if p.deinterlace_filter.trim().is_empty() {
            "yadif"
        } else {
            p.deinterlace_filter.as_str()
        };
        filter_list.push(di.to_string());
    }
    if let Some(ref c) = p.crop {
        if c.width > 0 && c.height > 0 {
            filter_list.push(format!(
                "crop={}:{}:{}:{}",
                c.width, c.height, c.left, c.top
            ));
        }
    }
    if let Some(ref scale) = p.scale {
        if !scale.trim().is_empty() {
            let sf = if p.scale_filter.is_empty() {
                "lanczos"
            } else {
                p.scale_filter.as_str()
            };
            filter_list.push(format!("scale={scale}:flags={sf},setsar=1:1"));
        }
    } else if let Some(ref sar) = p.sar {
        if !sar.is_empty() && sar != "1:1" && sar != "1/1" {
            filter_list.push("setsar=1:1".to_string());
        }
    }
    match p.rotate {
        1 => filter_list.push("transpose=1".to_string()),
        2 => filter_list.push("transpose=2,transpose=2".to_string()),
        3 => filter_list.push("transpose=2".to_string()),
        _ => {}
    }
    if p.vertical_flip {
        filter_list.push("vflip".to_string());
    }
    if p.horizontal_flip {
        filter_list.push("hflip".to_string());
    }

    if let Some(ref pa) = p.pad_aspect {
        if !pa.is_empty() && pa != "none" {
            if let Some((num_s, den_s)) = pa.split_once(':') {
                if let (Ok(num), Ok(den)) = (num_s.parse::<f64>(), den_s.parse::<f64>()) {
                    if den > 0.0 {
                        let ratio = num / den;
                        let color = validate_ffmpeg_color(&p.pad_color, "black");
                        filter_list.push(format!(
                            "pad=w=if(gt(a\\,{ratio})\\,iw\\,ceil(ih*{ratio}/2)*2):h=if(gt(a\\,{ratio})\\,ceil(iw/{ratio}/2)*2\\,ih):x=(ow-iw)/2:y=(oh-ih)/2:color={color}"
                        ));
                    }
                }
            }
        }
    }

    if (p.video_speed - 1.0).abs() > f64::EPSILON && p.video_speed > 0.0 {
        filter_list.push(format!("setpts={}*PTS", p.video_speed));
    }

    let is_bitmap = p
        .burn_in_subtitle_type
        .map(SubtitleKind::is_bitmap)
        .unwrap_or(false);

    let mut text_sub_filter = if let Some(track_idx) = p.burn_in_subtitle_track {
        if !is_bitmap {
            let src = p.source_path.as_deref().unwrap_or("");
            let orig = subtitle_original_size(
                p.source_width,
                p.source_height,
                p.crop.as_ref(),
                p.rotate,
                p.pad_aspect.as_deref(),
            );
            Some(format!(
                "subtitles='{}':si={track_idx}{orig}",
                quoted_path(src)
            ))
        } else {
            None
        }
    } else {
        None
    };

    if p.reverse_video {
        if let Some(tsf) = text_sub_filter.take() {
            filter_list.push(tsf);
        }
        filter_list.push("reverse".to_string());
    }

    if let Some(ref deblock) = p.deblock {
        if !deblock.trim().is_empty() {
            filter_list.push(format!("deblock=filter={deblock}:block={}", p.deblock_size));
        }
    }

    if let Some(ref denoise) = p.denoise {
        if !denoise.trim().is_empty() {
            if denoise.starts_with("nlmeans_opencl") {
                if p.enable_opencl {
                    let src_pix = p.source_pix_fmt.as_deref().unwrap_or("");
                    let bits_fmt = if src_pix.contains("10")
                        || src_pix.contains("12")
                        || src_pix.contains("16")
                    {
                        "p010"
                    } else {
                        "yuv420p"
                    };
                    filter_list.push(format!(
                        "format={bits_fmt},hwupload,{denoise},hwdownload,format={bits_fmt}"
                    ));
                } else {
                    filter_list.push(denoise.replacen("nlmeans_opencl", "nlmeans", 1));
                }
            } else {
                filter_list.push(denoise.clone());
            }
        }
    }

    if let Some(ref df) = p.deflicker {
        if !df.trim().is_empty() {
            filter_list.push(df.clone());
        }
    }
    if let Some(ref us) = p.unsharp {
        if !us.trim().is_empty() {
            filter_list.push(us.clone());
        }
    }

    let software_tonemap = if p.remove_hdr && !p.enable_opencl && !p.vaapi {
        let tin = p
            .color_transfer
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("smpte2084");
        let pin = p
            .color_primaries
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("bt2020");
        let min_val = p
            .color_space
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("bt2020nc");
        let target = p.target_pix_fmt.as_deref().unwrap_or("");
        let keep_bits =
            target.starts_with("yuv") && (target.contains("10") || target.contains("12"));
        let out_fmt = if keep_bits { target } else { "yuv420p" };
        let tm = if p.tone_map.trim().is_empty() {
            "hable"
        } else {
            p.tone_map.as_str()
        };
        Some(format!(
            "zscale=tin={tin}:pin={pin}:min={min_val}:t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap={tm}:desat=0,zscale=t=bt709:m=bt709:r=tv,format={out_fmt}"
        ))
    } else {
        None
    };

    let bitmap_burn_in = p.burn_in_subtitle_track.is_some() && is_bitmap;
    let tonemap_before_overlay = if bitmap_burn_in {
        software_tonemap.clone()
    } else {
        None
    };
    if let Some(ref tm) = software_tonemap {
        if !bitmap_burn_in {
            filter_list.push(tm.clone());
        }
    }

    let mut eq_filters = Vec::new();
    if let Some(ref b) = p.brightness {
        if !b.trim().is_empty() {
            eq_filters.push(format!("brightness={b}"));
        }
    }
    if let Some(ref s) = p.saturation {
        if !s.trim().is_empty() {
            eq_filters.push(format!("saturation={s}"));
        }
    }
    if let Some(ref c) = p.contrast {
        if !c.trim().is_empty() {
            eq_filters.push(format!("contrast={c}"));
        }
    }
    if let Some(ref g) = p.gamma {
        if !g.trim().is_empty() {
            eq_filters.push(format!("gamma={g}"));
        }
    }
    if !eq_filters.is_empty() {
        filter_list.push(format!("eq={}", eq_filters.join(":")));
    }

    if let Some(ref h) = p.hue {
        if !h.trim().is_empty() {
            filter_list.push(format!("hue=h={h}"));
        }
    }
    if let Some(ref v) = p.vibrance {
        if !v.trim().is_empty() {
            filter_list.push(format!("vibrance=intensity={v}"));
        }
    }
    if let Some(ref cb) = p.colorbalance {
        if !cb.trim().is_empty() {
            filter_list.push(cb.clone());
        }
    }
    if let Some(ref ct) = p.color_temperature {
        if !ct.trim().is_empty() {
            filter_list.push(format!("colortemperature=temperature={ct}"));
        }
    }
    if let Some(ref cp) = p.curves_preset {
        if !cp.trim().is_empty() {
            filter_list.push(format!("curves=preset={cp}"));
        }
    }
    if let Some(ref lut) = p.lut3d_path {
        if !lut.trim().is_empty() {
            filter_list.push(format!("lut3d=file='{}'", quoted_path(lut)));
        }
    }
    if let Some(ref sh) = p.sharpen {
        if !sh.trim().is_empty() {
            filter_list.push(format!("cas=strength={sh}"));
        }
    }

    let mut vaapi_tail = if p.vaapi {
        let fmt = if p.vaapi_format.is_empty() {
            "nv12"
        } else {
            p.vaapi_format.as_str()
        };
        format!("format={fmt},hwupload")
    } else {
        String::new()
    };

    if p.remove_hdr {
        let tm = if p.tone_map.trim().is_empty() {
            "hable"
        } else {
            p.tone_map.as_str()
        };
        if p.enable_opencl && !p.vaapi {
            filter_list.push(format!(
                "format=p010,hwupload,tonemap_opencl=tonemap={tm}:desat=0:r=tv:p=bt709:t=bt709:m=bt709:format=nv12,hwdownload,format=nv12"
            ));
        } else if p.vaapi {
            let fmt = if p.vaapi_format == "p010le" {
                "p010"
            } else {
                "nv12"
            };
            vaapi_tail = format!(
                "format=p010le,hwupload,tonemap_vaapi=format={fmt}:p=bt709:t=bt709:m=bt709"
            );
        }
    }

    let mut filters = filter_list.join(",");
    if let Some(ref cf) = p.custom_filters {
        if !cf.trim().is_empty() {
            if filters.is_empty() {
                filters = cf.clone();
            } else {
                filters = format!("{filters},{cf}");
            }
        }
    }

    if !vaapi_tail.is_empty() {
        if let Some(ref mut tsf) = text_sub_filter {
            *tsf = format!("{tsf},{vaapi_tail}");
        } else if filters.is_empty() {
            filters = vaapi_tail;
        } else {
            filters = format!("{filters},{vaapi_tail}");
        }
    }

    if let Some(track_idx) = p.burn_in_subtitle_track {
        if bitmap_burn_in {
            let mut base = format!("[0:{}]", p.selected_track);
            let mut prefix = String::new();
            if let Some(tm) = tonemap_before_overlay {
                prefix = format!("{base}{tm}[tonemapped];");
                base = "[tonemapped]".to_string();
            }
            let overlay = format!("{base}[{}:{track_idx}]overlay", p.burn_in_file_index);
            if filters.is_empty() {
                format!("{prefix}{overlay}[v]")
            } else {
                format!("{prefix}{overlay}[subbed];[subbed]{filters}[v]")
            }
        } else {
            let filter_prefix = if filters.is_empty() {
                String::new()
            } else {
                format!("{filters},")
            };
            if let Some(tsf) = text_sub_filter {
                format!("[0:{}]{filter_prefix}{tsf}[v]", p.selected_track)
            } else {
                format!("[0:{}]{filters}[v]", p.selected_track)
            }
        }
    } else if !filters.is_empty() {
        format!("[0:{}]{filters}[v]", p.selected_track)
    } else {
        String::new()
    }
}

/// Generate a pure GPU VRAM CUDA filter chain (`yadif_cuda`/`bwdif_cuda`, `scale_cuda`, `transpose_cuda`).
fn generate_cuda_filter_complex(p: &FilterParams) -> String {
    let mut filter_list: Vec<String> = Vec::new();

    if p.deinterlace {
        let di = p.deinterlace_filter.trim().to_lowercase();
        let cuda_di = match di.as_str() {
            "bwdif" | "bwdif_cuda" => "bwdif_cuda",
            _ => "yadif_cuda",
        };
        filter_list.push(cuda_di.to_string());
    }

    let cuda_fmt = p
        .target_pix_fmt
        .as_deref()
        .and_then(crate::ffmpeg::nvenc::cuda_format_for_pix_fmt);
    let src_is_10bit = p
        .source_pix_fmt
        .as_deref()
        .map(|s| s.contains("10") || s.contains("p010"))
        .unwrap_or(false);
    let need_fmt_convert = match cuda_fmt {
        Some("p010le") => !src_is_10bit,
        Some("nv12") => src_is_10bit,
        _ => false,
    };

    if let Some(ref scale) = p.scale {
        if let Some((w, h)) = scale.trim().split_once(':') {
            let mut opts = vec![
                format!("w={w}"),
                format!("h={h}"),
                "interp_algo=lanczos".to_string(),
            ];
            if let Some(fmt) = cuda_fmt {
                opts.push(format!("format={fmt}"));
            }
            filter_list.push(format!("scale_cuda={}", opts.join(":")));
        } else if !scale.trim().is_empty() {
            let mut opts = vec![
                format!("w={}", scale.trim()),
                "h=-2".to_string(),
                "interp_algo=lanczos".to_string(),
            ];
            if let Some(fmt) = cuda_fmt {
                opts.push(format!("format={fmt}"));
            }
            filter_list.push(format!("scale_cuda={}", opts.join(":")));
        }
    } else if need_fmt_convert {
        if let Some(fmt) = cuda_fmt {
            filter_list.push(format!("scale_cuda=format={fmt}"));
        }
    }

    match p.rotate {
        1 => filter_list.push("transpose_cuda=dir=clock".to_string()),
        2 => filter_list.push("transpose_cuda=dir=reversal".to_string()),
        3 => filter_list.push("transpose_cuda=dir=cclock".to_string()),
        _ => {}
    }

    if filter_list.is_empty() {
        String::new()
    } else {
        format!("[0:{}]{}[v]", p.selected_track, filter_list.join(","))
    }
}
