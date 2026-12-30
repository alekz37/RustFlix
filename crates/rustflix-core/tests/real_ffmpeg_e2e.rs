#![allow(clippy::field_reassign_with_default)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rustflix_core::config::Config;
use rustflix_core::encoders::build_commands;
use rustflix_core::models::encoders::*;
use rustflix_core::models::video::{CommandSpec, Crop, ResolutionMethod};
use rustflix_core::post_encode::{post_encode_process, validate_output};
use rustflix_core::probe::{
    detect_environment, detect_interlaced, extract_cover_attachment, extract_subtitle_track,
    probe_raw_json, probe_video, render_preview_rgba_filtered, render_thumbnail_rgba,
    run_auto_crop_fast,
};
use rustflix_core::runner::{EncodingWorker, ExecuteRequest, WorkerCommand, WorkerEvent};
use serde_json::Value;

struct Fixtures {
    dir: PathBuf,
    h264_multi_mp4: PathBuf,
    h264_multi_mkv: PathBuf,
    hevc_hdr10_mkv: PathBuf,
    letterbox_mp4: PathBuf,
    interlaced_mp4: PathBuf,
    cover_png: PathBuf,
    cover_mkv: PathBuf,
    ext_audio_aac: PathBuf,
    ext_sub_srt: PathBuf,
}

fn find_exe(name: &str) -> Option<PathBuf> {
    let probe_cmd = if cfg!(windows) { "where" } else { "which" };
    let out = Command::new(probe_cmd).arg(name).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let first = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    if first.is_empty() {
        None
    } else {
        Some(PathBuf::from(first))
    }
}

fn test_config(work_dir: &Path) -> Option<Config> {
    let ffmpeg = find_exe("ffmpeg")?;
    let ffprobe = find_exe("ffprobe")?;
    let mut cfg = Config::default();
    cfg.ffmpeg = Some(ffmpeg);
    cfg.ffprobe = Some(ffprobe);
    cfg.work_path = work_dir.to_path_buf();
    cfg.prefer_cuda_pipeline = Some(true);
    cfg.enable_history = true;
    Some(cfg)
}

fn run_ffmpeg_ok(ffmpeg: &Path, args: &[&str]) -> bool {
    let output = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .output();
    match output {
        Ok(o) if o.status.success() => true,
        Ok(o) => {
            eprintln!(
                "fixture ffmpeg failed ({:?}): {}\nstderr: {}",
                o.status.code(),
                args.join(" "),
                String::from_utf8_lossy(&o.stderr)
            );
            false
        }
        Err(e) => {
            eprintln!("fixture ffmpeg spawn failed: {e}");
            false
        }
    }
}

fn fixtures() -> Option<&'static Fixtures> {
    static FIXTURES: OnceLock<Option<Fixtures>> = OnceLock::new();
    FIXTURES
        .get_or_init(|| {
            let ffmpeg = find_exe("ffmpeg")?;
            let _ffprobe = find_exe("ffprobe")?;

            let dir = std::env::temp_dir()
                .join(format!("rustflix_real_e2e_{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).ok()?;

            // External subtitle SRT fixtures
            let sub1 = dir.join("sub1_en.srt");
            let sub2 = dir.join("sub2_it.srt");
            let ext_sub_srt = dir.join("ext_sub.srt");
            fs::write(
                &sub1,
                "1\n00:00:00,000 --> 00:00:01,500\nHello English\n\n2\n00:00:01,500 --> 00:00:03,000\nSecond line\n",
            )
            .ok()?;
            fs::write(
                &sub2,
                "1\n00:00:00,000 --> 00:00:01,500\nCiao Italiano\n\n2\n00:00:01,500 --> 00:00:03,000\nSeconda riga\n",
            )
            .ok()?;
            fs::write(
                &ext_sub_srt,
                "1\n00:00:00,000 --> 00:00:02,000\nExternal subtitle\n",
            )
            .ok()?;

            let sub1_s = sub1.to_string_lossy().to_string();
            let sub2_s = sub2.to_string_lossy().to_string();

            // 1. 8-bit H.264 MP4 w/ 2 audio tracks + 2 mov_text subtitle tracks (3s @ 640x360)
            let h264_multi_mp4 = dir.join("h264_multi.mp4");
            let h264_mp4_s = h264_multi_mp4.to_string_lossy().to_string();
            if !run_ffmpeg_ok(
                &ffmpeg,
                &[
                    "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=3",
                    "-f", "lavfi", "-i", "sine=frequency=440:duration=3",
                    "-f", "lavfi", "-i", "sine=frequency=880:duration=3",
                    "-i", &sub1_s,
                    "-i", &sub2_s,
                    "-map", "0:v:0",
                    "-map", "1:a:0",
                    "-map", "2:a:0",
                    "-map", "3:s:0",
                    "-map", "4:s:0",
                    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-crf", "23",
                    "-c:a", "aac", "-b:a", "96k",
                    "-c:s", "mov_text",
                    "-metadata:s:a:0", "language=eng",
                    "-metadata:s:a:1", "language=ita",
                    "-metadata:s:s:0", "language=eng",
                    "-metadata:s:s:1", "language=ita",
                    &h264_mp4_s,
                ],
            ) {
                return None;
            }

            // Also MKV variant with true SRT tracks for subtitle extraction & copy outdex verification
            let h264_multi_mkv = dir.join("h264_multi.mkv");
            let h264_mkv_s = h264_multi_mkv.to_string_lossy().to_string();
            if !run_ffmpeg_ok(
                &ffmpeg,
                &[
                    "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=3",
                    "-f", "lavfi", "-i", "sine=frequency=440:duration=3",
                    "-f", "lavfi", "-i", "sine=frequency=880:duration=3",
                    "-i", &sub1_s,
                    "-i", &sub2_s,
                    "-map", "0:v:0",
                    "-map", "1:a:0",
                    "-map", "2:a:0",
                    "-map", "3:s:0",
                    "-map", "4:s:0",
                    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-crf", "23",
                    "-c:a", "aac", "-b:a", "96k",
                    "-c:s", "srt",
                    "-metadata:s:a:0", "language=eng",
                    "-metadata:s:a:1", "language=ita",
                    "-metadata:s:s:0", "language=eng",
                    "-metadata:s:s:1", "language=ita",
                    &h264_mkv_s,
                ],
            ) {
                return None;
            }

            // 2. 10-bit HEVC HDR10 MKV (2s @ 320x180)
            let hevc_hdr10_mkv = dir.join("hevc_hdr10.mkv");
            let hdr_s = hevc_hdr10_mkv.to_string_lossy().to_string();
            if !run_ffmpeg_ok(
                &ffmpeg,
                &[
                    "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=24:duration=2",
                    "-c:v", "libx265", "-preset", "ultrafast", "-pix_fmt", "yuv420p10le",
                    "-color_primaries", "bt2020",
                    "-color_trc", "smpte2084",
                    "-colorspace", "bt2020nc",
                    "-x265-params",
                    "hdr10=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):max-cll=1000,400:log-level=error",
                    &hdr_s,
                ],
            ) {
                return None;
            }

            // 3. Letterboxed video for auto-crop (640x360 with 60px black bars top & bottom)
            let letterbox_mp4 = dir.join("letterbox.mp4");
            let lb_s = letterbox_mp4.to_string_lossy().to_string();
            if !run_ffmpeg_ok(
                &ffmpeg,
                &[
                    "-f", "lavfi", "-i", "testsrc2=size=640x240:rate=24:duration=3",
                    "-vf", "pad=640:360:0:60:black",
                    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-crf", "20",
                    &lb_s,
                ],
            ) {
                return None;
            }

            // 4. Interlaced video (640x360 TFF)
            let interlaced_mp4 = dir.join("interlaced.mp4");
            let intl_s = interlaced_mp4.to_string_lossy().to_string();
            assert!(
                run_ffmpeg_ok(
                    &ffmpeg,
                    &[
                        "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=60:duration=2",
                        "-vf", "tinterlace=interleave_top,setfield=tff",
                        "-c:v", "libx264", "-preset", "ultrafast", "-flags", "+ilme+ildct",
                        "-x264-params", "tff=1",
                        "-pix_fmt", "yuv420p", "-crf", "20",
                        &intl_s,
                    ],
                ),
                "failed to generate interlaced.mp4 fixture"
            );

            // 5. Cover PNG & MKV with cover attachment
            let cover_png = dir.join("cover.png");
            let cover_s = cover_png.to_string_lossy().to_string();
            if !run_ffmpeg_ok(
                &ffmpeg,
                &[
                    "-f", "lavfi", "-i", "color=c=dodgerblue:s=160x240:d=1",
                    "-frames:v", "1",
                    &cover_s,
                ],
            ) {
                return None;
            }

            let cover_mkv = dir.join("with_cover.mkv");
            let cover_mkv_s = cover_mkv.to_string_lossy().to_string();
            assert!(
                run_ffmpeg_ok(
                    &ffmpeg,
                    &[
                        "-i", &h264_mkv_s,
                        "-c", "copy",
                        "-attach", &cover_s,
                        "-metadata:s:t", "mimetype=image/png",
                        "-metadata:s:t", "filename=cover.png",
                        &cover_mkv_s,
                    ],
                ),
                "failed to generate with_cover.mkv fixture"
            );

            // 6. External audio AAC for Modify test
            let ext_audio_aac = dir.join("ext_audio.aac");
            let ext_audio_s = ext_audio_aac.to_string_lossy().to_string();
            if !run_ffmpeg_ok(
                &ffmpeg,
                &[
                    "-f", "lavfi", "-i", "sine=frequency=660:duration=2",
                    "-c:a", "aac", "-b:a", "96k",
                    &ext_audio_s,
                ],
            ) {
                return None;
            }

            Some(Fixtures {
                dir,
                h264_multi_mp4,
                h264_multi_mkv,
                hevc_hdr10_mkv,
                letterbox_mp4,
                interlaced_mp4,
                cover_png,
                cover_mkv,
                ext_audio_aac,
                ext_sub_srt,
            })
        })
        .as_ref()
}

fn run_commands_sync(cmds: &[CommandSpec]) -> Result<(), String> {
    for cmd in cmds {
        if cmd.args.is_empty() {
            return Err(format!("Empty command args for {}", cmd.name));
        }
        let mut child = Command::new(&cmd.args[0])
            .args(&cmd.args[1..])
            .output()
            .map_err(|e| format!("Failed to spawn {}: {e}", cmd.args[0]))?;
        if !child.status.success() {
            let stderr = String::from_utf8_lossy(&child.stderr);
            child.stdout.clear();
            return Err(format!(
                "Command failed ({:?}): {}\nstderr: {}",
                child.status.code(),
                cmd.to_display_string(),
                stderr
            ));
        }
    }
    Ok(())
}

fn validate_with_ffprobe(cfg: &Config, output: &Path) -> Value {
    let raw = probe_raw_json(&cfg.ffprobe_executable(), output)
        .unwrap_or_else(|e| panic!("ffprobe failed on {}: {e}", output.display()));
    let report = validate_output(output, Some(&raw));
    assert!(report.exists, "output does not exist: {}", output.display());
    assert!(
        report.has_video_stream,
        "output missing video stream: {:?} (warnings: {:?})",
        output.display(),
        report.warnings
    );
    raw
}

fn first_video_stream(probe: &Value) -> &Value {
    probe["streams"]
        .as_array()
        .expect("streams array")
        .iter()
        .find(|s| s["codec_type"] == "video")
        .expect("video stream")
}

fn can_run_nvenc_cuda(cfg: &Config, fixture: &Path, encoder: &str, pix_fmt: &str) -> bool {
    let status = Command::new(cfg.ffmpeg_executable())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-hwaccel",
            "cuda",
            "-hwaccel_output_format",
            "cuda",
            "-extra_hw_frames",
            "8",
            "-i",
        ])
        .arg(fixture)
        .args([
            "-frames:v",
            "2",
            "-vf",
            &format!("scale_cuda=w=320:h=180:interp_algo=lanczos:format={pix_fmt}"),
            "-c:v",
            encoder,
            "-f",
            "null",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        ])
        .status();
    matches!(status, Ok(s) if s.success())
}

fn make_work_dir(fx: &Fixtures, name: &str) -> PathBuf {
    let d = fx.dir.join(name);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("create work dir");
    d
}

// ---------------------------------------------------------------------------
// 1. Probing, Auto-Crop, Deinterlace Detection, Preview, Extract, Post-Encode
// ---------------------------------------------------------------------------

#[test]
fn real_probe_autocrop_idet_previews_and_extractors() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "helpers");
    let cfg = test_config(&work).unwrap();

    // probe_video on multi-track MP4
    let v_mp4 = probe_video(&cfg, &fx.h264_multi_mp4, work.clone()).expect("probe h264 mp4");
    assert_eq!(v_mp4.width(), 640);
    assert_eq!(v_mp4.height(), 360);
    assert_eq!(v_mp4.audio_tracks.len(), 2, "expected 2 audio tracks");
    assert_eq!(v_mp4.subtitle_tracks.len(), 2, "expected 2 subtitle tracks");
    assert!(v_mp4.duration > 2.0);

    // probe_video on HDR10 MKV
    let v_hdr = probe_video(&cfg, &fx.hevc_hdr10_mkv, work.clone()).expect("probe hdr10 mkv");
    assert_eq!(v_hdr.streams.video.len(), 1);
    assert!(
        v_hdr.hdr_type().contains("HDR")
            || v_hdr.streams.video[0]["pix_fmt"]
                .as_str()
                .unwrap_or("")
                .contains("10"),
        "expected HDR/10-bit detection, got hdr={} pix_fmt={:?}",
        v_hdr.hdr_type(),
        v_hdr.streams.video[0]["pix_fmt"]
    );

    // run_auto_crop_fast on letterboxed clip (CPU fallback always works)
    let crop = run_auto_crop_fast(&cfg, &fx.letterbox_mp4, 640, 360, 0, 0.5, false)
        .expect("run_auto_crop_fast")
        .expect("expected detected crop");
    assert!(
        crop.top >= 48 && crop.bottom >= 48,
        "expected black bars cropped, got {crop:?}"
    );

    // detect_interlaced on interlaced fixture
    let idet = detect_interlaced(&cfg, &fx.interlaced_mp4).expect("detect_interlaced");
    assert!(
        idet.is_some(),
        "expected interlaced field order detected on interlaced fixture"
    );

    // render_thumbnail_rgba (in-memory PPM P6)
    let (tw, th, trgba) =
        render_thumbnail_rgba(&cfg, &fx.h264_multi_mp4, 320, 0.5, 0, false)
            .expect("render_thumbnail_rgba");
    assert!(tw > 0 && tw <= 320 && th > 0);
    assert_eq!(trgba.len(), tw * th * 4);

    // render_preview_rgba_filtered (with crop + brightness eq)
    let (fw, fh, frgba) = render_preview_rgba_filtered(
        &cfg,
        &fx.h264_multi_mp4,
        320,
        0.5,
        0,
        Some("crop=400:240:120:60,eq=brightness=0.1"),
        false,
    )
    .expect("render_preview_rgba_filtered");
    assert!(fw > 0 && fh > 0);
    assert_eq!(frgba.len(), fw * fh * 4);

    // extract_subtitle_track from MKV
    let v_mkv = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe h264 mkv");
    let sub_stream_idx = v_mkv.subtitle_tracks[0].index;
    let extracted_srt = work.join("extracted.srt");
    extract_subtitle_track(&cfg, &fx.h264_multi_mkv, sub_stream_idx, &extracted_srt, false)
        .expect("extract_subtitle_track");
    let srt_text = fs::read_to_string(&extracted_srt).expect("read extracted srt");
    assert!(srt_text.contains("Hello English"), "got srt: {srt_text}");

    // extract_cover_attachment from MKV with PNG attachment
    let v_cov = probe_video(&cfg, &fx.cover_mkv, work.clone()).expect("probe cover mkv");
    assert!(!v_cov.streams.attachment.is_empty(), "expected attachment stream");
    let cov_stream_idx = v_cov.streams.attachment[0]["index"]
        .as_u64()
        .unwrap_or(0) as usize;
    let extracted_cover = extract_cover_attachment(
        &cfg.ffmpeg_executable(),
        &fx.cover_mkv,
        cov_stream_idx,
        &work,
        "out_cover.png",
    )
    .expect("extract_cover_attachment");
    assert!(extracted_cover.exists());
    assert!(fs::metadata(&extracted_cover).unwrap().len() > 100);

    // post_encode_process (with history thumbnail)
    let mut v_post = v_mp4.clone();
    v_post.video_settings.output_path = Some(fx.h264_multi_mp4.clone());
    let report = post_encode_process(&mut v_post, &cfg);
    assert!(report.exists && report.has_video_stream);
    assert!(
        v_post.status.encode_started_at.is_none() || report.warnings.is_empty(),
        "unexpected post_encode warnings: {:?}",
        report.warnings
    );

    // Verify cover PNG fixture exists (used by tests)
    assert!(fx.cover_png.exists());
}

// ---------------------------------------------------------------------------
// 2. Real NVENC Full-VRAM CUDA Pipeline & CPU Fallback
// ---------------------------------------------------------------------------

#[test]
fn real_hevc_nvenc_full_vram_cuda_pipeline() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "hevc_nvenc_cuda");
    let cfg = test_config(&work).unwrap();
    if !can_run_nvenc_cuda(&cfg, &fx.interlaced_mp4, "hevc_nvenc", "p010le") {
        eprintln!("SKIP: hevc_nvenc full-VRAM CUDA pipeline not supported on this GPU");
        return;
    }

    let mut v = probe_video(&cfg, &fx.interlaced_mp4, work.clone()).expect("probe");
    let out = work.join("hevc_nvenc_cuda.mkv");
    v.video_settings.output_path = Some(out.clone());
    v.video_settings.resolution_method = ResolutionMethod::Width;
    v.video_settings.resolution_custom = Some("320".to_string());
    v.video_settings.rotate = 1; // 90 deg -> transpose_cuda
    v.video_settings.deinterlace = true; // yadif_cuda
    v.video_settings.deinterlace_filter = "yadif".to_string();

    let mut s = HevcNvencSettings::default();
    s.pix_fmt = "p010le".to_string(); // 8-bit -> 10-bit in VRAM via scale_cuda
    s.hw_accel = true;
    s.cq = 24;
    s.bitrate = None;
    v.video_settings.video_encoder_settings = EncoderSettings::HevcNvenc(s);

    let cmds = build_commands(&v, &cfg, false).expect("build_commands");
    assert_eq!(cmds.len(), 1);
    let cmd_str = cmds[0].to_display_string();
    assert!(cmd_str.contains("scale_cuda"), "expected scale_cuda: {cmd_str}");
    assert!(cmd_str.contains("yadif_cuda"), "expected yadif_cuda: {cmd_str}");
    assert!(cmd_str.contains("transpose_cuda"), "expected transpose_cuda: {cmd_str}");
    assert!(
        cmd_str.contains("-split_encode_mode forced"),
        "expected Dual NVENC forced: {cmd_str}"
    );
    assert!(
        !cmds[0].args.iter().any(|a| a == "-pix_fmt"),
        "CUDA full-VRAM must NOT emit -pix_fmt: {cmd_str}"
    );

    run_commands_sync(&cmds).expect("hevc_nvenc CUDA encode failed");
    let probe = validate_with_ffprobe(&cfg, &out);
    let vs = first_video_stream(&probe);
    assert_eq!(vs["codec_name"], "hevc");
    assert_eq!(vs["pix_fmt"], "yuv420p10le");
}

#[test]
fn real_av1_nvenc_full_vram_cuda_pipeline() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "av1_nvenc_cuda");
    let cfg = test_config(&work).unwrap();
    if !can_run_nvenc_cuda(&cfg, &fx.h264_multi_mkv, "av1_nvenc", "p010le") {
        eprintln!("SKIP: av1_nvenc full-VRAM CUDA pipeline not supported on this GPU");
        return;
    }

    let mut v = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe");
    let out = work.join("av1_nvenc_cuda.mkv");
    v.video_settings.output_path = Some(out.clone());
    v.video_settings.resolution_method = ResolutionMethod::Width;
    v.video_settings.resolution_custom = Some("320".to_string());

    let mut s = Av1NvencSettings::default();
    s.pix_fmt = "p010le".to_string();
    s.hw_accel = true;
    s.cq = 28;
    s.bitrate = None;
    v.video_settings.video_encoder_settings = EncoderSettings::Av1Nvenc(s);

    let cmds = build_commands(&v, &cfg, false).expect("build_commands");
    assert_eq!(cmds.len(), 1);
    let cmd_str = cmds[0].to_display_string();
    assert!(cmd_str.contains("scale_cuda"), "expected scale_cuda: {cmd_str}");
    assert!(
        !cmds[0].args.iter().any(|a| a == "-pix_fmt"),
        "CUDA full-VRAM must NOT emit -pix_fmt: {cmd_str}"
    );

    run_commands_sync(&cmds).expect("av1_nvenc CUDA encode failed");
    let probe = validate_with_ffprobe(&cfg, &out);
    assert_eq!(first_video_stream(&probe)["codec_name"], "av1");
}

#[test]
fn real_hevc_nvenc_cpu_filter_fallback() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "hevc_nvenc_cpu_fb");
    let cfg = test_config(&work).unwrap();
    if !can_run_nvenc_cuda(&cfg, &fx.h264_multi_mkv, "hevc_nvenc", "nv12") {
        eprintln!("SKIP: hevc_nvenc not supported on this GPU");
        return;
    }

    let mut v = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe");
    let out = work.join("hevc_nvenc_cpu_fb.mkv");
    v.video_settings.output_path = Some(out.clone());
    // Crop + brightness forces CPU filter fallback
    v.video_settings.crop = Crop::from_margins(640, 360, 20, 40, 20, 40);
    v.video_settings.brightness = Some("0.05".to_string());

    let mut s = HevcNvencSettings::default();
    s.hw_accel = true;
    s.cq = 24;
    s.bitrate = None;
    v.video_settings.video_encoder_settings = EncoderSettings::HevcNvenc(s);

    let cmds = build_commands(&v, &cfg, false).expect("build_commands");
    assert_eq!(cmds.len(), 1);
    let cmd_str = cmds[0].to_display_string();
    assert!(!cmd_str.contains("scale_cuda"), "expected CPU fallback: {cmd_str}");
    assert!(cmd_str.contains("crop="), "expected crop filter: {cmd_str}");
    assert!(cmd_str.contains("eq="), "expected eq filter: {cmd_str}");

    run_commands_sync(&cmds).expect("hevc_nvenc CPU fallback failed");
    let probe = validate_with_ffprobe(&cfg, &out);
    let vs = first_video_stream(&probe);
    assert_eq!(vs["codec_name"], "hevc");
    assert_eq!(vs["width"], 560);
    assert_eq!(vs["height"], 320);
}

// ---------------------------------------------------------------------------
// 3. Software Encoders: x265, x264, SVT-AV1, VP9, GIF, WebP, AVIF
// ---------------------------------------------------------------------------

#[test]
fn real_x265_crf_hdr10_and_twopass_windows_nul() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "x265");
    let cfg = test_config(&work).unwrap();

    // 1-pass CRF + 10-bit HDR10
    let mut v = probe_video(&cfg, &fx.hevc_hdr10_mkv, work.clone()).expect("probe hdr");
    let out_crf = work.join("x265_hdr_crf.mkv");
    v.video_settings.output_path = Some(out_crf.clone());
    let mut s = X265Settings::default();
    s.preset = "ultrafast".to_string();
    s.crf = Some(28.0);
    s.pix_fmt = "yuv420p10le".to_string();
    v.video_settings.video_encoder_settings = EncoderSettings::X265(s);

    let cmds = build_commands(&v, &cfg, false).expect("build x265 crf");
    run_commands_sync(&cmds).expect("x265 1-pass HDR CRF failed");
    let probe = validate_with_ffprobe(&cfg, &out_crf);
    let vs = first_video_stream(&probe);
    assert_eq!(vs["codec_name"], "hevc");
    assert_eq!(vs["pix_fmt"], "yuv420p10le");

    // 2-pass bitrate (verifies `-f null NUL` works on Windows!)
    let mut v2 = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe");
    v2.video_settings.end_time = 1.0;
    let out_2p = work.join("x265_2pass.mkv");
    v2.video_settings.output_path = Some(out_2p.clone());
    let mut s2 = X265Settings::default();
    s2.preset = "ultrafast".to_string();
    s2.bitrate = Some("500k".to_string());
    s2.bitrate_passes = 2;
    v2.video_settings.video_encoder_settings = EncoderSettings::X265(s2);

    let cmds2 = build_commands(&v2, &cfg, false).expect("build x265 2-pass");
    assert_eq!(cmds2.len(), 2);
    let pass1_str = cmds2[0].to_display_string();
    assert!(
        pass1_str.contains("-f null"),
        "expected `-f null` in pass 1: {pass1_str}"
    );
    run_commands_sync(&cmds2).expect("x265 2-pass encode failed");
    let probe2 = validate_with_ffprobe(&cfg, &out_2p);
    assert_eq!(first_video_stream(&probe2)["codec_name"], "hevc");
}

#[test]
fn real_x264_crf_twopass_and_lossless() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "x264");
    let cfg = test_config(&work).unwrap();

    // 1-pass CRF
    let mut v = probe_video(&cfg, &fx.h264_multi_mp4, work.clone()).expect("probe");
    v.video_settings.end_time = 1.0;
    let out_crf = work.join("x264_crf.mp4");
    v.video_settings.output_path = Some(out_crf.clone());
    let mut s = X264Settings::default();
    s.preset = "ultrafast".to_string();
    s.crf = Some(26.0);
    v.video_settings.video_encoder_settings = EncoderSettings::X264(s);
    run_commands_sync(&build_commands(&v, &cfg, false).unwrap()).expect("x264 crf failed");
    assert_eq!(
        first_video_stream(&validate_with_ffprobe(&cfg, &out_crf))["codec_name"],
        "h264"
    );

    // 2-pass bitrate
    let out_2p = work.join("x264_2pass.mp4");
    v.video_settings.output_path = Some(out_2p.clone());
    let mut s2 = X264Settings::default();
    s2.preset = "ultrafast".to_string();
    s2.bitrate = Some("600k".to_string());
    s2.bitrate_passes = 2;
    v.video_settings.video_encoder_settings = EncoderSettings::X264(s2);
    let cmds2 = build_commands(&v, &cfg, false).unwrap();
    assert_eq!(cmds2.len(), 2);
    assert!(cmds2[0].to_display_string().contains("-f null"));
    run_commands_sync(&cmds2).expect("x264 2-pass failed");
    assert_eq!(
        first_video_stream(&validate_with_ffprobe(&cfg, &out_2p))["codec_name"],
        "h264"
    );

    // Lossless (MKV container with matching SRT subs)
    let mut v_ll = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe mkv");
    v_ll.video_settings.end_time = 1.0;
    let out_ll = work.join("x264_lossless.mkv");
    v_ll.video_settings.output_path = Some(out_ll.clone());
    let mut s3 = X264Settings::default();
    s3.preset = "ultrafast".to_string();
    s3.lossless = true;
    v_ll.video_settings.video_encoder_settings = EncoderSettings::X264(s3);
    run_commands_sync(&build_commands(&v_ll, &cfg, false).unwrap()).expect("x264 lossless failed");
    assert_eq!(
        first_video_stream(&validate_with_ffprobe(&cfg, &out_ll))["codec_name"],
        "h264"
    );
}

#[test]
fn real_svt_av1_vp9_gif_webp_and_avif() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "other_codecs");
    let cfg = test_config(&work).unwrap();
    let env = detect_environment(&cfg);

    let base = {
        let mut v = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe");
        v.video_settings.end_time = 0.8;
        v.video_settings.resolution_method = ResolutionMethod::Width;
        v.video_settings.resolution_custom = Some("320".to_string());
        v
    };

    // SVT-AV1
    if env.has_ffmpeg_encoder("libsvtav1") {
        let mut v = base.clone();
        let out = work.join("svt_av1.mkv");
        v.video_settings.output_path = Some(out.clone());
        let mut s = SvtAv1Settings::default();
        s.speed = "12".to_string();
        s.qp = Some(35.0);
        v.video_settings.video_encoder_settings = EncoderSettings::SvtAv1(s);
        run_commands_sync(&build_commands(&v, &cfg, false).unwrap()).expect("svt_av1 failed");
        assert_eq!(
            first_video_stream(&validate_with_ffprobe(&cfg, &out))["codec_name"],
            "av1"
        );
    }

    // VP9 (disable audio/subs for WebM since AAC/SRT aren't WebM-native)
    if env.has_ffmpeg_encoder("libvpx-vp9") {
        let mut v = base.clone();
        for a in &mut v.audio_tracks {
            a.enabled = false;
        }
        for sub in &mut v.subtitle_tracks {
            sub.enabled = false;
        }
        let out = work.join("vp9.webm");
        v.video_settings.output_path = Some(out.clone());
        let mut s = Vp9Settings::default();
        s.speed = 8;
        s.crf = 35;
        v.video_settings.video_encoder_settings = EncoderSettings::Vp9(s);
        run_commands_sync(&build_commands(&v, &cfg, false).unwrap()).expect("vp9 failed");
        assert_eq!(
            first_video_stream(&validate_with_ffprobe(&cfg, &out))["codec_name"],
            "vp9"
        );
    }

    // GIF
    {
        let mut v = base.clone();
        let out = work.join("out.gif");
        v.video_settings.output_path = Some(out.clone());
        let mut s = GifSettings::default();
        s.fps = 10;
        v.video_settings.video_encoder_settings = EncoderSettings::Gif(s);
        run_commands_sync(&build_commands(&v, &cfg, false).unwrap()).expect("gif failed");
        assert_eq!(
            first_video_stream(&validate_with_ffprobe(&cfg, &out))["codec_name"],
            "gif"
        );
    }

    // WebP
    if env.has_ffmpeg_encoder("libwebp") {
        let mut v = base.clone();
        let out = work.join("out.webp");
        v.video_settings.output_path = Some(out.clone());
        let mut s = WebpSettings::default();
        s.quality = 60;
        v.video_settings.video_encoder_settings = EncoderSettings::Webp(s);
        run_commands_sync(&build_commands(&v, &cfg, false).unwrap()).expect("webp failed");
        assert!(out.exists() && fs::metadata(&out).unwrap().len() > 100);
    }

    // AVIF (SVT-AV1)
    if env.has_ffmpeg_encoder("libsvtav1") {
        let mut v = base;
        let out = work.join("out.avif");
        v.video_settings.output_path = Some(out.clone());
        let mut s = SvtAv1AvifSettings::default();
        s.speed = "10".to_string();
        s.crf = 35;
        v.video_settings.video_encoder_settings = EncoderSettings::SvtAv1Avif(s);
        run_commands_sync(&build_commands(&v, &cfg, false).unwrap()).expect("avif failed");
        assert!(out.exists() && fs::metadata(&out).unwrap().len() > 100);
    }
}

// ---------------------------------------------------------------------------
// 4. Copy (contiguous outdex!) & Modify (external audio + subtitle)
// ---------------------------------------------------------------------------

#[test]
fn real_copy_disabled_audio1_keeps_audio2_contiguous_and_rotates() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "copy_outdex");
    let cfg = test_config(&work).unwrap();

    let mut v = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe mkv");
    assert_eq!(v.audio_tracks.len(), 2);
    assert_eq!(v.subtitle_tracks.len(), 2);

    // Disable audio track #1, keep audio track #2 -> output audio must be index 0:a:0 (stream outdex 1)
    // and subtitles must be contiguous after it (outdex 2, 3)!
    v.audio_tracks[0].enabled = false;
    v.audio_tracks[1].enabled = true;
    v.video_settings.rotate = 1;
    let out = work.join("copy_outdex.mkv");
    v.video_settings.output_path = Some(out.clone());
    v.video_settings.video_encoder_settings = EncoderSettings::Copy(CopySettings::default());

    let cmds = build_commands(&v, &cfg, false).expect("build copy");
    run_commands_sync(&cmds).expect("copy encode failed");

    let probe = validate_with_ffprobe(&cfg, &out);
    let streams = probe["streams"].as_array().unwrap();
    let audio_streams: Vec<_> = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .collect();
    let sub_streams: Vec<_> = streams
        .iter()
        .filter(|s| s["codec_type"] == "subtitle")
        .collect();
    assert_eq!(audio_streams.len(), 1, "expected exactly 1 audio stream");
    assert_eq!(sub_streams.len(), 2, "expected 2 subtitle streams");
}

#[test]
fn real_modify_adds_external_audio_and_subtitle() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "modify_ext");
    let cfg = test_config(&work).unwrap();

    let mut v = probe_video(&cfg, &fx.h264_multi_mkv, work.clone()).expect("probe mkv");
    let out = work.join("modified.mkv");
    v.video_settings.output_path = Some(out.clone());

    let mut s = ModifySettings::default();
    s.add_audio_track = fx.ext_audio_aac.to_string_lossy().to_string();
    s.add_subtitle_track = fx.ext_sub_srt.to_string_lossy().to_string();
    v.video_settings.video_encoder_settings = EncoderSettings::Modify(s);

    let cmds = build_commands(&v, &cfg, false).expect("build modify");
    run_commands_sync(&cmds).expect("modify encode failed");

    let probe = validate_with_ffprobe(&cfg, &out);
    let streams = probe["streams"].as_array().unwrap();
    let audio_count = streams.iter().filter(|s| s["codec_type"] == "audio").count();
    let sub_count = streams
        .iter()
        .filter(|s| s["codec_type"] == "subtitle")
        .count();
    assert!(
        audio_count >= 3,
        "expected >= 3 audio streams after adding external audio, got {audio_count}"
    );
    assert!(
        sub_count >= 3,
        "expected >= 3 subtitle streams after adding external sub, got {sub_count}"
    );
}

// ---------------------------------------------------------------------------
// 5. Real EncodingWorker Tests
// ---------------------------------------------------------------------------

#[test]
fn real_worker_logs_progress_missing_exe_concurrency_and_cancel() {
    let Some(fx) = fixtures() else {
        eprintln!("SKIP: ffmpeg/ffprobe not available");
        return;
    };
    let work = make_work_dir(fx, "worker_e2e");
    let cfg = test_config(&work).unwrap();
    let ffmpeg = cfg.ffmpeg.clone().unwrap();

    // A. Real encode via EncodingWorker: LogLines + Progress (\r parsing) + Complete
    {
        let worker = EncodingWorker::spawn(work.clone());
        let out = work.join("worker_job1.mkv");
        let cmd = CommandSpec::new(
            vec![
                ffmpeg.to_string_lossy().into(),
                "-y".into(),
                "-i".into(),
                fx.h264_multi_mp4.to_string_lossy().into(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "ultrafast".into(),
                "-crf".into(),
                "25".into(),
                "-stats_period".into(),
                "0.1".into(),
                out.to_string_lossy().into(),
            ],
            "x264_worker",
            ffmpeg.to_string_lossy(),
        );
        worker.send(WorkerCommand::Execute(ExecuteRequest {
            video_uuid: "job-1".into(),
            command: cmd,
            work_dir: work.clone(),
            log_name: "worker_job1".into(),
            total_duration_secs: 3.0,
        }));

        let mut logs = 0usize;
        let mut saw_progress = false;
        let mut saw_complete = false;
        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            if let Ok(ev) = worker.receiver().recv_timeout(Duration::from_millis(200)) {
                match ev {
                    WorkerEvent::LogLine { .. } => logs += 1,
                    WorkerEvent::Progress { metrics, .. } => {
                        if metrics.frame.is_some() || metrics.time_secs.is_some() {
                            saw_progress = true;
                        }
                    }
                    WorkerEvent::Complete { .. } => {
                        saw_complete = true;
                        break;
                    }
                    WorkerEvent::Error { message, .. } => {
                        panic!("unexpected worker error: {message}");
                    }
                    _ => {}
                }
            }
        }
        assert!(logs > 0, "expected non-empty LogLines");
        assert!(saw_progress, "expected Progress update from \\r parsing");
        assert!(saw_complete, "expected Complete event");
        validate_with_ffprobe(&cfg, &out);
    }

    // B. Missing executable produces [ERROR] LogLine + non-empty on-disk .log + Error event
    {
        let worker = EncodingWorker::spawn(work.clone());
        let cmd = CommandSpec::new(
            vec![
                "nonexistent_rustflix_tool_xyz_12345".into(),
                "--version".into(),
            ],
            "missing_tool",
            "nonexistent_rustflix_tool_xyz_12345",
        );
        worker.send(WorkerCommand::Execute(ExecuteRequest {
            video_uuid: "job-missing".into(),
            command: cmd,
            work_dir: work.clone(),
            log_name: "missing_tool_log".into(),
            total_duration_secs: 1.0,
        }));

        let mut saw_err_log = false;
        let mut saw_err_event = false;
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Ok(ev) = worker.receiver().recv_timeout(Duration::from_millis(200)) {
                match ev {
                    WorkerEvent::LogLine { line, .. } => {
                        if line.contains("[ERROR]") {
                            saw_err_log = true;
                        }
                    }
                    WorkerEvent::Error { .. } => {
                        saw_err_event = true;
                        break;
                    }
                    _ => {}
                }
            }
        }
        assert!(saw_err_log, "expected [ERROR] LogLine on missing exe");
        assert!(saw_err_event, "expected Error event on missing exe");
        let has_non_empty_log = fs::read_dir(&work)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.contains("missing_tool_log")
                    && name.ends_with(".log")
                    && e.metadata().map(|m| m.len() > 0).unwrap_or(false)
            });
        assert!(has_non_empty_log, "expected non-empty .log file on disk");
    }

    // C. Concurrent 2-job execution (SetConcurrency(2))
    {
        let worker = EncodingWorker::spawn(work.clone());
        worker.send(WorkerCommand::SetConcurrency(2));

        let mut started_ids = std::collections::HashSet::new();
        let mut completed_ids = std::collections::HashSet::new();

        for idx in 1..=2 {
            let out = work.join(format!("conc_{idx}.mkv"));
            let cmd = CommandSpec::new(
                vec![
                    ffmpeg.to_string_lossy().into(),
                    "-y".into(),
                    "-i".into(),
                    fx.h264_multi_mp4.to_string_lossy().into(),
                    "-t".into(),
                    "1".into(),
                    "-c:v".into(),
                    "libx264".into(),
                    "-preset".into(),
                    "ultrafast".into(),
                    out.to_string_lossy().into(),
                ],
                format!("conc_{idx}"),
                ffmpeg.to_string_lossy(),
            );
            worker.send(WorkerCommand::Execute(ExecuteRequest {
                video_uuid: format!("conc-{idx}"),
                command: cmd,
                work_dir: work.clone(),
                log_name: format!("conc_{idx}"),
                total_duration_secs: 1.0,
            }));
        }

        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline && completed_ids.len() < 2 {
            if let Ok(ev) = worker.receiver().recv_timeout(Duration::from_millis(200)) {
                match ev {
                    WorkerEvent::Started { video_uuid, .. } => {
                        started_ids.insert(video_uuid);
                    }
                    WorkerEvent::Complete { video_uuid, .. } => {
                        completed_ids.insert(video_uuid);
                    }
                    WorkerEvent::Error { message, .. } => {
                        panic!("concurrent job failed: {message}");
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(started_ids.len(), 2, "expected both concurrent jobs to start");
        assert_eq!(completed_ids.len(), 2, "expected both concurrent jobs to complete");
    }

    // D. CancelJob
    {
        let worker = EncodingWorker::spawn(work.clone());
        let out = work.join("cancelled.mkv");
        let cmd = CommandSpec::new(
            vec![
                ffmpeg.to_string_lossy().into(),
                "-y".into(),
                "-f".into(),
                "lavfi".into(),
                "-i".into(),
                "testsrc2=size=640x360:rate=30:duration=60".into(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "slow".into(),
                out.to_string_lossy().into(),
            ],
            "long_job",
            ffmpeg.to_string_lossy(),
        );
        worker.send(WorkerCommand::Execute(ExecuteRequest {
            video_uuid: "job-cancel".into(),
            command: cmd,
            work_dir: work,
            log_name: "cancel_job".into(),
            total_duration_secs: 60.0,
        }));

        let mut cancelled = false;
        let mut cancel_sent = false;
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if let Ok(ev) = worker.receiver().recv_timeout(Duration::from_millis(150)) {
                match ev {
                    WorkerEvent::Started { video_uuid, .. } if !cancel_sent => {
                        worker.send(WorkerCommand::CancelJob(video_uuid));
                        cancel_sent = true;
                    }
                    WorkerEvent::Cancelled { .. } => {
                        cancelled = true;
                        break;
                    }
                    _ => {}
                }
            }
        }
        assert!(cancel_sent, "job never started before cancel");
        assert!(cancelled, "expected Cancelled event after CancelJob");
    }
}
