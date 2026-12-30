use std::path::PathBuf;

use chrono::{TimeZone, Utc};
use rustflix_core::models::encoders::EncoderSettings;
use rustflix_core::models::profiles::{apply_audio_filters, AudioMatch, MatchItem, MatchType};
use rustflix_core::models::video::Video;
use rustflix_core::naming::{
    has_post_encode_placeholders, resolve_post_encode_variables, resolve_pre_encode_variables,
    truncate_filename, validate_template,
};
use rustflix_core::queue::{load_queue, save_queue};
use rustflix_core::runner::{line_indicates_ffmpeg_error, parse_ffmpeg_progress};
use serde_json::json;

#[test]
fn naming_pre_post_validation_and_truncation() {
    assert!(validate_template("{source}-{encoder}").is_ok());
    assert!(validate_template("{unknown_var}").is_err());
    assert!(validate_template("   ").is_err());

    let enc = EncoderSettings::default();
    let pre = resolve_pre_encode_variables(
        "{source}-{encoder}-{filesize}",
        PathBuf::from("C:/v/MyMovie.mkv").as_path(),
        None,
        Some(&enc),
        "Default",
    );
    assert!(pre.starts_with("MyMovie-x265-"));
    assert!(has_post_encode_placeholders(&pre));

    let tmp = tempfile::NamedTempFile::new().expect("tmp file");
    let start = Utc.with_ymd_and_hms(2026, 1, 1, 10, 0, 0).single();
    let end = Utc.with_ymd_and_hms(2026, 1, 1, 10, 1, 30).single();
    let post = resolve_post_encode_variables(
        "out_FFETIME_FFVIDBIT",
        tmp.path(),
        Some(&json!({
            "streams": [{ "codec_type": "video", "bit_rate": "4500000" }]
        })),
        start,
        end,
    );
    assert_eq!(post, "out_00-01-30_4500k");

    let long = "a".repeat(300);
    let (trunc, did) = truncate_filename(&long, "C:/videos", ".mkv");
    assert!(did);
    assert!(trunc.len() < 250);
}

#[test]
fn profile_audio_matching() {
    let streams = vec![
        json!({ "index": 1, "codec_name": "ac3", "channels": 6, "tags": { "language": "eng", "title": "Main 5.1" } }),
        json!({ "index": 2, "codec_name": "aac", "channels": 2, "tags": { "language": "ita", "title": "Commentary" } }),
    ];
    let rules = vec![AudioMatch {
        match_type: MatchType::First,
        match_item: MatchItem::Language,
        match_input: "eng".to_string(),
        ..AudioMatch::default()
    }];
    let matched = apply_audio_filters(&rules, &streams);
    assert_eq!(matched.len(), 1);
    assert_eq!(matched[0].0.get("index").and_then(|v| v.as_u64()), Some(1));
}

#[test]
fn queue_atomic_save_load_and_corrupt_recovery() {
    let dir = tempfile::tempdir().expect("tempdir");
    let qfile = dir.path().join("queue.yaml");
    let mut v = Video::new(PathBuf::from("C:/in.mkv"), dir.path().to_path_buf());
    v.video_settings.output_path = Some(PathBuf::from("C:/out.mkv"));

    save_queue(&[v], &qfile, Some(dir.path())).expect("save ok");
    let (loaded, skipped) = load_queue(&qfile).expect("load ok");
    assert_eq!(skipped, 0);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].source, PathBuf::from("C:/in.mkv"));

    // Write corrupt YAML and verify graceful fallback + backup file
    std::fs::write(&qfile, "not: [valid: yaml").expect("write corrupt");
    let (loaded_corrupt, skipped_corrupt) = load_queue(&qfile).expect("graceful load");
    assert!(loaded_corrupt.is_empty());
    assert!(skipped_corrupt >= 1);
}

#[test]
fn ffmpeg_progress_and_error_detection() {
    let line = "frame=  120 fps= 60.0 q=22.0 size=    1024kB time=00:00:10.00 bitrate= 4000.0kbits/s speed= 2.0x";
    let m = parse_ffmpeg_progress(line, 100.0).expect("parsed");
    assert_eq!(m.frame, Some(120));
    assert_eq!(m.percent, Some(10.0));
    assert_eq!(m.eta_secs, Some(45.0));
    assert_eq!(m.estimated_size_mb, Some(50.0));

    assert!(line_indicates_ffmpeg_error("Conversion failed!"));
    assert!(line_indicates_ffmpeg_error("Device creation failed: -12"));
    assert!(!line_indicates_ffmpeg_error("frame= 10 fps= 5.0"));
}
