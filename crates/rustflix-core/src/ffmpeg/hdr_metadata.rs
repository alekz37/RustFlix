use crate::models::video::MasteringDisplayData;

pub const HDR_BIT_DEPTHS: [u8; 2] = [10, 12];

pub const VALID_COLOR_PRIMARIES: &[&str] = &[
    "bt709",
    "unknown",
    "reserved",
    "bt470m",
    "bt470bg",
    "smpte170m",
    "smpte240m",
    "film",
    "bt2020",
    "smpte428",
    "smpte431",
    "smpte432",
];

pub const VALID_COLOR_TRANSFERS: &[&str] = &[
    "bt709",
    "unknown",
    "reserved",
    "bt470m",
    "bt470bg",
    "smpte170m",
    "smpte240m",
    "linear",
    "log100",
    "log316",
    "iec61966-2-4",
    "bt1361e",
    "iec61966-2-1",
    "bt2020-10",
    "bt2020-12",
    "smpte2084",
    "smpte428",
    "arib-std-b67",
];

pub const VALID_COLOR_MATRIX: &[&str] = &[
    "gbr",
    "bt709",
    "unknown",
    "reserved",
    "fcc",
    "bt470bg",
    "smpte170m",
    "smpte240m",
    "ycgco",
    "bt2020nc",
    "bt2020c",
    "smpte2085",
    "chroma-derived-nc",
    "chroma-derived-c",
    "ictcp",
];

pub fn map_color_primaries(value: &str) -> Option<&str> {
    if VALID_COLOR_PRIMARIES.contains(&value) {
        Some(value)
    } else if value == "smpte428_1" {
        Some("smpte428")
    } else {
        None
    }
}

pub fn map_color_transfer(value: &str) -> Option<&str> {
    if VALID_COLOR_TRANSFERS.contains(&value) {
        return Some(value);
    }
    match value {
        "iec61966_2_4" => Some("iec61966-2-4"),
        "iec61966_2_1" => Some("iec61966-2-1"),
        "bt2020_10" | "bt2020_10bit" => Some("bt2020-10"),
        "bt2020_12" | "bt2020_12bit" => Some("bt2020-12"),
        "smpte428_1" => Some("smpte428"),
        _ => None,
    }
}

pub fn map_color_matrix(value: &str) -> Option<&str> {
    if VALID_COLOR_MATRIX.contains(&value) {
        return Some(value);
    }
    match value {
        "bt2020_ncl" => Some("bt2020nc"),
        "bt2020_cl" => Some("bt2020c"),
        _ => None,
    }
}

pub fn chromaloc_index(location: &str) -> Option<u8> {
    match location {
        "left" => Some(0),
        "center" => Some(1),
        "topleft" => Some(2),
        "top" => Some(3),
        "bottomleft" => Some(4),
        "bottom" => Some(5),
        _ => None,
    }
}

/// Bit depth encoded in an FFmpeg `pix_fmt` name (`yuv422p10le`, `p010le`, ...); defaults to `8`.
pub fn get_bit_depth(pix_fmt: &str) -> u8 {
    let trimmed = pix_fmt.trim().to_lowercase();
    let stripped = trimmed
        .strip_suffix("le")
        .or_else(|| trimmed.strip_suffix("be"))
        .unwrap_or(&trimmed);
    if let Some(pos) = stripped.rfind('p') {
        let tail = stripped[pos + 1..].trim_start_matches('0');
        if let Ok(bits) = tail.parse::<u8>() {
            if bits >= 8 {
                return bits;
            }
        }
        // Handle `p010` specifically
        if &stripped[pos + 1..] == "010" {
            return 10;
        }
    }
    8
}

/// True for 10/12-bit formats of any chroma subsampling.
pub fn is_hdr_bit_depth(pix_fmt: &str) -> bool {
    HDR_BIT_DEPTHS.contains(&get_bit_depth(pix_fmt))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterDisplay {
    pub green: (String, String),
    pub blue: (String, String),
    pub red: (String, String),
    pub white: (String, String),
    pub luminance: (String, String),
}

fn parse_pair(raw: &str) -> Option<(String, String)> {
    let cleaned = raw.trim().trim_start_matches('(').trim_end_matches(')');
    let (a, b) = cleaned.split_once(',')?;
    Some((a.trim().to_string(), b.trim().to_string()))
}

impl MasterDisplay {
    pub fn from_data(data: &MasteringDisplayData) -> Option<Self> {
        Some(Self {
            green: parse_pair(&data.green)?,
            blue: parse_pair(&data.blue)?,
            red: parse_pair(&data.red)?,
            white: parse_pair(&data.white)?,
            luminance: parse_pair(&data.luminance)?,
        })
    }

    pub fn to_x265(&self) -> String {
        format!(
            "G({},{})B({},{})R({},{})WP({},{})L({},{})",
            self.green.0,
            self.green.1,
            self.blue.0,
            self.blue.1,
            self.red.0,
            self.red.1,
            self.white.0,
            self.white.1,
            self.luminance.0,
            self.luminance.1
        )
    }

    pub fn to_rav1e(&self) -> String {
        self.to_x265()
    }

    pub fn to_svt_av1(&self) -> String {
        fn scale_pair(pair: &(String, String), rate: f64) -> String {
            match (pair.0.parse::<f64>(), pair.1.parse::<f64>()) {
                (Ok(a), Ok(b)) => format!("{:.4},{:.4}", a / rate, b / rate),
                _ => format!("{},{}", pair.0, pair.1),
            }
        }
        format!(
            "G({})B({})R({})WP({})L({})",
            scale_pair(&self.green, 50_000.0),
            scale_pair(&self.blue, 50_000.0),
            scale_pair(&self.red, 50_000.0),
            scale_pair(&self.white, 50_000.0),
            scale_pair(&self.luminance, 10_000.0),
        )
    }
}
