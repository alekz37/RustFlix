use std::path::PathBuf;

use rustflix_core::models::video::{compute_output_dimensions, ResolutionMethod};
use rustflix_core::path_utils::{quoted_path, split_extra_args, validate_ffmpeg_color};
use rustflix_core::probe::{
    guess_bit_depth, parse_cropdetect_output, parse_idet_output, parse_probe_json,
    unquote_concat_value,
};
use rustflix_core::time::{number_to_time, time_to_number};
use serde_json::json;

#[test]
fn time_roundtrip_and_leading_zero_fraction() {
    assert_eq!(number_to_time(0.0), "0:00:00");
    assert_eq!(number_to_time(3945.003), "1:05:45.003");
    let parsed = time_to_number("1:05:45.003").expect("valid time");
    assert!((parsed - 3945.003).abs() < 1e-6);
    assert!(time_to_number("bad:time:val").is_err());
}

#[test]
fn path_utils_escaping_and_color_validation() {
    assert_eq!(
        quoted_path("C:\\a\\b'c.srt"),
        "C\\:\\\\a\\\\b'\\\\\\''c.srt"
    );
    assert_eq!(validate_ffmpeg_color("black", "white"), "black");
    assert_eq!(validate_ffmpeg_color("#ff00aa@0.5", "black"), "#ff00aa@0.5");
    assert_eq!(validate_ffmpeg_color("not;valid", "black"), "black");

    let args = split_extra_args("-x265-params 'aq-mode=3:psy-rd=2.0' --flag").expect("split ok");
    assert_eq!(args, vec!["-x265-params", "aq-mode=3:psy-rd=2.0", "--flag"]);
    assert!(split_extra_args("\"unclosed").is_err());
}

#[test]
fn probe_json_bit_depth_cropdetect_and_idet() {
    assert_eq!(guess_bit_depth("yuv420p10le", None), 10);
    assert_eq!(guess_bit_depth("unknown", Some("bt2020")), 10);
    assert_eq!(guess_bit_depth("yuv420p", Some("bt709")), 8);

    assert_eq!(
        unquote_concat_value("'my movie\\'s part 1.mkv'"),
        "my movie\\s part 1.mkv"
    );

    let stderr_crop = "\
[Parsed_cropdetect_0 @ 0000] x1:0 x2:1919 y1:140 y2:939 w:1920 h:800 x:0 y:140 crop=1920:800:0:140
[Parsed_cropdetect_0 @ 0000] x1:0 x2:1919 y1:0 y2:1079 w:-1 h:-1 x:0 y:0 crop=-1:-1:0:0
[Parsed_cropdetect_0 @ 0000] x1:0 x2:1919 y1:100 y2:979 w:1920 h:880 x:0 y:100 crop=1920:880:0:100";
    let crop = parse_cropdetect_output(stderr_crop, 1920, 1080).expect("crop found");
    assert_eq!(
        (crop.top, crop.bottom, crop.left, crop.right),
        (100, 100, 0, 0)
    );
    assert_eq!((crop.width, crop.height), (1920, 880));

    let idet_tff = "[Parsed_idet_0 @ 0000] Single frame detection: TFF:   693 BFF:     0 Progressive:    39 Undetermined:   269";
    assert_eq!(parse_idet_output(idet_tff), Some("tff"));

    // Real 4K progressive false-positive regression (Interstellar IMAX intro)
    let idet_4k_prog = "\
[Parsed_idet_0 @ 0000] Single frame detection: TFF:    19 BFF:    18 Progressive:    17 Undetermined:    47
[Parsed_idet_0 @ 0000] Multi frame detection: TFF:     0 BFF:     0 Progressive:    55 Undetermined:    46";
    assert_eq!(parse_idet_output(idet_4k_prog), None);

    // True interlaced confirmed by multi-frame detection
    let idet_multi_tff = "\
[Parsed_idet_0 @ 0000] Single frame detection: TFF:   693 BFF:     0 Progressive:    39 Undetermined:   269
[Parsed_idet_0 @ 0000] Multi frame detection: TFF:   911 BFF:     0 Progressive:    41 Undetermined:    49";
    assert_eq!(parse_idet_output(idet_multi_tff), Some("tff"));

    let raw = json!({
        "format": { "duration": "300.5", "bit_rate": "8000000" },
        "streams": [
            { "index": 0, "codec_type": "video", "codec_name": "hevc", "width": 1920, "height": 1080, "pix_fmt": "yuv420p10le" },
            { "index": 1, "codec_type": "audio", "codec_name": "ac3", "channels": 6, "tags": { "language": "eng" } },
            { "index": 2, "codec_type": "subtitle", "codec_name": "hdmv_pgs_subtitle", "tags": { "language": "ita" } }
        ]
    });
    let video = parse_probe_json(&raw, PathBuf::from("a.mkv"), PathBuf::from("w"), false)
        .expect("probe ok");
    assert_eq!(video.width(), 1920);
    assert_eq!(video.height(), 1080);
    assert_eq!(video.audio_tracks.len(), 1);
    assert_eq!(video.subtitle_tracks.len(), 1);
    assert!(video.subtitle_tracks[0].subtitle_type.is_bitmap());
}

#[test]
fn output_dimensions_rounding() {
    assert_eq!(
        compute_output_dimensions(
            1920,
            1080,
            140,
            140,
            0,
            0,
            ResolutionMethod::Width,
            Some("1280")
        ),
        Some((1280, 536))
    );
    assert_eq!(
        compute_output_dimensions(
            1920,
            1080,
            0,
            0,
            0,
            0,
            ResolutionMethod::Custom,
            Some("1280:-2")
        ),
        Some((1280, 720))
    );
    assert_eq!(
        compute_output_dimensions(
            1920,
            1080,
            600,
            600,
            0,
            0,
            ResolutionMethod::Width,
            Some("1280")
        ),
        None
    );
}
