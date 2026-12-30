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

See [docs/FASTFLIX_PARITY_AND_PERF.md](docs/FASTFLIX_PARITY_AND_PERF.md) for the feature parity matrix and performance architecture notes.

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

Based on and inspired by [FastFlix](https://github.com/cdgriffith/FastFlix) — Copyright (c) 2019-2025 Chris Griffith (MIT License).
