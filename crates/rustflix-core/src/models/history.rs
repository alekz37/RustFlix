use std::fs;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::models::encoders::EncoderSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub uuid: String,
    pub source: String,
    pub output: String,
    pub encoder_name: String,
    pub encoder_settings: EncoderSettings,
    pub encoder_settings_summary: String,
    pub audio_summary: String,
    pub subtitle_summary: String,
    pub resolution: String,
    pub duration: f64,
    pub file_size: u64,
    pub completed_at: String,
    pub thumbnail_filename: String,
    pub success: bool,
    pub encode_duration_secs: f64,
}

/// Build a concise human-readable summary of encoder settings for the history view.
pub fn build_settings_summary(settings: &EncoderSettings) -> String {
    let mut parts = vec![format!("Preset: {}", settings.preset_display())];
    if let Some(br) = settings.bitrate_display() {
        parts.push(format!("Bitrate: {br}"));
    } else if let Some(q) = settings.crf_or_qp_display() {
        parts.push(format!("CRF/QP: {q}"));
    }
    parts.push(format!("PixFmt: {}", settings.pix_fmt()));
    parts.join(" | ")
}

/// Load history entries from a JSON file; returns empty list if file does not exist.
pub fn load_history(path: &Path) -> Result<Vec<HistoryEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(path)?;
    if content.trim().is_empty() {
        return Ok(Vec::new());
    }
    let entries: Vec<HistoryEntry> = serde_json::from_str(&content)?;
    Ok(entries)
}

/// Save history entries atomically to a JSON file.
pub fn save_history(path: &Path, entries: &[HistoryEntry]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let json = serde_json::to_string_pretty(entries)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(json.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// Append a new entry to the front of history, trimming to `max_items`.
pub fn add_history_entry(path: &Path, entry: HistoryEntry, max_items: usize) -> Result<()> {
    let mut entries = load_history(path).unwrap_or_default();
    entries.insert(0, entry);
    if max_items > 0 && entries.len() > max_items {
        entries.truncate(max_items);
    }
    save_history(path, &entries)
}
