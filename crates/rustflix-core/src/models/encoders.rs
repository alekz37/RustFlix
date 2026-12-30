use serde::{Deserialize, Serialize};

/// Legacy NVENC preset aliases removed in FFmpeg 9.0, mapped to `(p1..p7, optional_tune)`.
pub fn migrate_legacy_nvenc_preset(preset: &str) -> Option<(&'static str, Option<&'static str>)> {
    match preset {
        "default" => Some(("p4", None)),
        "hp" => Some(("p1", None)),
        "hq" => Some(("p7", None)),
        "bd" => Some(("p5", None)),
        "ll" => Some(("p4", Some("ll"))),
        "llhp" => Some(("p1", Some("ll"))),
        "llhq" => Some(("p7", Some("ll"))),
        "lossless" => Some(("p4", Some("lossless"))),
        "losslesshp" => Some(("p1", Some("lossless"))),
        _ => None,
    }
}

/// Legacy NVENC rate control values mapped to supported ones.
pub fn migrate_legacy_nvenc_rc(rc: &str) -> Option<&'static str> {
    match rc {
        "vbr_minqp" | "vbr_2pass" | "vbr_hq" | "ll_2pass_quality" | "ll_2pass_size" => Some("vbr"),
        "cbr_hq" | "cbr_ld_hq" => Some("cbr"),
        _ => None,
    }
}

/// Normalize legacy NVENC preset/rc fields in-place.
pub fn migrate_legacy_nvenc_options(
    preset: &mut String,
    tune: &mut String,
    rc: &mut Option<String>,
) {
    if let Some((new_preset, new_tune)) = migrate_legacy_nvenc_preset(preset.as_str()) {
        *preset = new_preset.to_string();
        if let Some(t) = new_tune {
            *tune = t.to_string();
        }
    }
    if let Some(ref current_rc) = rc {
        if let Some(new_rc) = migrate_legacy_nvenc_rc(current_rc.as_str()) {
            *rc = Some(new_rc.to_string());
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct X264Settings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub preset: String,
    pub profile: String,
    pub tune: Option<String>,
    pub aq_mode: String,
    pub psy_rd: Option<String>,
    pub level: String,
    pub crf: Option<f64>,
    pub bitrate: Option<String>,
    pub bitrate_passes: u8,
    pub x264_params: Vec<String>,
    pub lossless: bool,
}

impl Default for X264Settings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            preset: "medium".to_string(),
            profile: "default".to_string(),
            tune: None,
            aq_mode: "default".to_string(),
            psy_rd: None,
            level: "auto".to_string(),
            crf: Some(23.0),
            bitrate: None,
            bitrate_passes: 2,
            x264_params: Vec::new(),
            lossless: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct X265Settings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub preset: String,
    pub intra_encoding: bool,
    pub profile: String,
    pub tune: String,
    pub hdr10: bool,
    pub hdr10_opt: bool,
    pub dhdr10_opt: bool,
    pub repeat_headers: bool,
    pub aq_mode: i32,
    pub hdr10plus_metadata: String,
    pub crf: Option<f64>,
    pub bitrate: Option<String>,
    pub x265_params: Vec<String>,
    pub bframes: i32,
    pub lossless: bool,
    pub b_adapt: i32,
    pub intra_refresh: bool,
    pub intra_smoothing: bool,
    pub frame_threads: i32,
    pub bitrate_passes: u8,
    pub gop: Option<i32>,
}

impl Default for X265Settings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p10le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            preset: "medium".to_string(),
            intra_encoding: false,
            profile: "default".to_string(),
            tune: "default".to_string(),
            hdr10: false,
            hdr10_opt: false,
            dhdr10_opt: false,
            repeat_headers: false,
            aq_mode: 2,
            hdr10plus_metadata: String::new(),
            crf: Some(22.0),
            bitrate: None,
            x265_params: Vec::new(),
            bframes: 4,
            lossless: false,
            b_adapt: 2,
            intra_refresh: false,
            intra_smoothing: true,
            frame_threads: 0,
            bitrate_passes: 2,
            gop: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HevcNvencSettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub preset: String,
    pub profile: String,
    pub tune: String,
    pub bitrate: Option<String>,
    pub qp: Option<f64>,
    pub cq: i32,
    pub spatial_aq: i32,
    pub temporal_aq: i32,
    pub aq_strength: i32,
    pub rc_lookahead: i32,
    pub rc: Option<String>,
    pub tier: String,
    pub level: Option<String>,
    pub gpu: i32,
    pub b_ref_mode: String,
    pub hw_accel: bool,
    pub multipass: String,
    pub tf_level: String,
    pub lookahead_level: String,
    pub split_encode_mode: String,
    pub weighted_pred: bool,
    pub unidir_b: bool,
    pub no_scenecut: bool,
}

impl Default for HevcNvencSettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "p010le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            preset: "p5".to_string(),
            profile: "main".to_string(),
            tune: "hq".to_string(),
            bitrate: Some("6000k".to_string()),
            qp: None,
            cq: 0,
            spatial_aq: 0,
            temporal_aq: 0,
            aq_strength: 8,
            rc_lookahead: 0,
            rc: None,
            tier: "main".to_string(),
            level: None,
            gpu: -1,
            b_ref_mode: "disabled".to_string(),
            hw_accel: true,
            multipass: "fullres".to_string(),
            tf_level: "default".to_string(),
            lookahead_level: "default".to_string(),
            split_encode_mode: "default".to_string(),
            weighted_pred: false,
            unidir_b: false,
            no_scenecut: false,
        }
    }
}

impl HevcNvencSettings {
    pub fn normalized(&self) -> Self {
        let mut s = self.clone();
        migrate_legacy_nvenc_options(&mut s.preset, &mut s.tune, &mut s.rc);
        s
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Av1NvencSettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub preset: String,
    pub tune: String,
    pub bitrate: Option<String>,
    pub qp: Option<f64>,
    pub cq: i32,
    pub spatial_aq: i32,
    pub temporal_aq: i32,
    pub aq_strength: i32,
    pub rc_lookahead: i32,
    pub rc: Option<String>,
    pub multipass: String,
    pub tier: String,
    pub level: Option<String>,
    pub gpu: i32,
    pub b_ref_mode: String,
    pub hw_accel: bool,
    pub tf_level: String,
    pub lookahead_level: String,
    pub split_encode_mode: String,
    pub weighted_pred: bool,
    pub no_scenecut: bool,
}

impl Default for Av1NvencSettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "p010le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            preset: "p5".to_string(),
            tune: "hq".to_string(),
            bitrate: None,
            qp: Some(28.0),
            cq: 0,
            spatial_aq: 1,
            temporal_aq: 1,
            aq_strength: 8,
            rc_lookahead: 16,
            rc: None,
            multipass: "fullres".to_string(),
            tier: "0".to_string(),
            level: None,
            gpu: -1,
            b_ref_mode: "middle".to_string(),
            hw_accel: true,
            tf_level: "default".to_string(),
            lookahead_level: "default".to_string(),
            split_encode_mode: "default".to_string(),
            weighted_pred: false,
            no_scenecut: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SvtAv1Settings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub tile_columns: String,
    pub tile_rows: String,
    pub scene_detection: bool,
    pub single_pass: bool,
    pub speed: String,
    pub tune: String,
    pub film_grain: i32,
    pub film_grain_denoise: bool,
    pub sharpness: String,
    pub fast_decode: String,
    pub enable_variance_boost: bool,
    pub variance_boost_strength: String,
    pub variance_octile: String,
    pub enable_tf: String,
    pub startup_mg_size: String,
    pub enable_qm: bool,
    pub qm_min: String,
    pub qm_max: String,
    pub qp: Option<f64>,
    pub qp_mode: String,
    pub bitrate: Option<String>,
    pub svtav1_params: Vec<String>,
    pub lossless: bool,
}

impl Default for SvtAv1Settings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p10le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            tile_columns: "0".to_string(),
            tile_rows: "0".to_string(),
            scene_detection: false,
            single_pass: false,
            speed: "7".to_string(),
            tune: "1".to_string(),
            film_grain: 0,
            film_grain_denoise: false,
            sharpness: "0".to_string(),
            fast_decode: "0".to_string(),
            enable_variance_boost: false,
            variance_boost_strength: "2".to_string(),
            variance_octile: "5".to_string(),
            enable_tf: "1".to_string(),
            startup_mg_size: "0".to_string(),
            enable_qm: false,
            qm_min: "8".to_string(),
            qm_max: "15".to_string(),
            qp: Some(24.0),
            qp_mode: "crf".to_string(),
            bitrate: None,
            svtav1_params: Vec::new(),
            lossless: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AomAv1Settings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub tile_columns: String,
    pub tile_rows: String,
    pub usage: String,
    pub row_mt: String,
    pub cpu_used: String,
    pub tune: String,
    pub denoise_noise_level: i32,
    pub aq_mode: String,
    pub crf: Option<f64>,
    pub bitrate: Option<String>,
    pub single_pass: bool,
    pub aom_params: Vec<String>,
    pub lossless: bool,
}

impl Default for AomAv1Settings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p10le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            tile_columns: "0".to_string(),
            tile_rows: "0".to_string(),
            usage: "good".to_string(),
            row_mt: "enabled".to_string(),
            cpu_used: "4".to_string(),
            tune: "ssim".to_string(),
            denoise_noise_level: 0,
            aq_mode: "default".to_string(),
            crf: Some(26.0),
            bitrate: None,
            single_pass: true,
            aom_params: Vec::new(),
            lossless: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Rav1eSettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub speed: String,
    pub tile_columns: String,
    pub tile_rows: String,
    pub tiles: String,
    pub single_pass: bool,
    pub tune: String,
    pub photon_noise: i32,
    pub scene_detection: bool,
    pub qp: Option<f64>,
    pub bitrate: Option<String>,
    pub rav1e_params: Vec<String>,
}

impl Default for Rav1eSettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p10le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            speed: "-1".to_string(),
            tile_columns: "-1".to_string(),
            tile_rows: "-1".to_string(),
            tiles: "0".to_string(),
            single_pass: false,
            tune: "Psychovisual".to_string(),
            photon_noise: 0,
            scene_detection: true,
            qp: Some(80.0),
            bitrate: None,
            rav1e_params: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VaapiH264Settings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub vaapi_device: String,
    pub async_depth: i32,
    pub b_depth: i32,
    pub idr_interval: i32,
    pub aud: bool,
    pub low_power: bool,
    pub level: Option<String>,
    pub rc_mode: String,
    pub bitrate: Option<String>,
    pub qp: Option<i32>,
}

impl Default for VaapiH264Settings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "nv12".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            vaapi_device: "/dev/dri/renderD128".to_string(),
            async_depth: 2,
            b_depth: 1,
            idr_interval: 0,
            aud: false,
            low_power: false,
            level: None,
            rc_mode: "CQP".to_string(),
            bitrate: None,
            qp: Some(24),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VaapiHevcSettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub vaapi_device: String,
    pub async_depth: i32,
    pub b_depth: i32,
    pub idr_interval: i32,
    pub aud: bool,
    pub low_power: bool,
    pub level: Option<String>,
    pub bit_depth: String,
    pub rc_mode: String,
    pub bitrate: Option<String>,
    pub qp: Option<i32>,
}

impl Default for VaapiHevcSettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "p010le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            vaapi_device: "/dev/dri/renderD128".to_string(),
            async_depth: 2,
            b_depth: 1,
            idr_interval: 0,
            aud: false,
            low_power: false,
            level: None,
            bit_depth: "10-bit".to_string(),
            rc_mode: "CQP".to_string(),
            bitrate: None,
            qp: Some(24),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct H264VideoToolboxSettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub profile: u8,
    pub allow_sw: bool,
    pub require_sw: bool,
    pub realtime: bool,
    pub frames_before: bool,
    pub frames_after: bool,
    pub q: Option<i32>,
    pub bitrate: Option<String>,
    pub constant_bit_rate: bool,
}

impl Default for H264VideoToolboxSettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            profile: 0,
            allow_sw: false,
            require_sw: false,
            realtime: false,
            frames_before: false,
            frames_after: false,
            q: Some(50),
            bitrate: None,
            constant_bit_rate: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HevcVideoToolboxSettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
    pub profile: u8,
    pub allow_sw: bool,
    pub require_sw: bool,
    pub realtime: bool,
    pub frames_before: bool,
    pub frames_after: bool,
    pub q: Option<i32>,
    pub bitrate: Option<String>,
    pub constant_bit_rate: bool,
}

impl Default for HevcVideoToolboxSettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "p010le".to_string(),
            extra: String::new(),
            extra_both_passes: false,
            profile: 0,
            allow_sw: false,
            require_sw: false,
            realtime: false,
            frames_before: false,
            frames_after: false,
            q: Some(50),
            bitrate: None,
            constant_bit_rate: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CopySettings {
    pub max_muxing_queue_size: String,
    pub pix_fmt: String,
    pub extra: String,
    pub extra_both_passes: bool,
}

impl Default for CopySettings {
    fn default() -> Self {
        Self {
            max_muxing_queue_size: "1024".to_string(),
            pix_fmt: "yuv420p".to_string(),
            extra: String::new(),
            extra_both_passes: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Vp9Settings {
    pub quality: String,
    pub speed: i32,
    pub crf: i32,
    pub bitrate: Option<String>,
    pub row_mt: bool,
    pub threads: i32,
    pub tile_columns: i32,
    pub tile_rows: i32,
    pub single_pass: bool,
    pub fast_first_pass: bool,
    pub profile: u8,
    pub auto_alt_ref: i32,
    pub lag_in_frames: i32,
    pub lossless: bool,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for Vp9Settings {
    fn default() -> Self {
        Self {
            quality: "good".to_string(),
            speed: 2,
            crf: 31,
            bitrate: None,
            row_mt: true,
            threads: 0,
            tile_columns: -1,
            tile_rows: -1,
            single_pass: true,
            fast_first_pass: false,
            profile: 2,
            auto_alt_ref: 0,
            lag_in_frames: 25,
            lossless: false,
            pix_fmt: "yuv420p10le".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VvcSettings {
    pub preset: String,
    pub qp: i32,
    pub bitrate: Option<String>,
    pub tier: String,
    pub level: String,
    pub period: i32,
    pub ifp: bool,
    pub threads: i32,
    pub vvc_params: Vec<String>,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for VvcSettings {
    fn default() -> Self {
        Self {
            preset: "medium".to_string(),
            qp: 26,
            bitrate: None,
            tier: "main".to_string(),
            level: "auto".to_string(),
            period: 0,
            ifp: false,
            threads: 0,
            vvc_params: Vec::new(),
            pix_fmt: "yuv420p10le".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SvtAv1AvifSettings {
    pub speed: String,
    pub crf: i32,
    pub tune: String,
    pub film_grain: i32,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for SvtAv1AvifSettings {
    fn default() -> Self {
        Self {
            speed: "6".to_string(),
            crf: 28,
            tune: "0".to_string(),
            film_grain: 0,
            pix_fmt: "yuv420p10le".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GifSettings {
    pub fps: i32,
    pub max_width: i32,
    pub max_colors: i32,
    pub dither: String,
    pub stats_mode: String,
    pub loop_count: i32,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for GifSettings {
    fn default() -> Self {
        Self {
            fps: 15,
            max_width: 640,
            max_colors: 256,
            dither: "bayer".to_string(),
            stats_mode: "diff".to_string(),
            loop_count: 0,
            pix_fmt: "rgb24".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GifskiSettings {
    pub fps: i32,
    pub quality: i32,
    pub max_width: i32,
    pub fast: bool,
    pub once: bool,
    pub extra_quality: bool,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for GifskiSettings {
    fn default() -> Self {
        Self {
            fps: 15,
            quality: 90,
            max_width: 640,
            fast: false,
            once: false,
            extra_quality: false,
            pix_fmt: "rgb24".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WebpSettings {
    pub quality: i32,
    pub compression: i32,
    pub preset: String,
    pub lossless: bool,
    pub loop_count: i32,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for WebpSettings {
    fn default() -> Self {
        Self {
            quality: 75,
            compression: 4,
            preset: "default".to_string(),
            lossless: false,
            loop_count: 0,
            pix_fmt: "yuv420p".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModifySettings {
    pub strip_metadata: bool,
    pub faststart: bool,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
    #[serde(default)]
    pub add_audio_track: String,
    #[serde(default)]
    pub add_subtitle_track: String,
}

impl Default for ModifySettings {
    fn default() -> Self {
        Self {
            strip_metadata: false,
            faststart: true,
            pix_fmt: "copy".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
            add_audio_track: String::new(),
            add_subtitle_track: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VaapiMpeg2Settings {
    pub vaapi_device: String,
    pub rc_mode: String,
    pub qp: Option<i32>,
    pub bitrate: Option<String>,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for VaapiMpeg2Settings {
    fn default() -> Self {
        Self {
            vaapi_device: "/dev/dri/renderD128".to_string(),
            rc_mode: "CQP".to_string(),
            qp: Some(12),
            bitrate: None,
            pix_fmt: "nv12".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VaapiVp9Settings {
    pub vaapi_device: String,
    pub rc_mode: String,
    pub qp: Option<i32>,
    pub bitrate: Option<String>,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
}

impl Default for VaapiVp9Settings {
    fn default() -> Self {
        Self {
            vaapi_device: "/dev/dri/renderD128".to_string(),
            rc_mode: "CQP".to_string(),
            qp: Some(26),
            bitrate: None,
            pix_fmt: "nv12".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RigayaSettings {
    pub preset: String,
    pub tune: String,
    pub profile: String,
    pub tier: String,
    pub level: String,
    pub rc_mode: String,
    pub cqp: String,
    pub bitrate: Option<String>,
    pub vbr_target: Option<String>,
    pub qvbr_quality: Option<f32>,
    pub min_q: Option<String>,
    pub init_q: Option<String>,
    pub max_q: Option<String>,
    pub aq: String,
    pub aq_strength: u8,
    pub multipass: String,
    pub mv_precision: String,
    pub lookahead: u16,
    pub b_ref_mode: String,
    pub b_frames: Option<u8>,
    pub ref_frames: Option<u8>,
    pub device: u8,
    pub metrics: bool,
    pub output_depth: u8,
    pub hw_decode: bool,
    pub split_enc: bool,
    pub split_mode: String,
    pub pix_fmt: String,
    pub max_muxing_queue_size: String,
    pub extra: String,
    pub vpp_resize_algo: String,
    pub vsr_quality: u8,
    pub superres_mode: u8,
    pub superres_strength: f32,
}

impl Default for RigayaSettings {
    fn default() -> Self {
        Self {
            preset: "P5".to_string(),
            tune: "default".to_string(),
            profile: "auto".to_string(),
            tier: "high".to_string(),
            level: "auto".to_string(),
            rc_mode: "cqp".to_string(),
            cqp: "20:23:25".to_string(),
            bitrate: None,
            vbr_target: None,
            qvbr_quality: None,
            min_q: None,
            init_q: None,
            max_q: None,
            aq: "off".to_string(),
            aq_strength: 0,
            multipass: "none".to_string(),
            mv_precision: "auto".to_string(),
            lookahead: 0,
            b_ref_mode: "disabled".to_string(),
            b_frames: None,
            ref_frames: None,
            device: 0,
            metrics: false,
            output_depth: 10,
            hw_decode: true,
            split_enc: true,
            split_mode: "split".to_string(),
            pix_fmt: "yuv420p10le".to_string(),
            max_muxing_queue_size: "1024".to_string(),
            extra: String::new(),
            vpp_resize_algo: "auto".to_string(),
            vsr_quality: 2,
            superres_mode: 1,
            superres_strength: 0.4,
        }
    }
}

/// Tagged union of all supported encoder settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EncoderSettings {
    #[serde(rename = "AVC (x264)")]
    X264(X264Settings),
    #[serde(rename = "HEVC (x265)")]
    X265(X265Settings),
    #[serde(rename = "HEVC (NVENC)")]
    HevcNvenc(HevcNvencSettings),
    #[serde(rename = "AV1 (NVENC)")]
    Av1Nvenc(Av1NvencSettings),
    #[serde(rename = "AV1 (SVT AV1)")]
    SvtAv1(SvtAv1Settings),
    #[serde(rename = "AV1 (AOM)")]
    AomAv1(AomAv1Settings),
    #[serde(rename = "AV1 (rav1e)")]
    Rav1e(Rav1eSettings),
    #[serde(rename = "VAAPI H264")]
    VaapiH264(VaapiH264Settings),
    #[serde(rename = "VAAPI HEVC")]
    VaapiHevc(VaapiHevcSettings),
    #[serde(rename = "VAAPI MPEG2")]
    VaapiMpeg2(VaapiMpeg2Settings),
    #[serde(rename = "VAAPI VP9")]
    VaapiVp9(VaapiVp9Settings),
    #[serde(rename = "H264 (Video Toolbox)")]
    H264VideoToolbox(H264VideoToolboxSettings),
    #[serde(rename = "HEVC (Video Toolbox)")]
    HevcVideoToolbox(HevcVideoToolboxSettings),
    #[serde(rename = "VP9")]
    Vp9(Vp9Settings),
    #[serde(rename = "VVC")]
    Vvc(VvcSettings),
    #[serde(rename = "AVIF (SVT AV1)")]
    SvtAv1Avif(SvtAv1AvifSettings),
    #[serde(rename = "GIF")]
    Gif(GifSettings),
    #[serde(rename = "GIF (gifski)", alias = "Gifski")]
    Gifski(GifskiSettings),
    #[serde(rename = "WebP")]
    Webp(WebpSettings),
    #[serde(rename = "Modify")]
    Modify(ModifySettings),
    #[serde(rename = "HEVC (NVEncC)", alias = "NVEncC HEVC")]
    NVEncCHevc(RigayaSettings),
    #[serde(rename = "AVC (NVEncC)", alias = "NVEncC AVC")]
    NVEncCAvc(RigayaSettings),
    #[serde(rename = "AV1 (NVEncC)", alias = "NVEncC AV1")]
    NVEncCAv1(RigayaSettings),
    #[serde(rename = "HEVC (QSVEncC)", alias = "QSVEncC HEVC")]
    QSVEncCHevc(RigayaSettings),
    #[serde(rename = "AVC (QSVEncC)", alias = "QSVEncC AVC")]
    QSVEncCAvc(RigayaSettings),
    #[serde(rename = "AV1 (QSVEncC)", alias = "QSVEncC AV1")]
    QSVEncCAv1(RigayaSettings),
    #[serde(rename = "HEVC (VCEEncC)", alias = "VCEEncC HEVC")]
    VCEEncCHevc(RigayaSettings),
    #[serde(rename = "AVC (VCEEncC)", alias = "VCEEncC AVC")]
    VCEEncCAvc(RigayaSettings),
    #[serde(rename = "AV1 (VCEEncC)", alias = "VCEEncC AV1")]
    VCEEncCAv1(RigayaSettings),
    #[serde(rename = "Copy")]
    Copy(CopySettings),
}

impl Default for EncoderSettings {
    fn default() -> Self {
        EncoderSettings::X265(X265Settings::default())
    }
}

impl EncoderSettings {
    pub fn name(&self) -> &'static str {
        match self {
            EncoderSettings::X264(_) => "AVC (x264)",
            EncoderSettings::X265(_) => "HEVC (x265)",
            EncoderSettings::HevcNvenc(_) => "HEVC (NVENC)",
            EncoderSettings::Av1Nvenc(_) => "AV1 (NVENC)",
            EncoderSettings::SvtAv1(_) => "AV1 (SVT AV1)",
            EncoderSettings::AomAv1(_) => "AV1 (AOM)",
            EncoderSettings::Rav1e(_) => "AV1 (rav1e)",
            EncoderSettings::VaapiH264(_) => "VAAPI H264",
            EncoderSettings::VaapiHevc(_) => "VAAPI HEVC",
            EncoderSettings::VaapiMpeg2(_) => "VAAPI MPEG2",
            EncoderSettings::VaapiVp9(_) => "VAAPI VP9",
            EncoderSettings::H264VideoToolbox(_) => "H264 (Video Toolbox)",
            EncoderSettings::HevcVideoToolbox(_) => "HEVC (Video Toolbox)",
            EncoderSettings::Vp9(_) => "VP9",
            EncoderSettings::Vvc(_) => "VVC",
            EncoderSettings::SvtAv1Avif(_) => "AVIF (SVT AV1)",
            EncoderSettings::Gif(_) => "GIF",
            EncoderSettings::Gifski(_) => "GIF (gifski)",
            EncoderSettings::Webp(_) => "WebP",
            EncoderSettings::Modify(_) => "Modify",
            EncoderSettings::NVEncCHevc(_) => "HEVC (NVEncC)",
            EncoderSettings::NVEncCAvc(_) => "AVC (NVEncC)",
            EncoderSettings::NVEncCAv1(_) => "AV1 (NVEncC)",
            EncoderSettings::QSVEncCHevc(_) => "HEVC (QSVEncC)",
            EncoderSettings::QSVEncCAvc(_) => "AVC (QSVEncC)",
            EncoderSettings::QSVEncCAv1(_) => "AV1 (QSVEncC)",
            EncoderSettings::VCEEncCHevc(_) => "HEVC (VCEEncC)",
            EncoderSettings::VCEEncCAvc(_) => "AVC (VCEEncC)",
            EncoderSettings::VCEEncCAv1(_) => "AV1 (VCEEncC)",
            EncoderSettings::Copy(_) => "Copy",
        }
    }

    pub fn is_rigaya(&self) -> bool {
        matches!(
            self,
            EncoderSettings::NVEncCHevc(_)
                | EncoderSettings::NVEncCAvc(_)
                | EncoderSettings::NVEncCAv1(_)
                | EncoderSettings::QSVEncCHevc(_)
                | EncoderSettings::QSVEncCAvc(_)
                | EncoderSettings::QSVEncCAv1(_)
                | EncoderSettings::VCEEncCHevc(_)
                | EncoderSettings::VCEEncCAvc(_)
                | EncoderSettings::VCEEncCAv1(_)
        )
    }

    pub fn pix_fmt(&self) -> &str {
        match self {
            EncoderSettings::X264(s) => &s.pix_fmt,
            EncoderSettings::X265(s) => &s.pix_fmt,
            EncoderSettings::HevcNvenc(s) => &s.pix_fmt,
            EncoderSettings::Av1Nvenc(s) => &s.pix_fmt,
            EncoderSettings::SvtAv1(s) => &s.pix_fmt,
            EncoderSettings::AomAv1(s) => &s.pix_fmt,
            EncoderSettings::Rav1e(s) => &s.pix_fmt,
            EncoderSettings::VaapiH264(s) => &s.pix_fmt,
            EncoderSettings::VaapiHevc(s) => &s.pix_fmt,
            EncoderSettings::VaapiMpeg2(s) => &s.pix_fmt,
            EncoderSettings::VaapiVp9(s) => &s.pix_fmt,
            EncoderSettings::H264VideoToolbox(s) => &s.pix_fmt,
            EncoderSettings::HevcVideoToolbox(s) => &s.pix_fmt,
            EncoderSettings::Vp9(s) => &s.pix_fmt,
            EncoderSettings::Vvc(s) => &s.pix_fmt,
            EncoderSettings::SvtAv1Avif(s) => &s.pix_fmt,
            EncoderSettings::Gif(s) => &s.pix_fmt,
            EncoderSettings::Gifski(s) => &s.pix_fmt,
            EncoderSettings::Webp(s) => &s.pix_fmt,
            EncoderSettings::Modify(s) => &s.pix_fmt,
            EncoderSettings::NVEncCHevc(s)
            | EncoderSettings::NVEncCAvc(s)
            | EncoderSettings::NVEncCAv1(s)
            | EncoderSettings::QSVEncCHevc(s)
            | EncoderSettings::QSVEncCAvc(s)
            | EncoderSettings::QSVEncCAv1(s)
            | EncoderSettings::VCEEncCHevc(s)
            | EncoderSettings::VCEEncCAvc(s)
            | EncoderSettings::VCEEncCAv1(s) => &s.pix_fmt,
            EncoderSettings::Copy(s) => &s.pix_fmt,
        }
    }

    pub fn max_muxing_queue_size(&self) -> &str {
        match self {
            EncoderSettings::X264(s) => &s.max_muxing_queue_size,
            EncoderSettings::X265(s) => &s.max_muxing_queue_size,
            EncoderSettings::HevcNvenc(s) => &s.max_muxing_queue_size,
            EncoderSettings::Av1Nvenc(s) => &s.max_muxing_queue_size,
            EncoderSettings::SvtAv1(s) => &s.max_muxing_queue_size,
            EncoderSettings::AomAv1(s) => &s.max_muxing_queue_size,
            EncoderSettings::Rav1e(s) => &s.max_muxing_queue_size,
            EncoderSettings::VaapiH264(s) => &s.max_muxing_queue_size,
            EncoderSettings::VaapiHevc(s) => &s.max_muxing_queue_size,
            EncoderSettings::VaapiMpeg2(s) => &s.max_muxing_queue_size,
            EncoderSettings::VaapiVp9(s) => &s.max_muxing_queue_size,
            EncoderSettings::H264VideoToolbox(s) => &s.max_muxing_queue_size,
            EncoderSettings::HevcVideoToolbox(s) => &s.max_muxing_queue_size,
            EncoderSettings::Vp9(s) => &s.max_muxing_queue_size,
            EncoderSettings::Vvc(s) => &s.max_muxing_queue_size,
            EncoderSettings::SvtAv1Avif(s) => &s.max_muxing_queue_size,
            EncoderSettings::Gif(s) => &s.max_muxing_queue_size,
            EncoderSettings::Gifski(s) => &s.max_muxing_queue_size,
            EncoderSettings::Webp(s) => &s.max_muxing_queue_size,
            EncoderSettings::Modify(s) => &s.max_muxing_queue_size,
            EncoderSettings::NVEncCHevc(s)
            | EncoderSettings::NVEncCAvc(s)
            | EncoderSettings::NVEncCAv1(s)
            | EncoderSettings::QSVEncCHevc(s)
            | EncoderSettings::QSVEncCAvc(s)
            | EncoderSettings::QSVEncCAv1(s)
            | EncoderSettings::VCEEncCHevc(s)
            | EncoderSettings::VCEEncCAvc(s)
            | EncoderSettings::VCEEncCAv1(s) => &s.max_muxing_queue_size,
            EncoderSettings::Copy(s) => &s.max_muxing_queue_size,
        }
    }

    pub fn preset_display(&self) -> String {
        match self {
            EncoderSettings::X264(s) => s.preset.clone(),
            EncoderSettings::X265(s) => s.preset.clone(),
            EncoderSettings::HevcNvenc(s) => s.preset.clone(),
            EncoderSettings::Av1Nvenc(s) => s.preset.clone(),
            EncoderSettings::SvtAv1(s) => s.speed.clone(),
            EncoderSettings::AomAv1(s) => s.cpu_used.clone(),
            EncoderSettings::Rav1e(s) => s.speed.clone(),
            EncoderSettings::VaapiH264(s) => s.rc_mode.clone(),
            EncoderSettings::VaapiHevc(s) => s.rc_mode.clone(),
            EncoderSettings::VaapiMpeg2(s) => s.rc_mode.clone(),
            EncoderSettings::VaapiVp9(s) => s.rc_mode.clone(),
            EncoderSettings::H264VideoToolbox(_) => "default".to_string(),
            EncoderSettings::HevcVideoToolbox(_) => "default".to_string(),
            EncoderSettings::Vp9(s) => s.quality.clone(),
            EncoderSettings::Vvc(s) => s.preset.clone(),
            EncoderSettings::SvtAv1Avif(s) => s.speed.clone(),
            EncoderSettings::Gif(s) => format!("{}fps", s.fps),
            EncoderSettings::Gifski(s) => format!("{}fps", s.fps),
            EncoderSettings::Webp(s) => format!("q{}", s.quality),
            EncoderSettings::Modify(_) => "remux".to_string(),
            EncoderSettings::NVEncCHevc(s)
            | EncoderSettings::NVEncCAvc(s)
            | EncoderSettings::NVEncCAv1(s)
            | EncoderSettings::QSVEncCHevc(s)
            | EncoderSettings::QSVEncCAvc(s)
            | EncoderSettings::QSVEncCAv1(s)
            | EncoderSettings::VCEEncCHevc(s)
            | EncoderSettings::VCEEncCAvc(s)
            | EncoderSettings::VCEEncCAv1(s) => s.preset.clone(),
            EncoderSettings::Copy(_) => "copy".to_string(),
        }
    }

    pub fn crf_or_qp_display(&self) -> Option<String> {
        match self {
            EncoderSettings::X264(s) => s.crf.map(format_num),
            EncoderSettings::X265(s) => s.crf.map(format_num),
            EncoderSettings::HevcNvenc(s) => {
                if s.cq > 0 {
                    Some(s.cq.to_string())
                } else {
                    s.qp.map(format_num)
                }
            }
            EncoderSettings::Av1Nvenc(s) => {
                if s.cq > 0 {
                    Some(s.cq.to_string())
                } else {
                    s.qp.map(format_num)
                }
            }
            EncoderSettings::SvtAv1(s) => s.qp.map(format_num),
            EncoderSettings::AomAv1(s) => s.crf.map(format_num),
            EncoderSettings::Rav1e(s) => s.qp.map(format_num),
            EncoderSettings::VaapiH264(s) => s.qp.map(|v| v.to_string()),
            EncoderSettings::VaapiHevc(s) => s.qp.map(|v| v.to_string()),
            EncoderSettings::VaapiMpeg2(s) => s.qp.map(|v| v.to_string()),
            EncoderSettings::VaapiVp9(s) => s.qp.map(|v| v.to_string()),
            EncoderSettings::H264VideoToolbox(s) => s.q.map(|v| v.to_string()),
            EncoderSettings::HevcVideoToolbox(s) => s.q.map(|v| v.to_string()),
            EncoderSettings::Vp9(s) => Some(s.crf.to_string()),
            EncoderSettings::Vvc(s) => Some(s.qp.to_string()),
            EncoderSettings::SvtAv1Avif(s) => Some(s.crf.to_string()),
            EncoderSettings::Gif(_) | EncoderSettings::Gifski(_) | EncoderSettings::Modify(_) => {
                None
            }
            EncoderSettings::Webp(s) => Some(s.quality.to_string()),
            EncoderSettings::NVEncCHevc(s)
            | EncoderSettings::NVEncCAvc(s)
            | EncoderSettings::NVEncCAv1(s)
            | EncoderSettings::QSVEncCHevc(s)
            | EncoderSettings::QSVEncCAvc(s)
            | EncoderSettings::QSVEncCAv1(s)
            | EncoderSettings::VCEEncCHevc(s)
            | EncoderSettings::VCEEncCAvc(s)
            | EncoderSettings::VCEEncCAv1(s) => Some(s.cqp.clone()),
            EncoderSettings::Copy(_) => None,
        }
    }

    pub fn bitrate_display(&self) -> Option<String> {
        match self {
            EncoderSettings::X264(s) => s.bitrate.clone(),
            EncoderSettings::X265(s) => s.bitrate.clone(),
            EncoderSettings::HevcNvenc(s) => s.bitrate.clone(),
            EncoderSettings::Av1Nvenc(s) => s.bitrate.clone(),
            EncoderSettings::SvtAv1(s) => s.bitrate.clone(),
            EncoderSettings::AomAv1(s) => s.bitrate.clone(),
            EncoderSettings::Rav1e(s) => s.bitrate.clone(),
            EncoderSettings::VaapiH264(s) => s.bitrate.clone(),
            EncoderSettings::VaapiHevc(s) => s.bitrate.clone(),
            EncoderSettings::VaapiMpeg2(s) => s.bitrate.clone(),
            EncoderSettings::VaapiVp9(s) => s.bitrate.clone(),
            EncoderSettings::H264VideoToolbox(s) => s.bitrate.clone(),
            EncoderSettings::HevcVideoToolbox(s) => s.bitrate.clone(),
            EncoderSettings::Vp9(s) => s.bitrate.clone(),
            EncoderSettings::Vvc(s) => s.bitrate.clone(),
            EncoderSettings::SvtAv1Avif(_)
            | EncoderSettings::Gif(_)
            | EncoderSettings::Gifski(_)
            | EncoderSettings::Webp(_)
            | EncoderSettings::Modify(_) => None,
            EncoderSettings::NVEncCHevc(s)
            | EncoderSettings::NVEncCAvc(s)
            | EncoderSettings::NVEncCAv1(s)
            | EncoderSettings::QSVEncCHevc(s)
            | EncoderSettings::QSVEncCAvc(s)
            | EncoderSettings::QSVEncCAv1(s)
            | EncoderSettings::VCEEncCHevc(s)
            | EncoderSettings::VCEEncCAvc(s)
            | EncoderSettings::VCEEncCAv1(s) => s.bitrate.clone(),
            EncoderSettings::Copy(_) => None,
        }
    }

    pub fn hdr10plus_metadata(&self) -> Option<&str> {
        match self {
            EncoderSettings::X265(s) if !s.hdr10plus_metadata.is_empty() => {
                Some(s.hdr10plus_metadata.as_str())
            }
            _ => None,
        }
    }

    pub fn set_hdr10plus_metadata(&mut self, value: String) {
        if let EncoderSettings::X265(s) = self {
            s.hdr10plus_metadata = value;
        }
    }

    pub fn default_for_name(name: &str) -> Option<Self> {
        Some(match name {
            "AVC (x264)" => EncoderSettings::X264(X264Settings::default()),
            "HEVC (x265)" => EncoderSettings::X265(X265Settings::default()),
            "HEVC (NVENC)" => EncoderSettings::HevcNvenc(HevcNvencSettings::default()),
            "AV1 (NVENC)" => EncoderSettings::Av1Nvenc(Av1NvencSettings::default()),
            "AV1 (SVT AV1)" => EncoderSettings::SvtAv1(SvtAv1Settings::default()),
            "AV1 (AOM)" => EncoderSettings::AomAv1(AomAv1Settings::default()),
            "AV1 (rav1e)" => EncoderSettings::Rav1e(Rav1eSettings::default()),
            "VAAPI H264" => EncoderSettings::VaapiH264(VaapiH264Settings::default()),
            "VAAPI HEVC" => EncoderSettings::VaapiHevc(VaapiHevcSettings::default()),
            "VAAPI MPEG2" => EncoderSettings::VaapiMpeg2(VaapiMpeg2Settings::default()),
            "VAAPI VP9" => EncoderSettings::VaapiVp9(VaapiVp9Settings::default()),
            "H264 (Video Toolbox)" => {
                EncoderSettings::H264VideoToolbox(H264VideoToolboxSettings::default())
            }
            "HEVC (Video Toolbox)" => {
                EncoderSettings::HevcVideoToolbox(HevcVideoToolboxSettings::default())
            }
            "VP9" => EncoderSettings::Vp9(Vp9Settings::default()),
            "VVC" => EncoderSettings::Vvc(VvcSettings::default()),
            "AVIF (SVT AV1)" => EncoderSettings::SvtAv1Avif(SvtAv1AvifSettings::default()),
            "GIF" => EncoderSettings::Gif(GifSettings::default()),
            "GIF (gifski)" | "Gifski" => EncoderSettings::Gifski(GifskiSettings::default()),
            "WebP" => EncoderSettings::Webp(WebpSettings::default()),
            "Modify" => EncoderSettings::Modify(ModifySettings::default()),
            "HEVC (NVEncC)" | "NVEncC HEVC" => {
                EncoderSettings::NVEncCHevc(RigayaSettings::default())
            }
            "AVC (NVEncC)" | "NVEncC AVC" => {
                EncoderSettings::NVEncCAvc(RigayaSettings::default())
            }
            "AV1 (NVEncC)" | "NVEncC AV1" => {
                EncoderSettings::NVEncCAv1(RigayaSettings::default())
            }
            "HEVC (QSVEncC)" | "QSVEncC HEVC" => EncoderSettings::QSVEncCHevc(RigayaSettings {
                preset: "balanced".to_string(),
                ..RigayaSettings::default()
            }),
            "AVC (QSVEncC)" | "QSVEncC AVC" => EncoderSettings::QSVEncCAvc(RigayaSettings {
                preset: "balanced".to_string(),
                ..RigayaSettings::default()
            }),
            "AV1 (QSVEncC)" | "QSVEncC AV1" => EncoderSettings::QSVEncCAv1(RigayaSettings {
                preset: "balanced".to_string(),
                ..RigayaSettings::default()
            }),
            "HEVC (VCEEncC)" | "VCEEncC HEVC" => EncoderSettings::VCEEncCHevc(RigayaSettings {
                preset: "balanced".to_string(),
                ..RigayaSettings::default()
            }),
            "AVC (VCEEncC)" | "VCEEncC AVC" => EncoderSettings::VCEEncCAvc(RigayaSettings {
                preset: "balanced".to_string(),
                ..RigayaSettings::default()
            }),
            "AV1 (VCEEncC)" | "VCEEncC AV1" => EncoderSettings::VCEEncCAv1(RigayaSettings {
                preset: "balanced".to_string(),
                ..RigayaSettings::default()
            }),
            "Copy" => EncoderSettings::Copy(CopySettings::default()),
            _ => return None,
        })
    }
}

fn format_num(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
