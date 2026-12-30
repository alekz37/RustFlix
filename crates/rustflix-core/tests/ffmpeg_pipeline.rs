use std::collections::BTreeMap;
use std::path::Path;

use rustflix_core::ffmpeg::attachments::{
    build_attachments, build_mp4_cover_inputs, build_mp4_cover_maps,
};
use rustflix_core::ffmpeg::audio::{audio_quality_converter, build_audio, resolve_aac_profile};
use rustflix_core::ffmpeg::filters::{generate_filter_complex, FilterParams};
use rustflix_core::ffmpeg::hdr_metadata::{get_bit_depth, is_hdr_bit_depth, MasterDisplay};
use rustflix_core::ffmpeg::helpers::use_strict_interleave;
use rustflix_core::ffmpeg::subtitles::build_subtitle;
use rustflix_core::models::tracks::{AttachmentTrack, AudioTrack, SubtitleKind, SubtitleTrack};
use rustflix_core::models::video::{Crop, MasteringDisplayData};

#[test]
fn audio_quality_caps_and_aac_profile_fallback() {
    // AC3 capped at 640k even for 8 channels @ AQ 0 (120*8*4=3840 -> 640)
    let ac3 = audio_quality_converter(0, "ac3", 8, 1);
    assert_eq!(ac3, vec!["-b:1", "640k"]);

    // AAC native must drop HE-AAC profiles
    assert_eq!(resolve_aac_profile("aac", Some("aac_he"), Some(2)), None);
    // libfdk_aac HE-AACv2 on 5.1 falls back to aac_he
    assert_eq!(
        resolve_aac_profile("libfdk_aac", Some("aac_he_v2"), Some(6)),
        Some("aac_he")
    );
    // libfdk_aac HE-AACv2 on stereo stays aac_he_v2
    assert_eq!(
        resolve_aac_profile("libfdk_aac", Some("aac_he_v2"), Some(2)),
        Some("aac_he_v2")
    );
}

#[test]
fn audio_build_reverse_downmix_and_strict_flag() {
    let tracks = vec![AudioTrack {
        index: 1,
        outdex: 1,
        enabled: true,
        conversion_codec: "opus".to_string(),
        conversion_bitrate: Some("192".to_string()),
        downmix: Some("stereo".to_string()),
        channels: 6,
        language: "eng".to_string(),
        title: "Main".to_string(),
        ..AudioTrack::default()
    }];
    let args = build_audio(&tracks, 0, true);
    let line = args.join(" ");
    assert!(line.contains("-c:1 opus"));
    assert!(line.contains("-b:1 192k"));
    assert!(line.contains("-ac:1 2"));
    assert!(line.contains("-filter:1 areverse,aformat=channel_layouts=stereo"));
    assert!(line.contains("-strict -2"));
}

#[test]
fn subtitle_mp4_skips_bitmap_and_adjusts_outdex() {
    let mut default_disp = BTreeMap::new();
    default_disp.insert("default".to_string(), true);

    let tracks = vec![
        SubtitleTrack {
            index: 2,
            outdex: 2,
            enabled: true,
            subtitle_type: SubtitleKind::Pgs,
            language: "eng".to_string(),
            ..SubtitleTrack::default()
        },
        SubtitleTrack {
            index: 3,
            outdex: 3,
            enabled: true,
            subtitle_type: SubtitleKind::Text,
            language: "ita".to_string(),
            dispositions: default_disp,
            ..SubtitleTrack::default()
        },
    ];
    let res = build_subtitle(&tracks, 0, Some(Path::new("out.mp4")));
    let line = res.args.join(" ");
    assert!(!line.contains("0:2"));
    assert!(line.contains("-map 0:3 -c:2 mov_text"));
    assert!(!line.contains("infer_no_subs"));

    let mkv_res = build_subtitle(&[], 0, Some(Path::new("out.mkv")));
    assert_eq!(mkv_res.args, vec!["-default_mode", "infer_no_subs"]);
}

#[test]
fn attachments_mkv_vs_mp4_cover() {
    let atts = vec![AttachmentTrack {
        outdex: 0,
        attachment_type: "cover".to_string(),
        file_path: Some("C:/covers/poster.png".into()),
        filename: Some("cover".to_string()),
        ..AttachmentTrack::default()
    }];
    let mkv = build_attachments(&atts, 1).join(" ");
    assert!(mkv.contains("-attach C:/covers/poster.png"));
    assert!(mkv.contains("-metadata:s:t:1 mimetype=image/png"));
    assert!(mkv.contains("filename=cover.png"));

    let (inputs, files) = build_mp4_cover_inputs(&atts, Some(12.5));
    assert_eq!(files.len(), 1);
    assert!(inputs.join(" ").contains("-itsoffset 12.5"));
    let maps = build_mp4_cover_maps(files.len(), 1).join(" ");
    assert!(maps.contains("-tag:v:1 0"));
    assert!(maps.contains("-disposition:v:1 attached_pic"));
}

#[test]
fn filter_order_tonemap_bitmap_and_nlmeans_fallback() {
    let mut p = FilterParams::with_defaults();
    p.deinterlace = true;
    p.crop = Some(Crop {
        top: 140,
        bottom: 140,
        left: 0,
        right: 0,
        width: 1920,
        height: 800,
    });
    p.scale = Some("1280:536".to_string());
    p.rotate = 1;
    p.denoise = Some("nlmeans_opencl=s=2".to_string());
    p.enable_opencl = false;
    p.remove_hdr = true;
    p.burn_in_subtitle_track = Some(2);
    p.burn_in_subtitle_type = Some(SubtitleKind::Pgs);
    p.burn_in_file_index = 0;
    let fc = generate_filter_complex(&p);
    assert!(fc.contains("[tonemapped];[tonemapped][0:2]overlay[subbed];[subbed]"));
    assert!(fc.contains("nlmeans=s=2"));
    assert!(!fc.contains("nlmeans_opencl"));
    assert!(fc.contains("crop=1920:800:0:140,scale=1280:536:flags=lanczos,setsar=1:1,transpose=1"));
}

#[test]
fn text_sub_burn_in_original_size_after_crop_and_rotate() {
    let mut p = FilterParams::with_defaults();
    p.source_path = Some("C:\\dir\\sub.srt".to_string());
    p.source_width = Some(1920);
    p.source_height = Some(1080);
    p.crop = Some(Crop {
        top: 100,
        bottom: 100,
        left: 0,
        right: 0,
        width: 1920,
        height: 880,
    });
    p.rotate = 1;
    p.burn_in_subtitle_track = Some(0);
    p.burn_in_subtitle_type = Some(SubtitleKind::Text);
    let fc = generate_filter_complex(&p);
    assert!(fc.contains("original_size=880x1920"));
    assert!(fc.contains("C\\\\\\:\\\\dir\\\\sub.srt") || fc.contains("C\\:\\\\dir\\\\sub.srt"));
}

#[test]
fn strict_interleave_and_hdr_helpers() {
    assert!(use_strict_interleave(None, &[], &[], false));
    assert!(!use_strict_interleave(
        None,
        &["-map".to_string()],
        &[],
        false
    ));
    assert!(use_strict_interleave(
        Some(true),
        &["-map".to_string()],
        &[],
        true
    ));

    assert_eq!(get_bit_depth("yuv420p10le"), 10);
    assert_eq!(get_bit_depth("p010le"), 10);
    assert_eq!(get_bit_depth("yuv420p"), 8);
    assert!(is_hdr_bit_depth("yuv422p12le"));

    let md = MasterDisplay::from_data(&MasteringDisplayData {
        red: "(34000,16000)".to_string(),
        green: "(13250,34500)".to_string(),
        blue: "(7500,3000)".to_string(),
        white: "(15635,16450)".to_string(),
        luminance: "(10000000,1)".to_string(),
    })
    .expect("valid md");
    assert!(md.to_svt_av1().contains("G(0.2650,0.6900)"));
}
