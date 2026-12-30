use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::encoders::EncoderSettings;
use crate::models::tracks::SubtitleTrack;
use crate::models::video::ResolutionMethod;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MatchItem {
    #[default]
    All,
    Title,
    Track,
    Language,
    Channels,
    Codec,
    CodecProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MatchType {
    #[default]
    All,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TitleMode {
    #[default]
    Original,
    NoTitle,
    Generate,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioMatch {
    pub match_type: MatchType,
    pub match_item: MatchItem,
    pub match_input: String,
    pub conversion: Option<String>,
    pub conversion_profile: Option<String>,
    pub bitrate: Option<String>,
    pub downmix: Option<String>,
    pub title_mode: TitleMode,
    pub custom_title: Option<String>,
}

impl Default for AudioMatch {
    fn default() -> Self {
        Self {
            match_type: MatchType::All,
            match_item: MatchItem::All,
            match_input: "*".to_string(),
            conversion: None,
            conversion_profile: None,
            bitrate: None,
            downmix: None,
            title_mode: TitleMode::Original,
            custom_title: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SubtitleMatch {
    pub match_type: MatchType,
    pub match_item: MatchItem,
    pub match_input: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedOptions {
    pub video_speed: f64,
    pub reverse_video: bool,
    pub deblock: Option<String>,
    pub deblock_size: u32,
    pub tone_map: String,
    pub vsync: Option<String>,
    pub brightness: Option<String>,
    pub saturation: Option<String>,
    pub contrast: Option<String>,
    pub gamma: Option<String>,
    pub hue: Option<String>,
    pub sharpen: Option<String>,
    pub faststart: bool,
    pub strict_interleave: Option<bool>,
    pub deinterlace: bool,
    pub gop_length: Option<u32>,
    pub maxrate: Option<u32>,
    pub bufsize: Option<u32>,
    pub source_fps: Option<String>,
    pub output_fps: Option<String>,
    pub color_space: Option<String>,
    pub color_transfer: Option<String>,
    pub color_primaries: Option<String>,
    pub denoise: Option<String>,
    pub vibrance: Option<String>,
    pub color_temperature: Option<String>,
    pub curves_preset: Option<String>,
    pub colorbalance: Option<String>,
    pub unsharp: Option<String>,
    pub deflicker: Option<String>,
    pub pad_aspect: Option<String>,
    pub pad_color: String,
    pub lut3d_path: Option<String>,
}

impl Default for AdvancedOptions {
    fn default() -> Self {
        Self {
            video_speed: 1.0,
            reverse_video: false,
            deblock: None,
            deblock_size: 16,
            tone_map: "hable".to_string(),
            vsync: None,
            brightness: None,
            saturation: None,
            contrast: None,
            gamma: None,
            hue: None,
            sharpen: None,
            faststart: true,
            strict_interleave: None,
            deinterlace: false,
            gop_length: None,
            maxrate: None,
            bufsize: None,
            source_fps: None,
            output_fps: None,
            color_space: None,
            color_transfer: None,
            color_primaries: None,
            denoise: None,
            vibrance: None,
            color_temperature: None,
            curves_preset: None,
            colorbalance: None,
            unsharp: None,
            deflicker: None,
            pad_aspect: None,
            pad_color: "black".to_string(),
            lut3d_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub profile_version: u32,
    pub auto_crop: bool,
    pub fast_seek: bool,
    pub rotate: u8,
    pub vertical_flip: bool,
    pub horizontal_flip: bool,
    pub copy_chapters: bool,
    pub remove_metadata: bool,
    pub remove_hdr: bool,
    pub encoder: String,
    pub resolution_method: ResolutionMethod,
    pub resolution_custom: Option<String>,
    pub output_type: String,
    pub audio_filters: Vec<AudioMatch>,
    pub data_passthrough: Option<bool>,
    pub subtitle_language: Option<String>,
    pub subtitle_select: bool,
    pub subtitle_select_preferred_language: bool,
    pub subtitle_automatic_burn_in: bool,
    pub subtitle_select_first_matching: bool,
    pub subtitle_default_disposition: Option<String>,
    pub subtitle_forced_disposition: Option<String>,
    pub advanced_options: AdvancedOptions,
    pub encoder_settings: Option<EncoderSettings>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            profile_version: 1,
            auto_crop: false,
            fast_seek: true,
            rotate: 0,
            vertical_flip: false,
            horizontal_flip: false,
            copy_chapters: true,
            remove_metadata: true,
            remove_hdr: false,
            encoder: "HEVC (x265)".to_string(),
            resolution_method: ResolutionMethod::Auto,
            resolution_custom: None,
            output_type: ".mkv".to_string(),
            audio_filters: Vec::new(),
            data_passthrough: None,
            subtitle_language: None,
            subtitle_select: true,
            subtitle_select_preferred_language: false,
            subtitle_automatic_burn_in: false,
            subtitle_select_first_matching: false,
            subtitle_default_disposition: None,
            subtitle_forced_disposition: None,
            advanced_options: AdvancedOptions::default(),
            encoder_settings: None,
        }
    }
}

/// Apply profile audio match rules to raw ffprobe audio streams.
/// Returns `(stream_json, matching_rule)` pairs sorted by stream index.
pub fn apply_audio_filters<'a>(
    audio_filters: &'a [AudioMatch],
    original_tracks: &[Value],
) -> Vec<(Value, &'a AudioMatch)> {
    if audio_filters.is_empty() {
        return Vec::new();
    }

    let mut matched: Vec<(Value, &AudioMatch)> = Vec::new();

    for rule in audio_filters {
        let mut subset: Vec<Value> = match rule.match_item {
            MatchItem::All => original_tracks.to_vec(),
            MatchItem::Title => {
                let needle = rule.match_input.to_lowercase();
                original_tracks
                    .iter()
                    .filter(|t| {
                        t.get("tags")
                            .and_then(|tags| tags.get("title"))
                            .and_then(Value::as_str)
                            .map(|s| s.to_lowercase().contains(&needle))
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            }
            MatchItem::Track => match rule.match_input.trim().parse::<u64>() {
                Ok(idx) => original_tracks
                    .iter()
                    .filter(|t| t.get("index").and_then(Value::as_u64) == Some(idx))
                    .cloned()
                    .collect(),
                Err(_) => Vec::new(),
            },
            MatchItem::Language => {
                let wanted = rule.match_input.trim().to_lowercase();
                original_tracks
                    .iter()
                    .filter(|t| {
                        t.get("tags")
                            .and_then(|tags| tags.get("language"))
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_lowercase() == wanted)
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            }
            MatchItem::Channels => match rule.match_input.trim().parse::<u64>() {
                Ok(ch) => original_tracks
                    .iter()
                    .filter(|t| t.get("channels").and_then(Value::as_u64) == Some(ch))
                    .cloned()
                    .collect(),
                Err(_) => Vec::new(),
            },
            MatchItem::Codec => {
                let wanted = rule.match_input.trim().to_lowercase();
                original_tracks
                    .iter()
                    .filter(|t| {
                        t.get("codec_name")
                            .and_then(Value::as_str)
                            .map(|s| s.to_lowercase() == wanted)
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            }
            MatchItem::CodecProfile => {
                let (want_codec, want_profile) = rule
                    .match_input
                    .split_once(':')
                    .unwrap_or((rule.match_input.as_str(), ""));
                let wc = want_codec.trim().to_lowercase();
                let wp = want_profile.trim().to_lowercase();
                original_tracks
                    .iter()
                    .filter(|t| {
                        let c = t
                            .get("codec_name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_lowercase();
                        let p = t
                            .get("profile")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_lowercase();
                        c == wc && p == wp
                    })
                    .cloned()
                    .collect()
            }
        };

        if !subset.is_empty() {
            match rule.match_type {
                MatchType::First => subset.truncate(1),
                MatchType::Last => {
                    if let Some(last) = subset.pop() {
                        subset = vec![last];
                    }
                }
                MatchType::All => {}
            }
            for item in subset {
                matched.push((item, rule));
            }
        }
    }

    matched.sort_by_key(|(v, _)| v.get("index").and_then(Value::as_u64).unwrap_or(0));
    matched
}

/// Apply subtitle selection / disposition rules from a `Profile`.
pub fn apply_subtitle_profile(profile: &Profile, tracks: &mut [SubtitleTrack]) {
    let preferred = profile
        .subtitle_language
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let mut matched_one = false;
    for track in tracks.iter_mut() {
        let lang_ok = match &preferred {
            Some(lang) => track.language.trim().to_lowercase() == *lang,
            None => true,
        };
        if profile.subtitle_select_preferred_language {
            if lang_ok && (!profile.subtitle_select_first_matching || !matched_one) {
                track.enabled = true;
                matched_one = true;
            } else {
                track.enabled = false;
            }
        } else {
            track.enabled = profile.subtitle_select;
        }
    }

    if let Some(mode) = profile.subtitle_default_disposition.as_deref() {
        let mut first_set = false;
        for track in tracks.iter_mut() {
            match mode {
                "clear" => {
                    track.dispositions.insert("default".to_string(), false);
                }
                "first" if track.enabled && !first_set => {
                    track.dispositions.insert("default".to_string(), true);
                    first_set = true;
                }
                "first" => {
                    track.dispositions.insert("default".to_string(), false);
                }
                _ => {}
            }
        }
    }

    if let Some(mode) = profile.subtitle_forced_disposition.as_deref() {
        let mut first_set = false;
        for track in tracks.iter_mut() {
            match mode {
                "clear" => {
                    track.dispositions.insert("forced".to_string(), false);
                }
                "first" if track.enabled && !first_set => {
                    track.dispositions.insert("forced".to_string(), true);
                    first_set = true;
                }
                "first" => {
                    track.dispositions.insert("forced".to_string(), false);
                }
                _ => {}
            }
        }
    }

    if profile.subtitle_automatic_burn_in {
        for track in tracks.iter_mut() {
            if track.enabled && track.dispositions.get("forced").copied().unwrap_or(false) {
                track.burn_in = true;
                break;
            }
        }
    }
}
