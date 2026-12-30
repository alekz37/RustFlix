pub mod aom_av1;
pub mod av1_nvenc;
pub mod copy;
pub mod extra;
pub mod hevc_nvenc;
pub mod rav1e;
pub mod rigaya;
pub mod svt_av1;
pub mod vaapi;
pub mod videotoolbox;
pub mod x264;
pub mod x265;

use crate::config::{Config, EnvironmentInfo};
use crate::error::{FerrumError, Result};
use crate::models::encoders::EncoderSettings;
use crate::models::video::{CommandSpec, Video};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecFamily {
    H264,
    Hevc,
    Av1,
    Utility,
}

#[derive(Debug, Clone)]
pub struct EncoderDescriptor {
    pub name: &'static str,
    pub family: CodecFamily,
    pub requires: Option<&'static str>,
    pub video_extensions: &'static [&'static str],
    pub dimension_divisor: u32,
    pub enable_audio: bool,
    pub enable_subtitles: bool,
    pub enable_attachments: bool,
    pub enable_data: bool,
    pub enable_concat: bool,
}

const STD_EXTS: &[&str] = &[
    ".mkv", ".mp4", ".ts", ".mov", ".avi", ".mts", ".m2ts", ".m4v",
];
const AV1_EXTS: &[&str] = &[
    ".mkv", ".mp4", ".ts", ".mov", ".webm", ".avi", ".mts", ".m2ts", ".m4v",
];

pub fn all_encoders() -> &'static [EncoderDescriptor] {
    &[
        EncoderDescriptor {
            name: "HEVC (x265)",
            family: CodecFamily::Hevc,
            requires: Some("libx265"),
            video_extensions: STD_EXTS,
            dimension_divisor: 1,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "HEVC (VCEEncC)",
            family: CodecFamily::Hevc,
            requires: Some("vceencc"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "HEVC (NVEncC)",
            family: CodecFamily::Hevc,
            requires: Some("nvencc"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "HEVC (QSVEncC)",
            family: CodecFamily::Hevc,
            requires: Some("qsvencc"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "HEVC (NVENC)",
            family: CodecFamily::Hevc,
            requires: Some("cuda-llvm"),
            video_extensions: STD_EXTS,
            dimension_divisor: 1,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "HEVC (Video Toolbox)",
            family: CodecFamily::Hevc,
            requires: Some("videotoolbox"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "H264 (Video Toolbox)",
            family: CodecFamily::H264,
            requires: Some("videotoolbox"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "AV1 (NVENC)",
            family: CodecFamily::Av1,
            requires: Some("cuda-llvm"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 1,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "AV1 (QSVEncC)",
            family: CodecFamily::Av1,
            requires: Some("qsvencc"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AV1 (NVEncC)",
            family: CodecFamily::Av1,
            requires: Some("nvencc"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AV1 (VCEEncC)",
            family: CodecFamily::Av1,
            requires: Some("vceencc"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AV1 (AOM)",
            family: CodecFamily::Av1,
            requires: Some("libaom"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "AV1 (rav1e)",
            family: CodecFamily::Av1,
            requires: Some("librav1e"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "AV1 (SVT AV1)",
            family: CodecFamily::Av1,
            requires: Some("libsvtav1"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "AVIF (SVT AV1)",
            family: CodecFamily::Av1,
            requires: Some("libsvtav1"),
            video_extensions: &[".avif"],
            dimension_divisor: 2,
            enable_audio: false,
            enable_subtitles: false,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AVC (QSVEncC)",
            family: CodecFamily::H264,
            requires: Some("qsvencc"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AVC (NVEncC)",
            family: CodecFamily::H264,
            requires: Some("nvencc"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AVC (VCEEncC)",
            family: CodecFamily::H264,
            requires: Some("vceencc"),
            video_extensions: STD_EXTS,
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "AVC (x264)",
            family: CodecFamily::H264,
            requires: Some("libx264"),
            video_extensions: STD_EXTS,
            dimension_divisor: 1,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "VP9",
            family: CodecFamily::Utility,
            requires: Some("libvpx-vp9"),
            video_extensions: &[".webm", ".mkv"],
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: false,
            enable_data: false,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "GIF",
            family: CodecFamily::Utility,
            requires: None,
            video_extensions: &[".gif"],
            dimension_divisor: 1,
            enable_audio: false,
            enable_subtitles: false,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "GIF (gifski)",
            family: CodecFamily::Utility,
            requires: Some("gifski"),
            video_extensions: &[".gif"],
            dimension_divisor: 1,
            enable_audio: false,
            enable_subtitles: false,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "WebP",
            family: CodecFamily::Utility,
            requires: Some("libwebp"),
            video_extensions: &[".webp"],
            dimension_divisor: 1,
            enable_audio: false,
            enable_subtitles: false,
            enable_attachments: false,
            enable_data: false,
            enable_concat: false,
        },
        EncoderDescriptor {
            name: "VVC",
            family: CodecFamily::Utility,
            requires: Some("libvvenc"),
            video_extensions: &[".mkv", ".mp4"],
            dimension_divisor: 2,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: false,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "VAAPI HEVC",
            family: CodecFamily::Hevc,
            requires: Some("vaapi"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "VAAPI H264",
            family: CodecFamily::H264,
            requires: Some("vaapi"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "VAAPI VP9",
            family: CodecFamily::Utility,
            requires: Some("vaapi"),
            video_extensions: AV1_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "VAAPI MPEG2",
            family: CodecFamily::Utility,
            requires: Some("vaapi"),
            video_extensions: STD_EXTS,
            dimension_divisor: 8,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "Copy",
            family: CodecFamily::Utility,
            requires: None,
            video_extensions: STD_EXTS,
            dimension_divisor: 1,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: true,
        },
        EncoderDescriptor {
            name: "Modify",
            family: CodecFamily::Utility,
            requires: None,
            video_extensions: STD_EXTS,
            dimension_divisor: 1,
            enable_audio: true,
            enable_subtitles: true,
            enable_attachments: true,
            enable_data: true,
            enable_concat: false,
        },
    ]
}

pub fn descriptor_for(name: &str) -> Option<&'static EncoderDescriptor> {
    all_encoders().iter().find(|e| e.name == name)
}

/// Return encoders supported by the detected FFmpeg build (or all encoders when FFmpeg is absent).
pub fn available_encoders(env: &EnvironmentInfo) -> Vec<&'static EncoderDescriptor> {
    if !env.ffmpeg_found {
        return all_encoders().iter().collect();
    }
    all_encoders()
        .iter()
        .filter(|e| match e.requires {
            None => true,
            Some("nvencc" | "qsvencc" | "vceencc" | "gifski") => true,
            Some(req) => env.has_ffmpeg_encoder(req),
        })
        .collect()
}

/// Return the optional external tool required by an encoder, if any.
pub fn required_external_tool(encoder_name: &str) -> Option<crate::tools::ToolId> {
    let desc = descriptor_for(encoder_name)?;
    match desc.requires? {
        "nvencc" => Some(crate::tools::ToolId::NVEncC),
        "qsvencc" => Some(crate::tools::ToolId::QSVEncC),
        "vceencc" => Some(crate::tools::ToolId::VCEEncC),
        "gifski" => Some(crate::tools::ToolId::Gifski),
        _ => None,
    }
}

fn is_exe_on_path(names: &[&str]) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            if dir.join(name).is_file() {
                return true;
            }
        }
    }
    false
}

/// Validate that a video has the minimum required fields before encoding,
/// and verify that any required external CLI tool (e.g. NVEncC64, gifski) is configured/available.
pub fn validate_encode_request_with_config(video: &Video, config: &Config) -> Result<()> {
    validate_encode_request(video)?;
    let enc_name = video.video_settings.video_encoder_settings.name();
    if let Some(tool_id) = required_external_tool(enc_name) {
        let (configured, names): (Option<&std::path::PathBuf>, &[&str]) = match tool_id {
            crate::tools::ToolId::NVEncC => (
                config.nvencc.as_ref(),
                &["NVEncC64.exe", "NVEncC64", "NVEncC.exe", "NVEncC"],
            ),
            crate::tools::ToolId::QSVEncC => (
                config.qsvencc.as_ref(),
                &["QSVEncC64.exe", "QSVEncC64", "QSVEncC.exe", "QSVEncC"],
            ),
            crate::tools::ToolId::VCEEncC => (
                config.vceencc.as_ref(),
                &["VCEEncC64.exe", "VCEEncC64", "VCEEncC.exe", "VCEEncC"],
            ),
            crate::tools::ToolId::Gifski => (config.gifski.as_ref(), &["gifski.exe", "gifski"]),
            _ => (None, &[]),
        };
        let found = configured.map(|p| p.exists()).unwrap_or(false) || is_exe_on_path(names);
        if !found {
            let (tool_name, hint) = match tool_id {
                crate::tools::ToolId::NVEncC => (
                    "NVEncC64",
                    "Install NVEncC via Tools Manager (Settings -> Tools) or use 'HEVC (NVENC)' / 'AV1 (NVENC)' (built-in FFmpeg).",
                ),
                crate::tools::ToolId::QSVEncC => (
                    "QSVEncC64",
                    "Install QSVEncC via Tools Manager (Settings -> Tools).",
                ),
                crate::tools::ToolId::VCEEncC => (
                    "VCEEncC64",
                    "Install VCEEncC via Tools Manager (Settings -> Tools).",
                ),
                crate::tools::ToolId::Gifski => (
                    "gifski",
                    "Install gifski via Tools Manager (Settings -> Tools) or use the built-in 'GIF' encoder.",
                ),
                _ => ("external tool", "Install it via Tools Manager."),
            };
            return Err(FerrumError::MissingTool {
                tool_name: tool_name.to_string(),
                hint: hint.to_string(),
            });
        }
    }
    Ok(())
}

/// Validate that a video has the minimum required fields before encoding.
pub fn validate_encode_request(video: &Video) -> Result<()> {
    if video.source.as_os_str().is_empty() {
        return Err(FerrumError::Validation(
            "Please select a source video first".to_string(),
        ));
    }
    let Some(ref out_path) = video.video_settings.output_path else {
        return Err(FerrumError::Validation(
            "Please specify an output video path".to_string(),
        ));
    };
    if out_path.as_os_str().is_empty() {
        return Err(FerrumError::Validation(
            "Please specify an output video path".to_string(),
        ));
    }
    if video.source == *out_path {
        return Err(FerrumError::Validation(
            "Output video path cannot be the same as the source file".to_string(),
        ));
    }
    Ok(())
}

/// Build the FFmpeg command list for the selected encoder in `video.video_settings`.
pub fn build_commands(
    video: &Video,
    config: &Config,
    opencl_support: bool,
) -> Result<Vec<CommandSpec>> {
    match &video.video_settings.video_encoder_settings {
        EncoderSettings::X264(s) => x264::build(video, s, config, opencl_support),
        EncoderSettings::X265(s) => x265::build(video, s, config, opencl_support),
        EncoderSettings::HevcNvenc(s) => hevc_nvenc::build(video, s, config, opencl_support),
        EncoderSettings::Av1Nvenc(s) => av1_nvenc::build(video, s, config, opencl_support),
        EncoderSettings::SvtAv1(s) => svt_av1::build(video, s, config, opencl_support),
        EncoderSettings::AomAv1(s) => aom_av1::build(video, s, config, opencl_support),
        EncoderSettings::Rav1e(s) => rav1e::build(video, s, config, opencl_support),
        EncoderSettings::VaapiH264(s) => vaapi::build_h264(video, s, config),
        EncoderSettings::VaapiHevc(s) => vaapi::build_hevc(video, s, config),
        EncoderSettings::VaapiMpeg2(s) => extra::build_vaapi_mpeg2(video, s, config),
        EncoderSettings::VaapiVp9(s) => extra::build_vaapi_vp9(video, s, config),
        EncoderSettings::H264VideoToolbox(s) => {
            videotoolbox::build_h264(video, s, config, opencl_support)
        }
        EncoderSettings::HevcVideoToolbox(s) => {
            videotoolbox::build_hevc(video, s, config, opencl_support)
        }
        EncoderSettings::Vp9(s) => extra::build_vp9(video, s, config, opencl_support),
        EncoderSettings::Vvc(s) => extra::build_vvc(video, s, config, opencl_support),
        EncoderSettings::SvtAv1Avif(s) => extra::build_svt_av1_avif(video, s, config, opencl_support),
        EncoderSettings::Gif(s) => extra::build_gif(video, s, config, opencl_support),
        EncoderSettings::Gifski(s) => extra::build_gifski(video, s, config),
        EncoderSettings::Webp(s) => extra::build_webp(video, s, config, opencl_support),
        EncoderSettings::Modify(s) => extra::build_modify(video, s, config),
        EncoderSettings::NVEncCHevc(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::NVEncC, "hevc")
        }
        EncoderSettings::NVEncCAvc(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::NVEncC, "h264")
        }
        EncoderSettings::NVEncCAv1(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::NVEncC, "av1")
        }
        EncoderSettings::QSVEncCHevc(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::QSVEncC, "hevc")
        }
        EncoderSettings::QSVEncCAvc(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::QSVEncC, "h264")
        }
        EncoderSettings::QSVEncCAv1(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::QSVEncC, "av1")
        }
        EncoderSettings::VCEEncCHevc(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::VCEEncC, "hevc")
        }
        EncoderSettings::VCEEncCAvc(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::VCEEncC, "h264")
        }
        EncoderSettings::VCEEncCAv1(s) => {
            rigaya::build_rigaya(video, s, config, rigaya::RigayaFamily::VCEEncC, "av1")
        }
        EncoderSettings::Copy(s) => copy::build(video, s, config),
    }
}
