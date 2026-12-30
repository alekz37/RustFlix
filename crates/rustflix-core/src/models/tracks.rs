use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleKind {
    #[default]
    Text,
    Picture,
    Pgs,
}

impl SubtitleKind {
    pub fn is_bitmap(self) -> bool {
        matches!(self, SubtitleKind::Picture | SubtitleKind::Pgs)
    }

    pub fn from_codec_name(codec_name: &str) -> Self {
        match codec_name.to_lowercase().as_str() {
            "hdmv_pgs_subtitle" | "pgssub" => SubtitleKind::Pgs,
            "dvd_subtitle" | "dvb_subtitle" | "xsub" | "dvb_teletext" => SubtitleKind::Picture,
            _ => SubtitleKind::Text,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SubtitleKind::Text => "text",
            SubtitleKind::Picture => "picture",
            SubtitleKind::Pgs => "pgs",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AudioTrack {
    pub index: usize,
    pub outdex: usize,
    pub codec: String,
    pub downmix: Option<String>,
    pub title: String,
    pub language: String,
    pub conversion_aq: Option<u8>,
    pub conversion_bitrate: Option<String>,
    pub conversion_codec: String,
    pub conversion_profile: Option<String>,
    pub profile: Option<String>,
    pub enabled: bool,
    pub original: bool,
    pub channels: u32,
    pub channel_layout: Option<String>,
    pub friendly_info: String,
    pub raw_info: Option<Value>,
    pub dispositions: BTreeMap<String, bool>,
    pub volume_db: Option<f32>,
    pub loudnorm: bool,
    pub filter_chain: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SubtitleTrack {
    pub index: usize,
    pub outdex: usize,
    pub disposition: String,
    pub burn_in: bool,
    pub language: String,
    pub title: String,
    pub subtitle_type: SubtitleKind,
    pub dispositions: BTreeMap<String, bool>,
    pub enabled: bool,
    pub long_name: String,
    pub raw_info: Option<Value>,
    pub external: bool,
    pub file_path: Option<PathBuf>,
    pub file_index: usize,
}

impl SubtitleTrack {
    pub fn codec_name(&self) -> Option<&str> {
        self.raw_info
            .as_ref()
            .and_then(|v| v.get("codec_name"))
            .and_then(Value::as_str)
    }

    pub fn is_mp4_copy_compatible(&self) -> bool {
        if let Some(c) = self.codec_name() {
            matches!(c.to_ascii_lowercase().as_str(), "mov_text" | "tx3g")
        } else {
            let lower = self.long_name.to_ascii_lowercase();
            !self.subtitle_type.is_bitmap() && (lower.contains("mov_text") || lower.contains("tx3g"))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AttachmentTrack {
    pub outdex: usize,
    pub index: Option<usize>,
    pub attachment_type: String,
    pub file_path: Option<PathBuf>,
    pub filename: Option<String>,
}

impl Default for AttachmentTrack {
    fn default() -> Self {
        Self {
            outdex: 0,
            index: None,
            attachment_type: "cover".to_string(),
            file_path: None,
            filename: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DataTrack {
    pub index: usize,
    pub outdex: usize,
    pub enabled: bool,
    pub codec_name: String,
    pub codec_type: String,
    pub title: String,
    pub mimetype: String,
    pub filename: String,
    pub friendly_info: String,
    pub raw_info: Option<Value>,
}

impl DataTrack {
    fn raw_str(&self, key: &str) -> &str {
        self.raw_info
            .as_ref()
            .and_then(|v| v.get(key))
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    /// QuickTime timecode (`tmcd`) data track.
    pub fn is_timecode(&self) -> bool {
        self.codec_type == "data"
            && (self.codec_name.contains("tmcd")
                || self.raw_str("codec_tag_string").contains("tmcd"))
    }

    /// Return the timecode tag value if present in `raw_info.tags.timecode`.
    pub fn timecode(&self) -> Option<String> {
        self.raw_info
            .as_ref()
            .and_then(|v| v.get("tags"))
            .and_then(|t| t.get("timecode"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    }

    /// Whether the MP4 muxer can stream-copy this track.
    pub fn mp4_copyable(&self) -> bool {
        if self.codec_type != "data" {
            return true;
        }
        let codec_lower = self.codec_name.to_lowercase();
        !self.is_timecode() && !matches!(codec_lower.as_str(), "" | "none" | "unknown")
    }
}
