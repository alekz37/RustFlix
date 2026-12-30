# RustFlix vs FastFlix v6.3.3 — Feature Parity & Performance Engineering

> **Reference baseline**: `FastFlix` (v6.3.3, Python/PySide6 — strictly read-only)  
> **Target codebase**: `RustFlix` (Rust / egui native desktop app)  
> **Last updated**: 2026-12-28

---

## 1. Feature Parity Matrix (FastFlix v6.3.3 vs RustFlix)

### Legend
- **Parity** — Already implemented in RustFlix matching FastFlix.
- **Closing (this session)** — Gap identified in FastFlix vs RustFlix and actively being implemented/fixed in this session.
- **Ahead** — RustFlix exceeds FastFlix v6.3.3.
- **OS / Optional** — Platform-specific or optional external dependency.

### 1.1 Encoders (30 / 30 Descriptors)

FastFlix v6.3.3 ships 30 encoder modules under `fastflix/encoders/`. RustFlix defines all 30 matching `EncoderDescriptor` entries in `crates/rustflix-core/src/encoders/mod.rs`:

| Category | FastFlix v6.3.3 | RustFlix | Status | Notes |
| --- | --- | --- | --- | --- |
| Software HEVC | `hevc_x265` | `HEVC (x265)` | Closing (this session) | Fixing 2-pass Windows `-f mp4 NUL` → `-f null NUL` and matching `strong-intra-smoothing` syntax. |
| Software AVC | `avc_x264` | `AVC (x264)` | Closing (this session) | Fixing 2-pass Windows `-f mp4 NUL` → `-f null NUL`. |
| Software AV1 | `av1_aom`, `rav1e`, `svt_av1`, `svt_av1_avif` | `AV1 (AOM)`, `AV1 (rav1e)`, `AV1 (SVT AV1)`, `AVIF (SVT AV1)` | Parity | All 4 descriptors and builders present. |
| Software Other | `vp9`, `vvc`, `webp` | `VP9`, `VVC`, `WebP` | Parity | All 3 descriptors and builders present. |
| GIF / Piped | `gif`, `gifski` | `GIF`, `GIF (gifski)` | Closing (this session) | `build_gif` gains full filter support (trim/crop/scale/rotate/flip/speed/custom_filters); `build_gifski` adds native `CommandSpec.pipe_to` piping matching FastFlix `gifski/command_builder.py`. |
| Stream Edit | `copy`, `modify` | `Copy`, `Modify` | Closing (this session) | `copy` skips `-pix_fmt`; `modify` adds `add_audio_track` / `add_subtitle_track` fields and GUI file pickers matching FastFlix `modify/command_builder.py`. |
| FFmpeg NVENC | `ffmpeg_hevc_nvenc`, `ffmpeg_av1_nvenc` | `HEVC (NVENC)`, `AV1 (NVENC)` | Ahead (this session) | True full-VRAM CUDA pipeline + auto Dual NVENC (`-split_encode_mode auto`), default preset `p5`, auto `main10` profile for 10-bit, `-bf 0` when `weighted_pred` is enabled. |
| Rigaya NVEncC | `nvencc_hevc`, `nvencc_avc`, `nvencc_av1` | `HEVC (NVEncC)`, `AVC (NVEncC)`, `AV1 (NVEncC)` | Closing (this session) | Full FastFlix flag parity (`--seek/--seekto`, `--output-res`, `--vpp-transform`, `--vpp-yadif`, color tags, `--dhdr10-info copy`, `--dolby-vision-rpu copy`, `--chapter-copy`, per-track audio/sub mapping, `--split-enc auto`) + `ToolId::NVEncC` preflight & installer. |
| Rigaya QSVEncC | `qsvencc_hevc`, `qsvencc_avc`, `qsvencc_av1` | `HEVC (QSVEncC)`, `AVC (QSVEncC)`, `AV1 (QSVEncC)` | Closing (this session) | Full FastFlix flag parity + `ToolId::QSVEncC` preflight & installer. |
| Rigaya VCEEncC | `vceencc_hevc`, `vceencc_avc`, `vceencc_av1` | `HEVC (VCEEncC)`, `AVC (VCEEncC)`, `AV1 (VCEEncC)` | Closing (this session) | Full FastFlix flag parity + `ToolId::VCEEncC` preflight & installer. |
| Linux VAAPI | `vaapi_h264`, `vaapi_hevc`, `vaapi_mpeg2`, `vaapi_vp9` | `VAAPI H264`, `VAAPI HEVC`, `VAAPI MPEG2`, `VAAPI VP9` | OS / Optional | Implemented; `-pix_fmt` suppressed for VAAPI hwframes. Hardware runtime test is Linux-only. |
| macOS VideoToolbox | `h264_videotoolbox`, `hevc_videotoolbox` | `H264 (Video Toolbox)`, `HEVC (Video Toolbox)` | OS / Optional | Implemented; hardware runtime test is macOS-only. |

### 1.2 Core Pipeline, Tracks, Metadata & Post-Encode

| Feature | FastFlix v6.3.3 | RustFlix | Status | Notes |
| --- | --- | --- | --- | --- |
| Audio/Subtitle/Data stream mapping | Contiguous output indexes | `ffmpeg/audio.rs`, `ffmpeg/subtitles.rs`, `ffmpeg/helpers.rs` | Closing (this session) | Fixed stale `track.outdex` bug when earlier tracks are disabled, burned-in, or MP4-incompatible bitmap subs; `data_tracks` starts after actual mapped counts. |
| Trim `-to` handling | Skips redundant full-duration `-to` | `ffmpeg/helpers.rs` | Closing (this session) | Only emits `-to` when `end_time > 0.0` and meaningfully shorter than `video.duration` (`> 0.05s`). |
| Auto-crop & deinterlace detection | `cropdetect`, `idet` | `probe.rs` (`run_auto_crop_fast`, `detect_interlaced`) | Parity | Fast seek sampling and `idet` detection present. |
| HDR10+ extraction | `hdr10plus_tool` UI + CLI | `probe.rs` (`extract_hdr10plus_metadata`) + x265 panel button | Closing (this session) | Adds core helper and GUI Extract button when `hdr10_plus` is detected. |
| PGS OCR → SRT | Tesseract OCR option | `probe.rs` (`ocr_pgs_subtitle`) + subtitle panel button | Closing (this session) | Adds core helper, `tesseract_path` auto-discovery, and GUI OCR button. |
| Cover extraction & preview | Automatic cover extract + cover tab | `app.rs`, `tracks_panel.rs` | Closing (this session) | Auto-extracts cover on load (unless `disable_cover_extraction`) and renders cover thumbnails in `show_cover_panel`. |
| Filter-aware live preview | Preview reflects active filters | `probe.rs` (`render_preview_rgba_filtered`) + `app.rs` | Closing (this session) | Preview reflects active crop/rotate/flip/scale/etc. filters in memory via PPM P6. |
| History & thumbnails | History window with thumbnails & failed runs | `post_encode.rs` | Closing (this session) | Generates `.jpg` thumbnails under `data_dir/history_thumbs/` and adds `record_failed_encode()`. |
| After-done actions | Shutdown / Restart / Hibernate + sound | `platform.rs` (`SystemPowerAction`, `execute_power_action`, `play_completion_sound`) + `app.rs` | Closing (this session) | Adds 15-second cancellable countdown modal, completion sound, and notification. |
| Concatenation | Concat dialog & `get_all_concat_items` | `dialogs/concat.rs`, `probe.rs` | Parity | Present and verified in headless GUI tests. |
| External tool management | FFmpeg (stable/latest), hdr10plus_tool, Rigaya, 7z | `tools.rs` (`ToolId` + GitHub Releases installer) | Closing (this session) | Expands `ToolId` to all 7 tools (`NVEncC`, `QSVEncC`, `VCEEncC`, `Gifski`), respects `FfmpegChannel::Stable` vs `Latest`, handles `.7z` extraction errors clearly. |
| Startup update check | Async check on startup | `bg_tasks.rs`, `app.rs` | Closing (this session) | Triggered asynchronously when `config.check_updates_on_startup` is true. |

### 1.3 Queue, Profiles, Logging & UI/UX

| Feature | FastFlix v6.3.3 | RustFlix | Status | Notes |
| --- | --- | --- | --- | --- |
| Full Profile application | Applies all profile fields | `app.rs` (`ApplyProfile`) | Closing (this session) | Applies encoder, encoder_settings, output_type, auto_crop, fast_seek, rotate, flips, copy_chapters, remove_metadata, remove_hdr, resolution, advanced_options, audio/subtitle profiles, data_passthrough. |
| Batch output directory | Honored on Enqueue All | `app.rs` (`MultipleFilesAction::EnqueueAll`) | Closing (this session) | Honors `self.batch_output_dir` when enqueueing multiple files. |
| Tab gating by encoder | Disables unsupported tabs | `top_workspace.rs` / `app.rs` | Closing (this session) | Uses `EncoderDescriptor.enable_*` flags to disable/dim Audio/Subtitles/Data/Cover tabs. |
| Missing-tool pre-flight | Clear error before encode | `encoders::validate_encode_request_with_config`, `FerrumError::MissingTool`, dropdown suffix | Closing (this session) | Shows `(not installed)` in encoder dropdown, blocks launch cleanly with link to Tools Manager. |
| Bulletproof log & `\r` progress parsing | Handles progress & non-UTF-8 | `runner.rs` (`read_lossy_lines`) + Rigaya progress parser | Closing (this session) | Reads raw bytes, splits on `\r` & `\n`, uses `from_utf8_lossy`, flushes log file, logs `[CMD]`/`[LOG]`/`[ERROR]` always, preserves Pass 1 logs when Pass 2 starts. |
| Error banner & visibility | Modal + status panel | `status_and_queue.rs`, `app.rs` | Closing (this session) | Prominent red error banner with Copy Error, Open Logs Folder, and Install Missing Tool action; colorized log lines; inline queue row errors. |
| Parallel encoding queue | Single active worker | `runner.rs` (`active_jobs: Vec<ActiveJob>`, `SetConcurrency(1..=4)`) | Ahead (this session) | True concurrent queue execution (1..=4 workers) with per-job `CancelJob` / `PauseJob` / `ResumeJob`. |
| Settings & GPU badge UI | Qt badges | `ui_helpers.rs` (`pill_badge`), `dialogs/settings.rs` | Closing (this session) | Single-line atomic `pill_badge` preventing `"CUDA / NVDEC: Yes"` wrap overlap, GPU + `Dual NVENC` badge, concurrency slider, completion sound checkbox. |

---

## 2. Deep Performance Engineering Analysis

### 2.1 CUDA Full-VRAM Pipeline (`-hwaccel cuda -hwaccel_output_format cuda`)

**What FastFlix v6.3.3 did**: Passed only `-hwaccel auto` to `hevc_nvenc`/`av1_nvenc`. Even for simple scaling or deinterlacing, FFmpeg downloaded decoded frames from GPU VRAM to system RAM, ran CPU filters (`scale`, `yadif`, `bwdif`, `transpose`), converted pixel format on CPU via `-pix_fmt`, and re-uploaded frames back to VRAM for NVENC.

**Bug reproduced on FFmpeg 9.1**: When `-hwaccel cuda -hwaccel_output_format cuda` is enabled, frames live in CUDA hardware surfaces (`AV_PIX_FMT_CUDA`). Unconditionally emitting `-pix_fmt p010le` in `helpers.rs` caused FFmpeg to fail immediately with `Function not implemented`.

**RustFlix architecture**:
1. **Strict eligibility check (`can_use_cuda_pipeline`)**:
   - NVDEC-compatible input codecs only: `h264` (8-bit only, excluding Hi10P 10-bit), `hevc` (8/10-bit), `av1` (8/10-bit), `vp9` (8/10-bit), `vp8`, `mpeg2video`, `mpeg4`, `vc1`.
   - Square pixels (`SAR` is `1:1`, `1/1`, or empty).
   - Active filters are GPU-capable only: scaling (`scale_cuda`), deinterlace (`yadif_cuda` / `bwdif_cuda`), rotation 90/180/270 (`transpose_cuda`). Any CPU-only filter (crop, flip, HDR tonemapping, reverse, speed, burn-in subtitles, denoise, deblock, eq/color, lut3d, custom filters) cleanly falls back to the CPU filter path without breaking compatibility.
2. **Full-VRAM command emission**:
   - `start_extra = ["-hwaccel", "cuda", "-hwaccel_output_format", "cuda", "-extra_hw_frames", "8"]`
   - `FilterParams.cuda_pipeline = true` emits `yadif_cuda` / `bwdif_cuda`, `transpose_cuda`, and `scale_cuda=w=...:h=...:interp_algo=lanczos:format=<nv12|p010le>` (or `scale_cuda=format=<nv12|p010le>` for pure bit-depth conversion in VRAM).
   - `helpers.rs` **omits `-pix_fmt`** whenever `cuda_pipeline == true`, `encoder == "copy"`, or `vaapi == true`.

**Why this matters**: Zero PCIe round-trips for decode → deinterlace → rotate → scale → bit-depth conversion → encode. Huge FPS uplift and dramatically lower CPU usage on 1080p/4K encodes, measured directly by `scripts/full_app_test.ps1`.

### 2.2 Automatic Dual NVENC (`auto_forced` / `forced` & `--parallel auto`)

- Modern NVIDIA GPUs with Dual NVENC hardware engines (e.g., Ada Lovelace / Blackwell high-end desktop & workstation GPUs detected by `gpu_detect::is_dual_nvenc_gpu`) can split a single frame across both NVENC engines in parallel.
- **`auto` trap fixed**: On RTX 4080 SUPER with `--preset quality` (P6) and `tune=hq` at 24fps 4K, NVIDIA's `auto` mode disables split-frame encoding, leaving NVENC #2 idle (`VE 50%`).
- **RustFlix defaults**:
  - **FFmpeg NVENC** (`hevc_nvenc` / `av1_nvenc`): emits `-split_encode_mode forced` when `config.prefer_cuda_pipeline == Some(true)` and `split_encode_mode == "default"`; `hw_accel` defaults to `true`.
  - **Rigaya NVEncC**: defaults to `--preset P5`, `--split-enc auto_forced`, and `--output-buf 64` (prevents HDD flush stalls on 4K streams). Users can also choose `--parallel auto` (chunked dual-engine encoding, including H.264/AVC), `--split-enc auto`, or `Off` from the GUI.
  - **`idet` interlace detection fix**: `parse_idet_output` now prefers `Multi frame detection` (requiring `tff + bff >= 5` and `> prog`) over noisy `Single frame detection`, preventing false-positive `--vpp-yadif` + 16-bit colorspace round-trips on 4K progressive masters.
- User-selected explicit modes are always respected.

### 2.3 Parallel Queue Workers (`max_concurrent_jobs`)

- FastFlix executes queue jobs strictly one at a time.
- RustFlix upgrades `EncodingWorker` from `active: Option<ActiveJob>` to `active_jobs: Vec<ActiveJob>` with configurable concurrency `1..=4` (`Config.max_concurrent_jobs`, `WorkerCommand::SetConcurrency(usize)`).
- Supports per-job control (`CancelJob(uuid)`, `PauseJob(uuid)`, `ResumeJob(uuid)`) while preserving global `Cancel`/`Pause`/`Resume` compatibility.
- Especially effective for CPU-bound encoders or I/O-bound remuxes/copies and multi-NVENC-session GPUs.

### 2.4 Single-Pass HDR Probing & Parallel GPU Detection

- **Before**: `probe_video()` ran two separate `ffprobe` processes (`parse_hdr_details_frames` and `detect_hdr10_plus_ffprobe`) even on ordinary 8-bit SDR files, and `detect_environment()` ran probes serially.
- **After**:
  - `parse_hdr_details_frames` and `detect_hdr10_plus_ffprobe` are merged into **one** `ffprobe -show_frames -read_intervals %+#1` invocation.
  - Skipped entirely for 8-bit SDR sources (`bit_depth <= 8 && primaries != bt2020`), cutting video-load latency significantly.
  - `gpu_detect::detect_gpus()` runs in parallel inside `detect_environment()`'s thread scope alongside FFmpeg/FFprobe probing and a fast CUDA runtime check.

### 2.5 Zero-Disk In-Memory PPM P6 Preview

- Preview frames (`render_thumbnail_rgba` and `render_preview_rgba_filtered`) stream raw PPM P6 bytes directly from FFmpeg stdout into memory and convert to RGBA buffers without writing/reading temporary PNG/JPEG files on disk.
- Eliminates temp-file I/O latency when scrubbing timestamps or adjusting crop/filters.

### 2.6 UI 60fps `dirty = true` Frame-Loop Fix

- **Root cause**: In `crates/rustflix-gui/src/panels/top_workspace.rs`, an unconditional `if custom_enabled { dirty = true; }` flagged the entire workspace state dirty on every rendered frame (60Hz) whenever custom resolution was enabled, causing continuous unnecessary command rebuilds and allocations.
- **Fix**: Changed to `if resp.changed() { dirty = true; }`, restricting state invalidation strictly to actual user input changes. Verified by a regression test in `crates/rustflix-gui/src/gui_tests.rs`.

### 2.7 Verified Benchmark & Test Gate

Run the full verification and benchmark suite via:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/full_app_test.ps1
```

Stages:
1. `cargo clippy --workspace --all-targets`
2. `cargo test --workspace` (unit tests + `real_ffmpeg_e2e.rs` + `gui_tests.rs`)
3. Real 1080p performance benchmark: CPU decode/scale → NVENC vs Full-VRAM CUDA NVDEC + `scale_cuda` + Dual NVENC (reports real FPS & speedup factor)
4. `cargo build --release` → `target/release/RustFlix.exe`
