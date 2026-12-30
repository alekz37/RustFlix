use std::path::PathBuf;

use rustflix_core::config::Config;
use rustflix_core::encoders::{extra, rigaya, x265};
use rustflix_core::ffmpeg::{
    apply_sdh_hi_cc_heuristics, build_audio_filter_chain, AudioFilterOptions,
};
use rustflix_core::models::encoders::{RigayaSettings, Vp9Settings, VvcSettings, X265Settings};
use rustflix_core::models::tracks::SubtitleTrack;
use rustflix_core::models::video::Video;
use rustflix_core::queue::{load_queue, AsyncQueueSaver};

fn sample_video() -> Video {
    let mut v = Video {
        source: PathBuf::from("input.mkv"),
        ..Default::default()
    };
    v.video_settings.output_path = Some(PathBuf::from("output.mkv"));
    v
}

#[test]
fn rigaya_emits_extended_flags() {
    let v = sample_video();
    let cfg = Config::default();
    let s = RigayaSettings {
        tune: "uhq".to_string(),
        profile: "main10".to_string(),
        tier: "high".to_string(),
        level: "5.1".to_string(),
        rc_mode: "qvbr".to_string(),
        qvbr_quality: Some(22.0),
        vbr_target: Some("12000".to_string()),
        aq: "both".to_string(),
        aq_strength: 4,
        multipass: "2pass-full".to_string(),
        mv_precision: "Q-pel".to_string(),
        lookahead: 24,
        b_ref_mode: "middle".to_string(),
        b_frames: Some(3),
        ref_frames: Some(4),
        device: 1,
        metrics: true,
        min_q: Some("16".to_string()),
        init_q: Some("20".to_string()),
        max_q: Some("32".to_string()),
        ..Default::default()
    };

    let cmds = rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap();
    let args = &cmds[0].args;
    for flag in [
        "--device",
        "--tune",
        "--profile",
        "--tier",
        "--level",
        "--qvbr",
        "--max-bitrate",
        "--qp-min",
        "--qp-init",
        "--qp-max",
        "--aq",
        "--aq-temporal",
        "--aq-strength",
        "--multipass",
        "--mv-precision",
        "--lookahead",
        "--bref-mode",
        "--bframes",
        "--ref",
        "--psnr",
        "--ssim",
        "--split-enc",
        "--output-buf",
    ] {
        assert!(args.iter().any(|a| a == flag), "missing flag {flag}: {args:?}");
    }

    // Default NVEncC HEVC emits P5, auto_forced split-enc, and 64MB output buffer
    let def_s = RigayaSettings::default();
    let def_cmds =
        rigaya::build_rigaya(&v, &def_s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap();
    let def_args = &def_cmds[0].args;
    let p_idx = def_args.iter().position(|a| a == "--preset").expect("missing --preset");
    assert_eq!(def_args[p_idx + 1], "P5");
    let se_idx = def_args.iter().position(|a| a == "--split-enc").expect("missing --split-enc");
    assert_eq!(def_args[se_idx + 1], "auto_forced");
    let ob_idx = def_args.iter().position(|a| a == "--output-buf").expect("missing --output-buf");
    assert_eq!(def_args[ob_idx + 1], "64");
    let ot_idx = def_args
        .iter()
        .position(|a| a == "--output-thread")
        .expect("missing --output-thread");
    assert_eq!(def_args[ot_idx + 1], "1");

    // Parallel chunks mode emits --parallel auto instead of --split-enc
    let par_s = RigayaSettings {
        split_mode: "parallel".to_string(),
        ..Default::default()
    };
    let par_cmds =
        rigaya::build_rigaya(&v, &par_s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap();
    let par_args = &par_cmds[0].args;
    let par_idx = par_args.iter().position(|a| a == "--parallel").expect("missing --parallel");
    assert_eq!(par_args[par_idx + 1], "auto");
    assert!(!par_args.iter().any(|a| a == "--split-enc"));

    // RTX VSR (NGX Driver) is skipped when output resolution is unchanged (e.g. 4K -> 4K)
    let ngx_s = RigayaSettings {
        vpp_resize_algo: "ngx-vsr".to_string(),
        vsr_quality: 3,
        ..Default::default()
    };
    let same_res_cmds =
        rigaya::build_rigaya(&v, &ngx_s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap();
    assert!(!same_res_cmds[0].args.iter().any(|a| a == "--vpp-resize"));

    // RTX VSR (NGX Driver) emits --vpp-resize algo=ngx-vsr,vsr-quality=... when resizing
    let mut v_up = sample_video();
    v_up.streams.video.push(serde_json::json!({
        "index": 0,
        "width": 1920,
        "height": 1080
    }));
    v_up.video_settings.resolution_method =
        rustflix_core::models::video::ResolutionMethod::Custom;
    v_up.video_settings.resolution_custom = Some("2560:1440".to_string());
    let ngx_cmds =
        rigaya::build_rigaya(&v_up, &ngx_s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap();
    let ngx_args = &ngx_cmds[0].args;
    let r_idx = ngx_args
        .iter()
        .position(|a| a == "--vpp-resize")
        .expect("missing --vpp-resize for ngx-vsr");
    assert_eq!(ngx_args[r_idx + 1], "algo=ngx-vsr,vsr-quality=3");

    // RTX VSR (NVVFX SDK) emits --vpp-resize algo=nvvfx-superres,superres-mode=...,superres-strength=... when resizing
    let nvvfx_s = RigayaSettings {
        vpp_resize_algo: "nvvfx-superres".to_string(),
        superres_mode: 1,
        superres_strength: 0.65,
        ..Default::default()
    };
    let nvvfx_cmds =
        rigaya::build_rigaya(&v_up, &nvvfx_s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap();
    let nvvfx_args = &nvvfx_cmds[0].args;
    let r2_idx = nvvfx_args
        .iter()
        .position(|a| a == "--vpp-resize")
        .expect("missing --vpp-resize for nvvfx-superres");
    assert_eq!(
        nvvfx_args[r2_idx + 1],
        "algo=nvvfx-superres,superres-mode=1,superres-strength=0.65"
    );
}

#[test]
fn x265_gop_and_vp9_vvc_extended_flags() {
    let v = sample_video();
    let cfg = Config::default();

    let x = X265Settings {
        gop: Some(240),
        ..Default::default()
    };
    let xcmds = x265::build(&v, &x, &cfg, false).unwrap();
    let xargs = &xcmds[0].args;
    let g_idx = xargs.iter().position(|a| a == "-g").expect("missing -g");
    assert_eq!(xargs[g_idx + 1], "240");

    let vp9 = Vp9Settings {
        tile_columns: 2,
        tile_rows: 1,
        auto_alt_ref: 1,
        lag_in_frames: 25,
        profile: 2,
        ..Default::default()
    };
    let vcmds = extra::build_vp9(&v, &vp9, &cfg, false).unwrap();
    let vargs = &vcmds[0].args;
    assert!(vargs.iter().any(|a| a == "-tile-columns"));
    assert!(vargs.iter().any(|a| a == "-tile-rows"));
    assert!(vargs.iter().any(|a| a == "-auto-alt-ref"));
    assert!(vargs.iter().any(|a| a == "-lag-in-frames"));
    assert!(vargs.iter().any(|a| a == "-profile:v"));

    let vvc = VvcSettings {
        level: "5.1".to_string(),
        period: 60,
        ifp: true,
        threads: 8,
        ..Default::default()
    };
    let vvcmds = extra::build_vvc(&v, &vvc, &cfg, false).unwrap();
    let vvargs = &vvcmds[0].args;
    assert!(vvargs.iter().any(|a| a == "-level"));
    assert!(vvargs.iter().any(|a| a == "-period"));
    assert!(vvargs.iter().any(|a| a == "-ifp"));
    assert!(vvargs.iter().any(|a| a == "-threads"));
}

#[test]
fn audio_filter_chain_builder() {
    let empty = AudioFilterOptions::default();
    assert!(empty.is_empty());
    assert_eq!(build_audio_filter_chain(&empty), None);

    let opts = AudioFilterOptions {
        volume_db: Some(3.5),
        loudnorm: true,
        dynaudnorm: true,
        custom_filter: Some("aresample=48000".to_string()),
    };
    let chain = build_audio_filter_chain(&opts).expect("expected filter chain");
    assert!(chain.contains("volume=3.50dB"));
    assert!(chain.contains("loudnorm=I=-16:TP=-1.5:LRA=11"));
    assert!(chain.contains("dynaudnorm"));
    assert!(chain.contains("aresample=48000"));
}

#[test]
fn subtitle_sdh_hi_cc_detection() {
    let mut sdh = SubtitleTrack {
        file_path: Some(PathBuf::from("movie.en.sdh.srt")),
        ..Default::default()
    };
    apply_sdh_hi_cc_heuristics(&mut sdh);
    assert_eq!(sdh.dispositions.get("hearing_impaired"), Some(&true));
    assert_eq!(sdh.title, "SDH");

    let mut cc = SubtitleTrack {
        title: "English CC".to_string(),
        ..Default::default()
    };
    apply_sdh_hi_cc_heuristics(&mut cc);
    assert_eq!(cc.dispositions.get("hearing_impaired"), Some(&true));
}

#[test]
fn async_queue_saver_flushes_on_shutdown() {
    let dir = std::env::temp_dir().join(format!("rustflix_aq_{}", uuid::Uuid::new_v4()));
    let qfile = dir.join("queue.yaml");
    {
        let mut saver = AsyncQueueSaver::spawn(qfile.clone(), None);
        saver.enqueue(vec![sample_video()]);
        saver.shutdown();
    }
    let (loaded, skipped) = load_queue(&qfile).expect("load_queue failed");
    assert_eq!(skipped, 0);
    assert_eq!(loaded.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rigaya_nvencc_vbr_quality_cqp_guards_and_uhq_bframes() {
    let v = sample_video();
    let cfg = Config::default();

    // 1. HEVC + uhq + Bitrate 0k + Quality 20 -> --vbr 0 --vbr-quality 20 (no 0k)
    let s = RigayaSettings {
        preset: "P7".to_string(),
        tune: "uhq".to_string(),
        rc_mode: "vbr".to_string(),
        bitrate: Some("0k".to_string()),
        qvbr_quality: Some(20.0),
        b_frames: None,
        ..Default::default()
    };
    let args = rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
        .args
        .clone();
    let vbr_idx = args.iter().position(|a| a == "--vbr").expect("missing --vbr");
    assert_eq!(args[vbr_idx + 1], "0");
    assert!(!args.iter().any(|a| a == "0k"), "must not emit 0k: {args:?}");
    let vq_idx = args
        .iter()
        .position(|a| a == "--vbr-quality")
        .expect("missing --vbr-quality");
    assert_eq!(args[vq_idx + 1], "20");
    assert!(
        !args.iter().any(|a| a == "--bframes"),
        "uhq with b_frames=None should omit --bframes: {args:?}"
    );

    // 2. HEVC + uhq + Bitrate 8000k + Quality 20 -> --vbr 8000k --vbr-quality 20, b_frames=2 clamped to 4
    let s_cap = RigayaSettings {
        bitrate: Some("8000k".to_string()),
        b_frames: Some(2),
        ..s.clone()
    };
    let args_cap =
        rigaya::build_rigaya(&v, &s_cap, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    let vbr_idx = args_cap
        .iter()
        .position(|a| a == "--vbr")
        .expect("missing --vbr");
    assert_eq!(args_cap[vbr_idx + 1], "8000k");
    let vq_idx = args_cap
        .iter()
        .position(|a| a == "--vbr-quality")
        .expect("missing --vbr-quality");
    assert_eq!(args_cap[vq_idx + 1], "20");
    let bf_idx = args_cap
        .iter()
        .position(|a| a == "--bframes")
        .expect("missing --bframes");
    assert_eq!(args_cap[bf_idx + 1], "4");

    // 3. CQP mode never emits --vbr-quality, --qvbr, --tune uhq, --multipass, --lookahead, --aq
    let s_cqp = RigayaSettings {
        rc_mode: "cqp".to_string(),
        bitrate: None,
        qvbr_quality: Some(20.0),
        tune: "uhq".to_string(),
        aq: "both".to_string(),
        aq_strength: 5,
        multipass: "2pass-full".to_string(),
        lookahead: 32,
        ..Default::default()
    };
    let args_cqp =
        rigaya::build_rigaya(&v, &s_cqp, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    assert!(args_cqp.iter().any(|a| a == "--cqp"));
    for forbidden in [
        "--vbr-quality",
        "--qvbr",
        "--multipass",
        "--lookahead",
        "--aq",
        "--aq-temporal",
        "--aq-strength",
        "uhq",
    ] {
        assert!(
            !args_cqp.iter().any(|a| a == forbidden),
            "CQP must not emit {forbidden}: {args_cqp:?}"
        );
    }
}

#[test]
fn rigaya_hdr10_static_metadata_and_hdr10_plus() {
    let mut v = sample_video();
    v.streams.video.push(serde_json::json!({
        "index": 0,
        "width": 3840,
        "height": 2160,
        "color_primaries": "bt2020",
        "color_transfer": "smpte2084",
        "color_space": "bt2020nc"
    }));
    let cfg = Config::default();
    let s = RigayaSettings::default();

    let args = rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
        .args
        .clone();
    let md_idx = args
        .iter()
        .position(|a| a == "--master-display")
        .expect("missing --master-display");
    assert_eq!(args[md_idx + 1], "copy");
    let cll_idx = args
        .iter()
        .position(|a| a == "--max-cll")
        .expect("missing --max-cll");
    assert_eq!(args[cll_idx + 1], "copy");
    assert!(!args.iter().any(|a| a == "--dhdr10-info"));

    // With HDR10+ present
    v.hdr10_plus.push(0);
    let args_plus =
        rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    let dp_idx = args_plus
        .iter()
        .position(|a| a == "--dhdr10-info")
        .expect("missing --dhdr10-info");
    assert_eq!(args_plus[dp_idx + 1], "copy");

    // With remove_hdr = true, omit HDR metadata flags
    v.video_settings.remove_hdr = true;
    let args_sdr =
        rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    assert!(!args_sdr.iter().any(|a| a == "--master-display"));
    assert!(!args_sdr.iter().any(|a| a == "--max-cll"));
    assert!(!args_sdr.iter().any(|a| a == "--dhdr10-info"));
}

#[test]
fn rigaya_mp4_sub_copy_filters_incompatible_codecs() {
    let make_sub = |idx: usize, codec: &str| SubtitleTrack {
        index: idx,
        enabled: true,
        raw_info: Some(serde_json::json!({ "codec_name": codec })),
        ..Default::default()
    };

    let mut v = sample_video();
    v.subtitle_tracks = vec![
        make_sub(2, "subrip"),
        make_sub(3, "hdmv_pgs_subtitle"),
        make_sub(4, "mov_text"),
    ];
    let cfg = Config::default();
    let s = RigayaSettings::default();

    // MKV keeps all 3 tracks (1,2,3)
    v.video_settings.output_path = Some(PathBuf::from("output.mkv"));
    let mkv_args =
        rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    let sub_idx = mkv_args
        .iter()
        .position(|a| a == "--sub-copy")
        .expect("missing --sub-copy for mkv");
    assert_eq!(mkv_args[sub_idx + 1], "1,2,3");

    // MP4 keeps only mov_text (original 1-based index 3)
    v.video_settings.output_path = Some(PathBuf::from("output.mp4"));
    let mp4_args =
        rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    let sub_idx = mp4_args
        .iter()
        .position(|a| a == "--sub-copy")
        .expect("missing --sub-copy for mov_text in mp4");
    assert_eq!(mp4_args[sub_idx + 1], "3");

    // MP4 with only SRT/PGS/ASS omits --sub-copy entirely
    v.subtitle_tracks = vec![
        make_sub(2, "subrip"),
        make_sub(3, "ass"),
        make_sub(4, "hdmv_pgs_subtitle"),
    ];
    let mp4_none_args =
        rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
            .args
            .clone();
    assert!(
        !mp4_none_args.iter().any(|a| a == "--sub-copy"),
        "mp4 should omit --sub-copy when no compatible tracks exist: {mp4_none_args:?}"
    );
}

#[test]
fn rigaya_rtx_vsr_downscale_falls_back_to_spline36() {
    let mut v = sample_video();
    v.streams.video.push(serde_json::json!({
        "index": 0,
        "width": 3840,
        "height": 2160
    }));
    v.video_settings.resolution_method = rustflix_core::models::video::ResolutionMethod::Height;
    v.video_settings.resolution_custom = Some("1440".to_string());
    let cfg = Config::default();

    for algo in ["ngx-vsr", "nvvfx-superres"] {
        let s = RigayaSettings {
            vpp_resize_algo: algo.to_string(),
            ..Default::default()
        };
        let args =
            rigaya::build_rigaya(&v, &s, &cfg, rigaya::RigayaFamily::NVEncC, "hevc").unwrap()[0]
                .args
                .clone();
        let r_idx = args
            .iter()
            .position(|a| a == "--vpp-resize")
            .expect("missing --vpp-resize");
        assert_eq!(args[r_idx + 1], "algo=spline36", "algo={algo}");
    }
}
