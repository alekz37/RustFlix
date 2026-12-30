use crate::models::tracks::AudioTrack;

pub const LOSSLESS_AUDIO_CODECS: &[&str] = &["flac", "truehd", "alac", "tta", "wavpack", "mlp"];
pub const AAC_HE_PROFILES: &[&str] = &["aac_he", "aac_he_v2"];

/// Map an FFprobe channel layout name to its channel count.
pub fn channel_count_for_name(layout: &str) -> Option<u32> {
    Some(match layout {
        "mono" => 1,
        "stereo" | "downmix" => 2,
        "2.1" | "3.0" | "3.0(back)" => 3,
        "3.1" | "4.0" | "quad" | "quad(side)" | "2.2" => 4,
        "5.0" | "4.1" | "5.0(side)" => 5,
        "5.1" | "5.1(side)" | "6.0" | "6.0(front)" | "hexagonal" | "3.1.2" => 6,
        "6.1" | "6.1(front)" | "7.0" | "7.0(front)" | "6.1(back)" => 7,
        "7.1" | "7.1(wide)" | "5.1.2" | "7.1(wide-side)" | "octagonal" | "cube" => 8,
        "5.1.4" | "7.1.2" => 10,
        "7.1.4" | "7.2.3" => 12,
        "9.1.4" => 14,
        "9.1.6" | "hexadecagonal" => 16,
        "22.2" => 24,
        _ => return None,
    })
}

pub fn channels_for_layout(layout: Option<&str>, fallback_channels: u32) -> u32 {
    if let Some(name) = layout {
        if let Some(count) = channel_count_for_name(name) {
            return count;
        }
    }
    if fallback_channels > 0 {
        fallback_channels
    } else {
        2
    }
}

pub fn max_bitrate_kbps(codec: &str) -> Option<u32> {
    match codec {
        "ac3" => Some(640),
        "eac3" => Some(6144),
        _ => None,
    }
}

/// Convert a FastFlix AQ index (0..=9) into FFmpeg quality/bitrate arguments for a track.
pub fn audio_quality_converter(
    quality: u8,
    codec: &str,
    channels: u32,
    track_number: usize,
) -> Vec<String> {
    const BASE: [u32; 10] = [120, 96, 72, 48, 24, 24, 16, 8, 8, 8];
    const AAC_Q: [&str; 10] = [
        "2", "1.8", "1.6", "1.4", "1.2", "1", "0.8", "0.6", "0.4", "0.2",
    ];
    const FDK_Q: [&str; 10] = ["1", "1", "2", "2", "3", "3", "4", "4", "5", "5"];
    const VORBIS_Q: [&str; 10] = ["10", "9", "8", "7", "6", "5", "4", "3", "2", "1"];

    let idx = (quality as usize).min(9);
    let ch = channels.max(1);
    let base = BASE[idx];

    match codec {
        "libopus" => vec![
            format!("-vbr:{track_number}"),
            "on".to_string(),
            format!("-b:{track_number}"),
            format!("{}k", base * ch),
        ],
        "aac" => vec![format!("-q:{track_number}"), AAC_Q[idx].to_string()],
        "libfdk_aac" => vec![format!("-q:{track_number}"), FDK_Q[idx].to_string()],
        "libvorbis" | "vorbis" => vec![format!("-q:{track_number}"), VORBIS_Q[idx].to_string()],
        "libmp3lame" | "mp3" => vec![format!("-q:{track_number}"), idx.to_string()],
        "ac3" | "eac3" | "truehd" => {
            let mut bitrate = base * ch * 4;
            if let Some(cap) = max_bitrate_kbps(codec) {
                bitrate = bitrate.min(cap);
            }
            vec![format!("-b:{track_number}"), format!("{bitrate}k")]
        }
        _ => vec![format!("-b:{track_number}"), format!("{}k", base * ch)],
    }
}

/// Return a safe AAC profile for the target codec and output channel count.
pub fn resolve_aac_profile<'a>(
    codec: &str,
    profile: Option<&'a str>,
    channels: Option<u32>,
) -> Option<&'a str> {
    let prof = profile.filter(|p| !p.is_empty())?;
    if codec != "libfdk_aac" {
        if AAC_HE_PROFILES.contains(&prof) {
            tracing::warn!(
                "AAC profile {prof} is only supported by libfdk_aac, ignoring for codec {codec}"
            );
            return None;
        }
        return Some(prof);
    }
    if prof == "aac_he_v2" && channels.is_some() && channels != Some(2) {
        tracing::warn!(
            "HE-AACv2 requires stereo output (got {channels:?} channels), falling back to HE-AAC"
        );
        return Some("aac_he");
    }
    Some(prof)
}

/// Build FFmpeg CLI arguments for all enabled audio tracks.
pub fn build_audio(
    audio_tracks: &[AudioTrack],
    audio_file_index: usize,
    reverse_video: bool,
) -> Vec<String> {
    let mut args = Vec::new();
    let mut has_experimental = false;
    let mut outdex = 1usize;

    for track in audio_tracks {
        if !track.enabled {
            continue;
        }
        let track_outdex = outdex;
        outdex += 1;
        args.push("-map".to_string());
        args.push(format!("{audio_file_index}:{}", track.index));

        if !track.title.is_empty() {
            args.push(format!("-metadata:s:{track_outdex}"));
            args.push(format!("title={}", track.title));
            args.push(format!("-metadata:s:{track_outdex}"));
            args.push(format!("handler={}", track.title));
        } else {
            args.push(format!("-metadata:s:{track_outdex}"));
            args.push("title=".to_string());
            args.push(format!("-metadata:s:{track_outdex}"));
            args.push("handler=".to_string());
        }

        if !track.language.is_empty() {
            args.push(format!("-metadata:s:{track_outdex}"));
            args.push(format!("language={}", track.language));
        }

        if track.conversion_codec.is_empty() || track.conversion_codec == "none" {
            args.push(format!("-c:{track_outdex}"));
            args.push("copy".to_string());
        } else {
            let codec = track.conversion_codec.as_str();
            if matches!(codec, "truehd" | "opus" | "dca") {
                has_experimental = true;
            }

            let target_layout = match track.downmix.as_deref() {
                Some(dm) if !dm.is_empty() && dm != "No Downmix" => Some(dm),
                _ => track.channel_layout.as_deref(),
            };
            let out_channels = channels_for_layout(target_layout, track.channels);

            let mut audio_filters = Vec::new();
            if reverse_video {
                audio_filters.push("areverse".to_string());
            }
            if let Some(layout) = target_layout {
                if channel_count_for_name(layout).is_some() {
                    audio_filters.push(format!("aformat=channel_layouts={layout}"));
                }
            }
            let filter_opts = crate::ffmpeg::audio_processing::AudioFilterOptions {
                volume_db: track.volume_db,
                loudnorm: track.loudnorm,
                dynaudnorm: false,
                custom_filter: track.filter_chain.clone(),
            };
            if let Some(extra_af) =
                crate::ffmpeg::audio_processing::build_audio_filter_chain(&filter_opts)
            {
                audio_filters.push(extra_af);
            }

            let mut bitrate_parts = Vec::new();
            if !LOSSLESS_AUDIO_CODECS.contains(&codec) {
                if let Some(ref br) = track.conversion_bitrate {
                    let trimmed = br.trim();
                    if !trimmed.is_empty() {
                        let lower = trimmed.to_lowercase();
                        let normalized = if lower.ends_with(['k', 'm', 'g'])
                            || lower.ends_with("kb")
                            || lower.ends_with("mb")
                            || lower.ends_with("gb")
                        {
                            trimmed.to_string()
                        } else {
                            format!("{trimmed}k")
                        };
                        bitrate_parts.push(format!("-b:{track_outdex}"));
                        bitrate_parts.push(normalized);
                    }
                } else {
                    bitrate_parts = audio_quality_converter(
                        track.conversion_aq.unwrap_or(0),
                        codec,
                        out_channels,
                        track_outdex,
                    );
                }
            }

            args.push(format!("-c:{track_outdex}"));
            args.push(codec.to_string());

            if let Some(prof) = resolve_aac_profile(
                codec,
                track.conversion_profile.as_deref(),
                Some(out_channels),
            ) {
                args.push(format!("-profile:{track_outdex}"));
                args.push(prof.to_string());
            }

            args.extend(bitrate_parts);

            if let Some(dm) = track.downmix.as_deref() {
                if dm != "No Downmix" {
                    if let Some(ch_count) = channel_count_for_name(dm) {
                        args.push(format!("-ac:{track_outdex}"));
                        args.push(ch_count.to_string());
                    }
                }
            }

            if !audio_filters.is_empty() {
                args.push(format!("-filter:{track_outdex}"));
                args.push(audio_filters.join(","));
            }
        }

        if !track.dispositions.is_empty() {
            let active: Vec<&str> = track
                .dispositions
                .iter()
                .filter_map(|(k, v)| if *v { Some(k.as_str()) } else { None })
                .collect();
            args.push(format!("-disposition:{track_outdex}"));
            if active.is_empty() {
                args.push("0".to_string());
            } else {
                args.push(active.join("+"));
            }
        }
    }

    if has_experimental {
        args.push("-strict".to_string());
        args.push("-2".to_string());
    }

    args
}
