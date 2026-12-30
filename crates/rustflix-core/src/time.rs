use crate::error::{FerrumError, Result};

/// Format seconds as `H:MM:SS` or `H:MM:SS.mmm` when fractional milliseconds are present.
pub fn number_to_time(number: f64) -> String {
    let clamped = if number.is_finite() && number > 0.0 {
        number
    } else {
        0.0
    };
    let total_ms = (clamped * 1000.0).round() as u64;
    let hours = total_ms / 3_600_000;
    let remainder = total_ms % 3_600_000;
    let minutes = remainder / 60_000;
    let remainder = remainder % 60_000;
    let seconds = remainder / 1000;
    let milliseconds = remainder % 1000;
    if milliseconds > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}.{milliseconds:03}")
    } else {
        format!("{hours}:{minutes:02}:{seconds:02}")
    }
}

/// Parse a time string (`SS`, `SS.mmm`, `MM:SS`, `H:MM:SS`, `H:MM:SS.mmm`) into seconds.
///
/// Preserves leading zeroes in fractional digits (e.g. `.003` -> `0.003`) and rounds to 6 decimals.
pub fn time_to_number(string_time: &str) -> Result<f64> {
    let trimmed = string_time.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        return Ok(0.0);
    }

    if let Ok(val) = trimmed.parse::<f64>() {
        if !val.is_finite() || val < 0.0 {
            return Err(FerrumError::InvalidTime(string_time.to_string()));
        }
        return Ok(round6(val));
    }

    let (base, frac_opt) = match trimmed.split_once('.') {
        Some((b, f)) => {
            if f.contains('.') {
                return Err(FerrumError::InvalidTime(string_time.to_string()));
            }
            (b, Some(f.trim()))
        }
        None => (trimmed, None),
    };

    let mut total = 0.0_f64;
    if let Some(fraction) = frac_opt {
        if !fraction.is_empty() {
            if !fraction.chars().all(|c| c.is_ascii_digit()) {
                return Err(FerrumError::InvalidTime(string_time.to_string()));
            }
            let frac_val = format!("0.{fraction}")
                .parse::<f64>()
                .map_err(|_| FerrumError::InvalidTime(string_time.to_string()))?;
            total += frac_val;
        }
    }

    let parts: Vec<&str> = base.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return Err(FerrumError::InvalidTime(string_time.to_string()));
    }

    for (i, part) in parts.iter().rev().enumerate() {
        let trimmed_part = part.trim();
        let val = trimmed_part
            .parse::<u64>()
            .map_err(|_| FerrumError::InvalidTime(string_time.to_string()))?;
        let mult = 60_u64.pow(i as u32);
        total += (val as f64) * (mult as f64);
    }

    Ok(round6(total))
}

/// Format seconds as `HH:MM:SS` for UI display.
pub fn format_duration_hms(seconds: f64) -> String {
    let secs = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let rem_secs = secs % 60;
    format!("{hours:02}:{minutes:02}:{rem_secs:02}")
}

/// Format seconds as `HH-MM-SS` (filesystem-safe for naming templates).
pub fn format_duration_hms_filesafe(seconds: f64) -> String {
    let secs = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let rem_secs = secs % 60;
    format!("{hours:02}-{minutes:02}-{rem_secs:02}")
}

#[inline]
fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}
