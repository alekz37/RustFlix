use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::models::encoders::EncoderSettings;
use crate::models::tracks::{AttachmentTrack, AudioTrack, DataTrack, SubtitleTrack};

/// A single FFmpeg command generated for a conversion pass.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandSpec {
    pub args: Vec<String>,
    pub name: String,
    pub exe: String,
    pub uuid: String,
    /// Optional downstream command args to pipe stdout into (e.g. `ffmpeg ... - | gifski ... -`).
    #[serde(default)]
    pub pipe_to: Option<Vec<String>>,
}

impl CommandSpec {
    pub fn new(args: Vec<String>, name: impl Into<String>, exe: impl Into<String>) -> Self {
        Self {
            args,
            name: name.into(),
            exe: exe.into(),
            uuid: Uuid::new_v4().to_string(),
            pipe_to: None,
        }
    }

    pub fn with_pipe(
        args: Vec<String>,
        pipe_to: Vec<String>,
        name: impl Into<String>,
        exe: impl Into<String>,
    ) -> Self {
        Self {
            args,
            name: name.into(),
            exe: exe.into(),
            uuid: Uuid::new_v4().to_string(),
            pipe_to: Some(pipe_to),
        }
    }

    /// Render the command as a readable, shell-quoted string for display/copy.
    pub fn to_display_string(&self) -> String {
        let format_args = |args: &[String]| {
            args.iter()
                .map(|a| {
                    if a.is_empty() || a.contains([' ', '\t', '"', '\'']) {
                        format!("\"{}\"", a.replace('"', "\\\""))
                    } else {
                        a.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let main_cmd = format_args(&self.args);
        if let Some(ref pipe_args) = self.pipe_to {
            format!("{main_cmd} | {}", format_args(pipe_args))
        } else {
            main_cmd
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Crop {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
    pub width: u32,
    pub height: u32,
}

impl Crop {
    pub fn is_zero(&self) -> bool {
        self.top == 0 && self.right == 0 && self.bottom == 0 && self.left == 0
    }

    pub fn from_margins(
        source_w: u32,
        source_h: u32,
        top: u32,
        right: u32,
        bottom: u32,
        left: u32,
    ) -> Option<Self> {
        let width = source_w.checked_sub(left.saturating_add(right))?;
        let height = source_h.checked_sub(top.saturating_add(bottom))?;
        if width == 0 || height == 0 {
            return None;
        }
        Some(Self {
            top,
            right,
            bottom,
            left,
            width,
            height,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ResolutionMethod {
    #[default]
    Auto,
    Width,
    Height,
    #[serde(rename = "long edge")]
    LongEdge,
    Custom,
}

impl ResolutionMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            ResolutionMethod::Auto => "auto",
            ResolutionMethod::Width => "width",
            ResolutionMethod::Height => "height",
            ResolutionMethod::LongEdge => "long edge",
            ResolutionMethod::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MasteringDisplayData {
    pub red: String,
    pub green: String,
    pub blue: String,
    pub white: String,
    pub luminance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Hdr10Stream {
    pub index: usize,
    pub master_display: MasteringDisplayData,
    pub cll: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Streams {
    pub video: Vec<Value>,
    pub audio: Vec<Value>,
    pub subtitle: Vec<Value>,
    pub attachment: Vec<Value>,
    pub data: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoSettings {
    pub crop: Option<Crop>,
    pub start_time: f64,
    pub end_time: f64,
    pub fast_seek: bool,
    pub rotate: u8,
    pub vertical_flip: bool,
    pub horizontal_flip: bool,
    pub remove_hdr: bool,
    pub remove_metadata: bool,
    pub copy_chapters: bool,
    pub video_title: String,
    pub video_track_title: String,
    pub selected_track: usize,
    pub output_path: Option<PathBuf>,
    pub resolution_method: ResolutionMethod,
    pub resolution_custom: Option<String>,
    pub deinterlace: bool,
    pub deinterlace_filter: String,
    pub video_speed: f64,
    pub reverse_video: bool,
    pub tone_map: String,
    pub denoise: Option<String>,
    pub deblock: Option<String>,
    pub deblock_size: u32,
    pub color_space: Option<String>,
    pub color_transfer: Option<String>,
    pub color_primaries: Option<String>,
    pub source_fps: Option<String>,
    pub output_fps: Option<String>,
    pub vsync: Option<String>,
    pub maxrate: Option<u32>,
    pub bufsize: Option<u32>,
    pub brightness: Option<String>,
    pub contrast: Option<String>,
    pub saturation: Option<String>,
    pub gamma: Option<String>,
    pub hue: Option<String>,
    pub sharpen: Option<String>,
    pub vibrance: Option<String>,
    pub color_temperature: Option<String>,
    pub curves_preset: Option<String>,
    pub colorbalance: Option<String>,
    pub unsharp: Option<String>,
    pub deflicker: Option<String>,
    pub pad_aspect: Option<String>,
    pub pad_color: String,
    pub lut3d_path: Option<String>,
    pub custom_filters: Option<String>,
    pub faststart: bool,
    pub strict_interleave: Option<bool>,
    pub gop_length: Option<u32>,
    pub copy_data: bool,
    pub template_generated_name: String,
    pub video_encoder_settings: EncoderSettings,
    pub conversion_commands: Vec<CommandSpec>,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            crop: None,
            start_time: 0.0,
            end_time: 0.0,
            fast_seek: true,
            rotate: 0,
            vertical_flip: false,
            horizontal_flip: false,
            remove_hdr: false,
            remove_metadata: true,
            copy_chapters: true,
            video_title: String::new(),
            video_track_title: String::new(),
            selected_track: 0,
            output_path: None,
            resolution_method: ResolutionMethod::Auto,
            resolution_custom: None,
            deinterlace: false,
            deinterlace_filter: "yadif".to_string(),
            video_speed: 1.0,
            reverse_video: false,
            tone_map: "hable".to_string(),
            denoise: None,
            deblock: None,
            deblock_size: 16,
            color_space: None,
            color_transfer: None,
            color_primaries: None,
            source_fps: None,
            output_fps: None,
            vsync: None,
            maxrate: None,
            bufsize: None,
            brightness: None,
            contrast: None,
            saturation: None,
            gamma: None,
            hue: None,
            sharpen: None,
            vibrance: None,
            color_temperature: None,
            curves_preset: None,
            colorbalance: None,
            unsharp: None,
            deflicker: None,
            pad_aspect: None,
            pad_color: "black".to_string(),
            lut3d_path: None,
            custom_filters: None,
            faststart: true,
            strict_interleave: None,
            gop_length: None,
            copy_data: false,
            template_generated_name: String::new(),
            video_encoder_settings: EncoderSettings::default(),
            conversion_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct EncodeStatus {
    pub error: bool,
    pub complete: bool,
    pub running: bool,
    pub cancelled: bool,
    pub paused: bool,
    pub saved_progress_pct: Option<f32>,
    pub current_command: usize,
    pub encode_started_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

impl EncodeStatus {
    pub fn ready(&self) -> bool {
        !self.error && !self.complete && !self.running && !self.cancelled && !self.paused
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub source: PathBuf,
    pub duration: f64,
    pub streams: Streams,
    pub work_path: PathBuf,
    pub format: Value,
    pub interlaced: Option<String>,
    pub concat: bool,
    pub hdr10_streams: Vec<Hdr10Stream>,
    pub hdr10_plus: Vec<usize>,
    pub video_settings: VideoSettings,
    pub audio_tracks: Vec<AudioTrack>,
    pub subtitle_tracks: Vec<SubtitleTrack>,
    pub attachment_tracks: Vec<AttachmentTrack>,
    pub data_tracks: Vec<DataTrack>,
    pub status: EncodeStatus,
    pub uuid: String,
}

impl Default for Video {
    fn default() -> Self {
        Self {
            source: PathBuf::new(),
            duration: 0.0,
            streams: Streams::default(),
            work_path: PathBuf::from("."),
            format: Value::Null,
            interlaced: None,
            concat: false,
            hdr10_streams: Vec::new(),
            hdr10_plus: Vec::new(),
            video_settings: VideoSettings::default(),
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            attachment_tracks: Vec::new(),
            data_tracks: Vec::new(),
            status: EncodeStatus::default(),
            uuid: Uuid::new_v4().to_string(),
        }
    }
}

/// Extract rotation angle in degrees (`0`, `90`, `180`, `270`) from an ffprobe video stream object.
pub fn get_stream_rotation(video_stream: &Value) -> u32 {
    if let Some(rot) = video_stream
        .get("tags")
        .and_then(|t| t.get("rotate"))
        .and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| v.as_i64())
        })
    {
        return rot.unsigned_abs() as u32 % 360;
    }
    if let Some(list) = video_stream.get("side_data_list").and_then(Value::as_array) {
        for side_data in list {
            if let Some(rot) = side_data.get("rotation").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
            }) {
                return rot.unsigned_abs() as u32 % 360;
            }
        }
    }
    0
}

pub fn determine_rotation_dimensions(streams: &Streams, track: usize) -> (u32, u32) {
    let Some(stream) = streams
        .video
        .iter()
        .find(|s| s.get("index").and_then(Value::as_u64) == Some(track as u64))
    else {
        return (0, 0);
    };
    let w = stream.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
    let h = stream.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
    let rot = get_stream_rotation(stream);
    if rot == 90 || rot == 270 {
        (h, w)
    } else {
        (w, h)
    }
}

impl Video {
    pub fn new(source: PathBuf, work_path: PathBuf) -> Self {
        Self {
            source,
            work_path,
            ..Self::default()
        }
    }

    pub fn current_video_stream(&self) -> Option<&Value> {
        self.streams.video.iter().find(|s| {
            s.get("index").and_then(Value::as_u64)
                == Some(self.video_settings.selected_track as u64)
        })
    }

    pub fn width(&self) -> u32 {
        determine_rotation_dimensions(&self.streams, self.video_settings.selected_track).0
    }

    pub fn height(&self) -> u32 {
        determine_rotation_dimensions(&self.streams, self.video_settings.selected_track).1
    }

    pub fn source_rotation(&self) -> u32 {
        self.current_video_stream()
            .map(get_stream_rotation)
            .unwrap_or(0)
    }

    pub fn master_display(&self) -> Option<&MasteringDisplayData> {
        self.hdr10_streams
            .iter()
            .find(|s| s.index == self.video_settings.selected_track)
            .map(|s| &s.master_display)
    }

    pub fn cll(&self) -> Option<&str> {
        self.hdr10_streams
            .iter()
            .find(|s| s.index == self.video_settings.selected_track)
            .and_then(|s| s.cll.as_deref())
    }

    pub fn color_space(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("color_space"))
            .and_then(Value::as_str)
    }

    pub fn color_primaries(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("color_primaries"))
            .and_then(Value::as_str)
    }

    pub fn color_transfer(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("color_transfer"))
            .and_then(Value::as_str)
    }

    pub fn pix_fmt(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("pix_fmt"))
            .and_then(Value::as_str)
    }

    pub fn chroma_location(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("chroma_location"))
            .and_then(Value::as_str)
    }

    pub fn frame_rate(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("r_frame_rate"))
            .and_then(Value::as_str)
    }

    pub fn average_frame_rate(&self) -> Option<&str> {
        self.current_video_stream()
            .and_then(|s| s.get("avg_frame_rate"))
            .and_then(Value::as_str)
    }

    pub fn sar(&self) -> &str {
        self.current_video_stream()
            .and_then(|s| s.get("sample_aspect_ratio"))
            .and_then(Value::as_str)
            .unwrap_or("1:1")
    }

    pub fn cropped_width(&self) -> u32 {
        match &self.video_settings.crop {
            Some(c) => self.width().saturating_sub(c.left + c.right),
            None => self.width(),
        }
    }

    pub fn cropped_height(&self) -> u32 {
        match &self.video_settings.crop {
            Some(c) => self.height().saturating_sub(c.top + c.bottom),
            None => self.height(),
        }
    }

    pub fn output_dimensions(&self) -> Option<(u32, u32)> {
        let crop = self.video_settings.crop.as_ref();
        compute_output_dimensions(
            self.width(),
            self.height(),
            crop.map(|c| c.top).unwrap_or(0),
            crop.map(|c| c.bottom).unwrap_or(0),
            crop.map(|c| c.left).unwrap_or(0),
            crop.map(|c| c.right).unwrap_or(0),
            self.video_settings.resolution_method,
            self.video_settings.resolution_custom.as_deref(),
        )
    }

    pub fn scale(&self) -> Option<String> {
        self.output_dimensions().map(|(w, h)| format!("{w}:{h}"))
    }

    pub fn fps_display(&self) -> Option<String> {
        let stream = self.current_video_stream()?;
        for key in ["avg_frame_rate", "r_frame_rate"] {
            let Some(rate) = stream.get(key).and_then(Value::as_str) else {
                continue;
            };
            let (num_s, den_s) = match rate.split_once('/') {
                Some((n, d)) => (n, d),
                None => (rate, "1"),
            };
            if let (Ok(num), Ok(den)) = (num_s.parse::<f64>(), den_s.parse::<f64>()) {
                if den > 0.0 {
                    let fps = num / den;
                    if fps > 0.0 {
                        let s = format!("{fps:.3}");
                        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
                        return Some(format!("{trimmed} fps"));
                    }
                }
            }
        }
        None
    }

    pub fn chroma_subsampling(&self) -> Option<&'static str> {
        let fmt = self.pix_fmt()?.to_lowercase();
        if fmt.contains("444") {
            Some("4:4:4")
        } else if fmt.contains("422") {
            Some("4:2:2")
        } else if fmt.contains("420")
            || matches!(fmt.as_str(), "nv12" | "nv12m" | "nv21" | "p010le")
        {
            Some("4:2:0")
        } else if fmt.contains("411") {
            Some("4:1:1")
        } else if fmt.contains("410") {
            Some("4:1:0")
        } else if fmt.contains("440") {
            Some("4:4:0")
        } else {
            None
        }
    }

    pub fn hdr_type(&self) -> &'static str {
        if !self.hdr10_plus.is_empty() {
            "HDR10+"
        } else if !self.hdr10_streams.is_empty() || self.color_transfer() == Some("smpte2084") {
            "HDR10"
        } else if self.color_transfer() == Some("arib-std-b67") {
            "HLG"
        } else {
            "SDR"
        }
    }

    /// Length of the selected trim range in seconds (for progress/ETA calculations).
    pub fn trim_duration(&self) -> f64 {
        let end = if self.video_settings.end_time > 0.0 {
            self.video_settings.end_time
        } else {
            self.duration
        };
        (end - self.video_settings.start_time).max(0.0)
    }

    /// Refresh identity (uuid + work_path) when `keep_source_after_encode` is enabled.
    pub fn refresh_identity(&mut self, new_work_path: PathBuf) {
        self.work_path = new_work_path;
        self.uuid = Uuid::new_v4().to_string();
    }
}

/// Compute final output width and height after crop + scale + rounding.
///
/// Auto-calculated dimension snaps to the nearest multiple of 8 (or of `N` for custom `w:-N` / `-N:h`).
#[allow(clippy::too_many_arguments)]
pub fn compute_output_dimensions(
    source_w: u32,
    source_h: u32,
    crop_top: u32,
    crop_bottom: u32,
    crop_left: u32,
    crop_right: u32,
    method: ResolutionMethod,
    custom: Option<&str>,
) -> Option<(u32, u32)> {
    let cropped_w = source_w.checked_sub(crop_left.saturating_add(crop_right))?;
    let cropped_h = source_h.checked_sub(crop_top.saturating_add(crop_bottom))?;
    if cropped_w == 0 || cropped_h == 0 {
        return None;
    }

    let custom_str = custom?.trim();
    if method == ResolutionMethod::Auto || custom_str.is_empty() {
        return None;
    }

    fn snap(value: f64, multiple: u32) -> u32 {
        let m = multiple.max(1) as f64;
        let rounded = ((value + m / 2.0) / m).floor() * m;
        (rounded as u32).max(multiple.max(1))
    }

    match method {
        ResolutionMethod::Auto => None,
        ResolutionMethod::Custom => {
            let (ws, hs) = custom_str.split_once(':')?;
            let w: i32 = ws.trim().parse().ok()?;
            let h: i32 = hs.trim().parse().ok()?;
            if w > 0 && h > 0 {
                Some((w as u32, h as u32))
            } else if w > 0 && h < 0 {
                let multiple = h.unsigned_abs();
                let calc_h = (cropped_h as f64) * (w as f64) / (cropped_w as f64);
                Some((w as u32, snap(calc_h, multiple)))
            } else if h > 0 && w < 0 {
                let multiple = w.unsigned_abs();
                let calc_w = (cropped_w as f64) * (h as f64) / (cropped_h as f64);
                Some((snap(calc_w, multiple), h as u32))
            } else {
                None
            }
        }
        ResolutionMethod::Width => {
            let pixels: u32 = custom_str.parse().ok()?;
            if pixels == 0 {
                return None;
            }
            let calc_h = (cropped_h as f64) * (pixels as f64) / (cropped_w as f64);
            Some((pixels, snap(calc_h, 8)))
        }
        ResolutionMethod::Height => {
            let pixels: u32 = custom_str.parse().ok()?;
            if pixels == 0 {
                return None;
            }
            let calc_w = (cropped_w as f64) * (pixels as f64) / (cropped_h as f64);
            Some((snap(calc_w, 8), pixels))
        }
        ResolutionMethod::LongEdge => {
            let pixels: u32 = custom_str.parse().ok()?;
            if pixels == 0 {
                return None;
            }
            if cropped_w >= cropped_h {
                let calc_h = (cropped_h as f64) * (pixels as f64) / (cropped_w as f64);
                Some((pixels, snap(calc_h, 8)))
            } else {
                let calc_w = (cropped_w as f64) * (pixels as f64) / (cropped_h as f64);
                Some((snap(calc_w, 8), pixels))
            }
        }
    }
}
