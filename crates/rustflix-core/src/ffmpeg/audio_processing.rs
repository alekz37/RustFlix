/// Centralized audio filter builder mirroring FastFlix's `audio_processing.py`.
#[derive(Debug, Clone, Default)]
pub struct AudioFilterOptions {
    pub volume_db: Option<f32>,
    pub loudnorm: bool,
    pub dynaudnorm: bool,
    pub custom_filter: Option<String>,
}

impl AudioFilterOptions {
    pub fn is_empty(&self) -> bool {
        self.volume_db.map(|v| v.abs() < 0.01).unwrap_or(true)
            && !self.loudnorm
            && !self.dynaudnorm
            && self
                .custom_filter
                .as_deref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
    }
}

/// Build a comma-separated FFmpeg `-af` / `-filter:a` chain from `opts`.
pub fn build_audio_filter_chain(opts: &AudioFilterOptions) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(db) = opts.volume_db {
        if db.abs() >= 0.01 {
            parts.push(format!("volume={db:.2}dB"));
        }
    }
    if opts.loudnorm {
        parts.push("loudnorm=I=-16:TP=-1.5:LRA=11".to_string());
    }
    if opts.dynaudnorm {
        parts.push("dynaudnorm".to_string());
    }
    if let Some(custom) = opts.custom_filter.as_deref() {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_string());
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(","))
    }
}
