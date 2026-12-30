use std::path::Path;

use crate::models::tracks::{SubtitleKind, SubtitleTrack};

pub const MP4_SUBTITLE_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov"];
pub const MATROSKA_EXTENSIONS: &[&str] = &["mkv", "mka", "mks", "mk3d", "webm"];

#[derive(Debug, Clone, Default)]
pub struct SubtitleBuildResult {
    pub args: Vec<String>,
    pub burn_in_track: Option<usize>,
    pub burn_in_type: Option<SubtitleKind>,
}

/// Build FFmpeg CLI arguments for subtitle tracks, handling burn-in and MP4/MKV container quirks.
/// Infers the starting output stream index from the first track's `outdex` (or `1` if none).
pub fn build_subtitle(
    subtitle_tracks: &[SubtitleTrack],
    subtitle_file_index: usize,
    output_path: Option<&Path>,
) -> SubtitleBuildResult {
    let first_sub_outdex = subtitle_tracks
        .iter()
        .map(|t| t.outdex)
        .min()
        .unwrap_or(1);
    build_subtitle_with_outdex(subtitle_tracks, subtitle_file_index, output_path, first_sub_outdex)
}

/// Build FFmpeg CLI arguments for subtitle tracks using an explicit contiguous starting `first_sub_outdex`.
pub fn build_subtitle_with_outdex(
    subtitle_tracks: &[SubtitleTrack],
    subtitle_file_index: usize,
    output_path: Option<&Path>,
    first_sub_outdex: usize,
) -> SubtitleBuildResult {
    let mut result = SubtitleBuildResult::default();
    let mut subs_enabled = false;

    let ext = output_path
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase());
    let is_mp4 = ext
        .as_deref()
        .map(|e| MP4_SUBTITLE_EXTENSIONS.contains(&e))
        .unwrap_or(false);
    let is_matroska = ext
        .as_deref()
        .map(|e| MATROSKA_EXTENSIONS.contains(&e))
        .unwrap_or(true);

    let mut next_outdex = first_sub_outdex;

    for track in subtitle_tracks {
        if !track.enabled {
            continue;
        }
        if track.burn_in {
            result.burn_in_track = Some(track.index);
            result.burn_in_type = Some(track.subtitle_type);
            continue;
        }
        if is_mp4 && track.subtitle_type.is_bitmap() {
            tracing::warn!(
                "Skipping bitmap subtitle track {}, not supported in MP4/MOV containers",
                track.index
            );
            continue;
        }

        let outdex = next_outdex;
        next_outdex += 1;
        let codec = if is_mp4 { "mov_text" } else { "copy" };
        let file_idx = if track.file_index > 0 {
            track.file_index
        } else {
            subtitle_file_index
        };

        result.args.push("-map".to_string());
        result.args.push(format!("{file_idx}:{}", track.index));
        result.args.push(format!("-c:{outdex}"));
        result.args.push(codec.to_string());

        let active_disps: Vec<&str> = track
            .dispositions
            .iter()
            .filter_map(|(k, v)| {
                if *v {
                    if k == "default" || k == "forced" {
                        subs_enabled = true;
                    }
                    Some(k.as_str())
                } else {
                    None
                }
            })
            .collect();
        result.args.push(format!("-disposition:{outdex}"));
        if active_disps.is_empty() {
            result.args.push("0".to_string());
        } else {
            result.args.push(active_disps.join("+"));
        }

        result.args.push(format!("-metadata:s:{outdex}"));
        result.args.push(format!("language={}", track.language));
        if !track.title.is_empty() {
            result.args.push(format!("-metadata:s:{outdex}"));
            result.args.push(format!("title={}", track.title));
            result.args.push(format!("-metadata:s:{outdex}"));
            result.args.push(format!("handler={}", track.title));
        } else {
            result.args.push(format!("-metadata:s:{outdex}"));
            result.args.push("title=".to_string());
            result.args.push(format!("-metadata:s:{outdex}"));
            result.args.push("handler=".to_string());
        }
    }

    if !subs_enabled && is_matroska {
        result.args.push("-default_mode".to_string());
        result.args.push("infer_no_subs".to_string());
    }

    result
}

/// Detect SDH, HI (hearing impaired), or CC hints from a subtitle's filename or title,
/// mirroring FastFlix's `subtitle_panel.py` mapping rules.
pub fn apply_sdh_hi_cc_heuristics(track: &mut SubtitleTrack) {
    let mut haystacks = Vec::new();
    if !track.title.trim().is_empty() {
        haystacks.push(track.title.to_lowercase());
    }
    if let Some(ref fp) = track.file_path {
        if let Some(stem) = fp.file_stem().and_then(|s| s.to_str()) {
            haystacks.push(stem.to_lowercase());
        }
    }

    for text in haystacks {
        for token in text.split(|c: char| !c.is_alphanumeric()) {
            match token {
                "sdh" => {
                    track.dispositions.insert("hearing_impaired".to_string(), true);
                    if track.title.trim().is_empty() {
                        track.title = "SDH".to_string();
                    }
                    return;
                }
                "hi" => {
                    track.dispositions.insert("hearing_impaired".to_string(), true);
                    if track.title.trim().is_empty() {
                        track.title = "SDH".to_string();
                    }
                    return;
                }
                "cc" => {
                    track.dispositions.insert("hearing_impaired".to_string(), true);
                    if track.title.trim().is_empty() {
                        track.title = "CC".to_string();
                    }
                    return;
                }
                _ => {}
            }
        }
    }
}
