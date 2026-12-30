#![allow(clippy::field_reassign_with_default)]

use std::path::PathBuf;

use rustflix_core::config::Config;
use rustflix_core::encoders::build_commands;
use rustflix_core::models::encoders::*;
use rustflix_core::models::video::{Hdr10Stream, MasteringDisplayData, Video};
use serde_json::json;

fn sample_video(output_ext: &str) -> Video {
    let mut v = Video::new(
        PathBuf::from("C:/videos/input.mkv"),
        PathBuf::from("C:/tmp/rustflix_work"),
    );
    v.duration = 120.0;
    v.streams.video.push(json!({
        "index": 0,
        "codec_name": "hevc",
        "width": 1920,
        "height": 1080,
        "pix_fmt": "yuv420p10le",
        "color_primaries": "bt2020",
        "color_transfer": "smpte2084",
        "color_space": "bt2020nc",
        "chroma_location": "topleft",
        "r_frame_rate": "24000/1001",
        "avg_frame_rate": "24000/1001",
        "sample_aspect_ratio": "1:1"
    }));
    v.hdr10_streams.push(Hdr10Stream {
        index: 0,
        master_display: MasteringDisplayData {
            red: "(34000,16000)".to_string(),
            green: "(13250,34500)".to_string(),
            blue: "(7500,3000)".to_string(),
            white: "(15635,16450)".to_string(),
            luminance: "(10000000,1)".to_string(),
        },
        cll: Some("1000,400".to_string()),
    });
    v.video_settings.output_path = Some(PathBuf::from(format!("C:/videos/out.{output_ext}")));
    v
}

fn test_config() -> Config {
    let mut cfg = Config::default();
    cfg.ffmpeg = Some(PathBuf::from("ffmpeg"));
    cfg.ffprobe = Some(PathBuf::from("ffprobe"));
    cfg
}

fn joined(args: &[String]) -> String {
    args.join(" ")
}

#[test]
fn x264_crf_and_lossless_profile_guard() {
    let cfg = test_config();
    let mut v = sample_video("mp4");
    let mut s = X264Settings::default();
    s.crf = Some(20.0);
    s.profile = "high".to_string();
    s.aq_mode = "autovariance".to_string();
    s.level = "4.1".to_string();
    v.video_settings.video_encoder_settings = EncoderSettings::X264(s.clone());

    let cmds = build_commands(&v, &cfg, false).expect("build ok");
    assert_eq!(cmds.len(), 1);
    let line = joined(&cmds[0].args);
    assert!(line.contains("-c:v libx264"));
    assert!(line.contains("-crf:v 20"));
    assert!(line.contains("-profile:v high"));
    assert!(line.contains("-aq-mode 2"));
    assert!(line.contains("-level 4.1"));

    // Lossless must drop non-high444 profiles
    s.lossless = true;
    v.video_settings.video_encoder_settings = EncoderSettings::X264(s);
    let cmds = build_commands(&v, &cfg, false).expect("lossless ok");
    let line = joined(&cmds[0].args);
    assert!(line.contains("-qp 0"));
    assert!(!line.contains("-profile:v high"));
}

#[test]
fn x264_two_pass_bitrate() {
    let cfg = test_config();
    let mut v = sample_video("mp4");
    let mut s = X264Settings::default();
    s.bitrate = Some("4500k".to_string());
    s.bitrate_passes = 2;
    v.video_settings.video_encoder_settings = EncoderSettings::X264(s);

    let cmds = build_commands(&v, &cfg, false).expect("2-pass ok");
    assert_eq!(cmds.len(), 2);
    assert!(joined(&cmds[0].args).contains("-pass 1"));
    assert!(joined(&cmds[0].args).contains("-an -sn -dn"));
    assert!(joined(&cmds[1].args).contains("-pass 2"));
    assert!(joined(&cmds[1].args).contains("-b:v 4500k"));
}

#[test]
fn x265_hdr10_hvc1_and_two_pass_stats_quoting() {
    let cfg = test_config();
    let mut v = sample_video("mp4");
    v.video_settings.maxrate = Some(15000);
    v.video_settings.bufsize = Some(30000);
    let mut s = X265Settings::default();
    s.bitrate = Some("8000k".to_string());
    s.bitrate_passes = 2;
    s.hdr10plus_metadata = "C:/meta/hdr10p.json".to_string();
    s.dhdr10_opt = true;
    v.video_settings.video_encoder_settings = EncoderSettings::X265(s);

    let cmds = build_commands(&v, &cfg, false).expect("x265 ok");
    assert_eq!(cmds.len(), 2);
    let p1 = joined(&cmds[0].args);
    assert!(p1.contains("-c:v libx265"));
    assert!(p1.contains("-tag:v hvc1"));
    assert!(p1.contains("hdr10=1"));
    assert!(p1.contains(
        "master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1)"
    ));
    assert!(p1.contains("max-cll=1000,400"));
    assert!(p1.contains("dhdr10-info='C:/meta/hdr10p.json'"));
    assert!(p1.contains("dhdr10_opt=1"));
    assert!(p1.contains("vbv-maxrate=15000"));
    assert!(p1.contains("stats='C:/tmp/rustflix_work/pass_log_file_"));
    assert!(p1.contains("pass=1"));
    assert!(joined(&cmds[1].args).contains("pass=2"));
}

#[test]
fn x265_mkv_has_no_hvc1_tag() {
    let cfg = test_config();
    let v = sample_video("mkv");
    let cmds = build_commands(&v, &cfg, false).expect("x265 mkv ok");
    assert!(!joined(&cmds[0].args).contains("-tag:v hvc1"));
}

#[test]
fn hevc_nvenc_legacy_migration_and_cq() {
    let cfg = test_config();
    let mut v = sample_video("mp4");
    let mut s = HevcNvencSettings::default();
    s.preset = "llhq".to_string();
    s.rc = Some("vbr_hq".to_string());
    s.bitrate = None;
    s.cq = 24;
    s.hw_accel = true;
    v.video_settings.video_encoder_settings = EncoderSettings::HevcNvenc(s);

    let cmds = build_commands(&v, &cfg, false).expect("nvenc ok");
    assert_eq!(cmds.len(), 1);
    let line = joined(&cmds[0].args);
    assert!(line.contains("-hwaccel auto"));
    assert!(line.contains("-c:v hevc_nvenc"));
    assert!(line.contains("-preset:v p7"));
    assert!(line.contains("-tune:v ll"));
    assert!(line.contains("-rc:v vbr"));
    assert!(line.contains("-cq:v 24 -b:v 0"));
    assert!(line.contains("-tag:v hvc1"));
}

#[test]
fn av1_nvenc_qp_and_multipass() {
    let cfg = test_config();
    let mut v = sample_video("mkv");
    let mut s = Av1NvencSettings::default();
    s.bitrate = Some("5000k".to_string());
    s.multipass = "fullres".to_string();
    v.video_settings.video_encoder_settings = EncoderSettings::Av1Nvenc(s);

    let cmds = build_commands(&v, &cfg, false).expect("av1_nvenc ok");
    assert_eq!(cmds.len(), 1);
    let line = joined(&cmds[0].args);
    assert!(line.contains("-c:v av1_nvenc"));
    assert!(line.contains("-multipass:v fullres"));
    assert!(line.contains("-b:v 5000k"));
}

#[test]
fn svt_av1_hdr10_scaled_and_crf_forces_single_pass() {
    let cfg = test_config();
    let mut v = sample_video("mkv");
    let mut s = SvtAv1Settings::default();
    s.single_pass = false;
    s.qp_mode = "crf".to_string();
    s.qp = Some(28.0);
    s.film_grain = 8;
    s.film_grain_denoise = true;
    v.video_settings.video_encoder_settings = EncoderSettings::SvtAv1(s);

    let cmds = build_commands(&v, &cfg, false).expect("svt ok");
    // CRF ignores multi-pass for SVT-AV1
    assert_eq!(cmds.len(), 1);
    let line = joined(&cmds[0].args);
    assert!(line.contains("-c:v libsvtav1"));
    assert!(line.contains("film-grain=8:film-grain-denoise=1"));
    assert!(line.contains("color-primaries=9"));
    assert!(line.contains("transfer-characteristics=16"));
    assert!(line.contains("matrix-coefficients=9"));
    assert!(line.contains("mastering-display=G(0.2650,0.6900)B(0.1500,0.0600)R(0.6800,0.3200)WP(0.3127,0.3290)L(1000.0000,0.0001)"));
    assert!(line.contains("enable-hdr=1"));
    assert!(line.contains("-crf 28"));
}

#[test]
fn aom_av1_two_pass_and_rav1e_hdr() {
    let cfg = test_config();
    let mut v = sample_video("webm");

    let mut aom = AomAv1Settings::default();
    aom.single_pass = false;
    aom.crf = Some(30.0);
    v.video_settings.video_encoder_settings = EncoderSettings::AomAv1(aom);
    let cmds = build_commands(&v, &cfg, false).expect("aom ok");
    assert_eq!(cmds.len(), 2);
    assert!(joined(&cmds[0].args).contains("-c:v libaom-av1"));
    assert!(joined(&cmds[0].args).contains("-row-mt 1"));

    let mut rav = Rav1eSettings::default();
    rav.photon_noise = 12;
    rav.scene_detection = false;
    v.video_settings.video_encoder_settings = EncoderSettings::Rav1e(rav);
    let cmds = build_commands(&v, &cfg, false).expect("rav1e ok");
    assert_eq!(cmds.len(), 1);
    let line = joined(&cmds[0].args);
    assert!(line.contains("-c:v librav1e"));
    assert!(line.contains("photon_noise=12"));
    assert!(line.contains("no_scene_detection=true"));
    assert!(line.contains("content_light=1000,400"));
}

#[test]
fn vaapi_and_videotoolbox_and_copy() {
    let cfg = test_config();
    let mut v = sample_video("mp4");

    v.video_settings.video_encoder_settings =
        EncoderSettings::VaapiHevc(VaapiHevcSettings::default());
    let cmds = build_commands(&v, &cfg, false).expect("vaapi hevc ok");
    let line = joined(&cmds[0].args);
    assert!(line.contains("-c:v hevc_vaapi"));
    assert!(line.contains("-profile:v main10"));
    assert!(line.contains("-tag:v hvc1"));
    assert!(line.contains("hwupload"));

    v.video_settings.video_encoder_settings =
        EncoderSettings::H264VideoToolbox(H264VideoToolboxSettings::default());
    let cmds = build_commands(&v, &cfg, false).expect("vt h264 ok");
    assert!(joined(&cmds[0].args).contains("-c:v h264_videotoolbox"));

    v.video_settings.rotate = 1;
    v.video_settings.horizontal_flip = true;
    v.video_settings.video_encoder_settings = EncoderSettings::Copy(CopySettings::default());
    let cmds = build_commands(&v, &cfg, false).expect("copy ok");
    let line = joined(&cmds[0].args);
    assert!(line.contains("-c:v copy"));
    assert!(line.contains("-display_rotation:v:0 90"));
    assert!(line.contains("-display_hflip:v:0 1"));
}
