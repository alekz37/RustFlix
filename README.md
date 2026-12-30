# RustFlix

Native Rust reimplementation (fork) of [FastFlix](https://github.com/cdgriffith/FastFlix) for **H.264**, **HEVC**, and **AV1** video encoding with FFmpeg — built with `egui`/`eframe`, **no Tauri and no WebView2**.

> **Note:** This repository is forked from `cdgriffith/FastFlix` (v6.3.3, Python/PySide6) and replaces the default branch with the native Rust implementation. Upstream credit and MIT copyright notice are preserved below.

## Highlights

- **Native Desktop App (`egui`/`eframe`)** — Single ~14 MB executable on Windows, zero WebView2/Electron overhead.
- **30 Encoder Descriptors** — x264, x265, SVT-AV1, AOM AV1, rav1e, SVT-AV1 AVIF, VP9, VVC, WebP, GIF, gifski, Copy, Modify, FFmpeg NVENC (HEVC/AV1), Rigaya (NVEncC/QSVEncC/VCEEncC), VAAPI (Linux), and VideoToolbox (macOS).
- **Full-VRAM CUDA Pipeline** — Keeps compatible decode → deinterlace (`yadif_cuda`/`bwdif_cuda`) → rotate (`transpose_cuda`) → scale (`scale_cuda`) → encode inside VRAM with automatic Dual NVENC support.
- **Parallel Queue** — Concurrent job execution (`1..=4` workers) with per-job pause/resume/cancel and atomic queue persistence.
- **Single-Pass Probing & In-Memory Preview** — Merged HDR/HDR10+ ffprobe pass and zero-disk PPM P6 live preview streaming.
- **Windows Packaging** — Portable ZIP + Inno Setup installer scripts under `installer/` and `scripts/build_installer.ps1`.

See [docs/FASTFLIX_PARITY_AND_PERF.md](docs/FASTFLIX_PARITY_AND_PERF.md) for the full feature parity matrix and performance architecture notes.

## Performance Gains vs FastFlix v6.3.3

RustFlix optimizes the **video generation pipeline** itself — not just the GUI — to eliminate bottlenecks present in FastFlix v6.3.3:

| Area | FastFlix v6.3.3 (Python/PySide6) | RustFlix (Rust/egui) | Impact during encoding |
| --- | --- | --- | --- |
| **NVENC decode & filters** | `-hwaccel auto` downloads frames from VRAM to system RAM for CPU `scale`/`yadif`/`bwdif`/`transpose` and `-pix_fmt`, then re-uploads to VRAM | Full-VRAM CUDA pipeline (`-hwaccel cuda -hwaccel_output_format cuda -extra_hw_frames 8` + `yadif_cuda` / `bwdif_cuda` / `transpose_cuda` / `scale_cuda`, omitting `-pix_fmt` on CUDA frames) | Zero PCIe round-trips for eligible 1080p/4K encodes; higher FPS and much lower CPU usage |
| **Dual NVENC hardware** | Standard `auto` mode can leave the 2nd NVENC engine idle on dual-engine GPUs (e.g., 4K `p6`/`hq` at 24fps) | Automatic Dual NVENC (`-split_encode_mode forced` on FFmpeg NVENC, `--split-enc auto_forced` + `--output-buf 64` on Rigaya NVEncC, optional `--parallel auto`) | Better utilization of both NVENC engines and fewer HDD/SSD flush stalls on 4K streams |
| **Interlace detection (`idet`)** | Noisy single-frame counts can trigger unnecessary deinterlacing | Prefers `Multi frame detection` (`tff + bff >= 5` and `> prog`) | Avoids false-positive `--vpp-yadif` passes and 16-bit colorspace round-trips on progressive 4K masters |
| **Queue throughput** | Single active job at a time | Parallel queue worker (`1..=4` concurrent jobs, per-job pause/resume/cancel) | Higher batch throughput for CPU-bound encodes, remux/copy jobs, and multi-session GPUs |
| **Pre-encode probing** | Separate `ffprobe` passes for HDR details and HDR10+ even on SDR files; serial env detection | Single merged `ffprobe` HDR/HDR10+ pass (skipped for 8-bit SDR) + parallel GPU/FFmpeg detection | Faster video load and queue startup |
| **Live preview & UI loop** | Disk-based temp images for preview | Zero-disk in-memory PPM P6 streaming and event-driven UI dirty tracking | Lower I/O and CPU overhead while preparing encodes |

> **CPU-only / incompatible filters:** When a source or active filter is not GPU-compatible (e.g., Hi10P H.264, crop, flip, HDR tonemapping, burn-in subtitles, or custom CPU filters), RustFlix automatically falls back to the CPU filter path to preserve quality and compatibility.

## Measured Benchmarks (Video Encoding)

Real benchmarks comparing a **FastFlix-style CPU decode/scale → `hevc_nvenc`** command against **RustFlix's full-VRAM CUDA NVDEC + `scale_cuda` + Dual NVENC (`-split_encode_mode forced`)** pipeline:

> **Test setup:** NVIDIA GeForce RTX 4080 SUPER (driver `621.47`) • FFmpeg `9.1-full_build` (`gyan.dev`) • synthetic H.264 `testsrc2` input → HEVC 10-bit (`-preset p5 -cq 24`, `-f null NUL`).

| Workload | CPU decode/scale → NVENC | RustFlix Full-VRAM CUDA + Dual NVENC | Speedup |
| --- | --- | --- | --- |
| **4K60 → 4K60** (1200 frames, 20s) | 12.02s (**99.9 fps**) | **6.87s (174.6 fps)** | **1.75× faster (+75%)** |
| **1080p60 → 720p60** (1800 frames, 30s, Lanczos) | 3.15s (**571.5 fps**) | **2.31s (778.0 fps)** | **1.36× faster (+36%)** |
| **4K60 → 1080p60** (1200 frames, 20s, Lanczos) | 5.37s (**223.6 fps**) | 5.75s (**208.6 fps**) | 0.93× (GPU scaler-bound on synthetic input) |

Additional concrete numbers:
- **Executable size:** `13.11 MB` single native Windows binary (`RustFlix.exe`, zero Python runtime, zero WebView2).
- **Parallel encoding queue:** `1` to **`4`** concurrent jobs (vs `1` at a time in FastFlix).
- **Pre-encode HDR probe:** **1** merged `ffprobe` call (vs **2** separate calls in FastFlix, **0** for 8-bit SDR sources).

You can reproduce the 1080p60 benchmark on your own hardware with:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/full_app_test.ps1
```

## Requirements

- **FFmpeg & FFprobe** (can be installed or configured via the in-app Tools Manager)
- **Optional external tools**: Rigaya (`NVEncC`, `QSVEncC`, `VCEEncC`), `hdr10plus_tool`, `gifski`, and Tesseract OCR (for PGS subtitle OCR)
- **GPU (optional)**: NVIDIA GPU with updated drivers for NVENC / CUDA full-VRAM pipeline

## Workspace Layout

- `crates/rustflix-core` — Pure Rust encoding core: configuration, FFprobe parsing, HDR10/HDR10+ metadata, filtergraph generation, audio/subtitle/attachment builders, encoder command builders, naming templates, atomic queue persistence, process runner, and post-encode validation.
- `crates/rustflix-gui` — Native desktop GUI using `egui`/`eframe` (`glow` backend).
- `installer/` — Inno Setup installer definition (`RustFlix.iss`).
- `scripts/` — Windows packaging (`build_installer.ps1`) and verification/benchmark (`full_app_test.ps1`) scripts.

## Build & Test

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

On Windows, package a portable ZIP and installer with:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build_installer.ps1
```

## Attribution & License

Licensed under the [MIT License](LICENSE).

Based on and inspired by [FastFlix](https://github.com/cdgriffith/FastFlix) — Copyright (c) 2019-2025 Chris Griffith (MIT License)
