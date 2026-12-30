use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use crate::error::{FerrumError, Result};

/// Platform null output device used for FFmpeg first-pass encoding.
pub fn null_device() -> &'static str {
    if cfg!(windows) {
        "NUL"
    } else {
        "/dev/null"
    }
}

/// Escape a file path for inclusion inside FFmpeg filter single-quoted strings (`subtitles='...'`, `lut3d=file='...'`).
pub fn quoted_path(source: &str) -> String {
    source
        .trim()
        .replace('\\', "\\\\")
        .replace(':', "\\:")
        .replace('\'', "'\\\\\\''")
        .replace("\r\n", "")
        .replace(['\n', '\r'], "")
}

/// Single-quote a value for `-x265-params` so Windows drive colons (`C:/...`) are kept intact.
pub fn quote_x265_value(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Split user-supplied custom CLI arguments like a shell while keeping backslashes literal on Windows.
pub fn split_extra_args(text: &str) -> Result<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = text.chars().peekable();
    let allow_escape = !cfg!(windows);

    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if allow_escape && ch == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    current.push(next);
                } else {
                    return Err(FerrumError::InvalidArguments(
                        "Trailing backslash in quoted extra arguments".to_string(),
                    ));
                }
            } else {
                current.push(ch);
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
            in_token = true;
        } else if allow_escape && ch == '\\' {
            if let Some(next) = chars.next() {
                current.push(next);
                in_token = true;
            } else {
                return Err(FerrumError::InvalidArguments(
                    "Trailing backslash in extra arguments".to_string(),
                ));
            }
        } else if ch.is_whitespace() {
            if in_token {
                args.push(std::mem::take(&mut current));
                in_token = false;
            }
        } else {
            current.push(ch);
            in_token = true;
        }
    }

    if quote.is_some() {
        return Err(FerrumError::InvalidArguments(
            "Unclosed quote in extra arguments".to_string(),
        ));
    }

    if in_token {
        args.push(current);
    }

    Ok(args)
}

/// Return `value` if it is a valid FFmpeg colour (name or `0xRRGGBB`/`#RRGGBB[AA]`, optional `@alpha`), else `default`.
pub fn validate_ffmpeg_color(value: &str, default: &str) -> String {
    static COLOR_NAME: OnceLock<Regex> = OnceLock::new();
    static COLOR_HEX: OnceLock<Regex> = OnceLock::new();
    static COLOR_ALPHA: OnceLock<Regex> = OnceLock::new();

    let trimmed = value.trim();
    if trimmed.is_empty() {
        return default.to_string();
    }

    let (color, alpha_opt) = match trimmed.split_once('@') {
        Some((c, a)) => (c, Some(a)),
        None => (trimmed, None),
    };

    let name_re = COLOR_NAME.get_or_init(|| match Regex::new(r"^[A-Za-z]+$") {
        Ok(r) => r,
        Err(_) => unreachable_regex(),
    });
    let hex_re =
        COLOR_HEX.get_or_init(
            || match Regex::new(r"^(0x|#)[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$") {
                Ok(r) => r,
                Err(_) => unreachable_regex(),
            },
        );
    let alpha_re =
        COLOR_ALPHA.get_or_init(
            || match Regex::new(r"^(0x[0-9A-Fa-f]{1,2}|[0-9]*\.?[0-9]+)$") {
                Ok(r) => r,
                Err(_) => unreachable_regex(),
            },
        );

    if !(name_re.is_match(color) || hex_re.is_match(color)) {
        return default.to_string();
    }
    if let Some(alpha) = alpha_opt {
        if !alpha_re.is_match(alpha) {
            return default.to_string();
        }
    }
    trimmed.to_string()
}

fn unreachable_regex() -> Regex {
    match Regex::new("a") {
        Ok(r) => r,
        Err(_) => std::process::abort(),
    }
}

/// Sanitize a single filename segment (without directory separators) for cross-platform safety.
pub fn sanitize_filename_segment(segment: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for ch in segment.chars() {
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control() {
            out.push_str(replacement);
        } else {
            out.push(ch);
        }
    }
    out.trim_matches([' ', '.']).to_string()
}

/// Sanitize the filename component of an output path while preserving its parent directory.
pub fn sanitize_output_path(path: &Path) -> PathBuf {
    let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
        return path.to_path_buf();
    };
    let sanitized = sanitize_filename_segment(file_name, "-");
    let final_name = if sanitized.is_empty() {
        "output.mkv".to_string()
    } else {
        sanitized
    };
    match path.parent() {
        Some(parent) => parent.join(final_name),
        None => PathBuf::from(final_name),
    }
}

/// Convert a path to a forward-slash string for `-x265-params stats=...`.
pub fn path_to_posix_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Clean surrounding quotes and whitespace from a user-provided file path string.
pub fn clean_file_string(source: &str) -> String {
    source.trim().trim_matches(['\'', '"']).to_string()
}
