use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::models::profiles::Profile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Onyx,
    Dark,
    Light,
}

impl Theme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Theme::Onyx => "onyx",
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }
}

fn default_max_concurrent_jobs() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: String,
    pub config_path: PathBuf,
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
    pub hdr10plus_parser: Option<PathBuf>,
    pub nvencc: Option<PathBuf>,
    pub qsvencc: Option<PathBuf>,
    pub vceencc: Option<PathBuf>,
    pub gifski: Option<PathBuf>,
    pub work_path: PathBuf,
    pub source_directory: Option<PathBuf>,
    pub output_directory: Option<PathBuf>,
    pub output_name_format: String,
    pub theme: Theme,
    pub language: String,
    pub minimize_to_tray: bool,
    pub logging_level: String,
    pub opencl_support: Option<bool>,
    pub prefer_cuda_pipeline: Option<bool>,
    pub disable_deinterlace_check: bool,
    pub disable_cover_extraction: bool,
    pub keep_source_after_encode: bool,
    pub enable_history: bool,
    pub history_max_items: usize,
    pub show_complete_message: bool,
    pub show_error_message: bool,
    pub play_complete_sound: bool,
    pub sticky_tabs: bool,
    pub auto_crop: bool,
    pub use_sane_audio: bool,
    pub sane_audio_selection: Vec<String>,
    pub ffmpeg_channel: String,
    pub pgs_ocr_enabled: bool,
    pub tesseract_path: Option<PathBuf>,
    pub check_updates_on_startup: bool,
    #[serde(default = "default_max_concurrent_jobs")]
    pub max_concurrent_jobs: usize,
    #[serde(default)]
    pub last_encoder: Option<String>,
    #[serde(default)]
    pub saved_encoder_settings:
        std::collections::BTreeMap<String, crate::models::encoders::EncoderSettings>,
    pub selected_profile: String,
    pub profiles: std::collections::BTreeMap<String, Profile>,
}

impl Default for Config {
    fn default() -> Self {
        let mut profiles = std::collections::BTreeMap::new();
        profiles.insert("Standard Profile".to_string(), Profile::default());
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            config_path: default_config_path(false),
            ffmpeg: find_ffmpeg_file("ffmpeg"),
            ffprobe: find_ffmpeg_file("ffprobe"),
            hdr10plus_parser: find_hdr10plus_tool(),
            nvencc: find_ffmpeg_file("NVEncC64"),
            qsvencc: find_ffmpeg_file("QSVEncC64"),
            vceencc: find_ffmpeg_file("VCEEncC64"),
            gifski: find_ffmpeg_file("gifski"),
            work_path: default_data_dir().join("work"),
            source_directory: None,
            output_directory: None,
            output_name_format: "{source}-rustflix-{rand_4}".to_string(),
            theme: Theme::Onyx,
            language: "en".to_string(),
            minimize_to_tray: false,
            logging_level: "INFO".to_string(),
            opencl_support: None,
            prefer_cuda_pipeline: None,
            disable_deinterlace_check: false,
            disable_cover_extraction: false,
            keep_source_after_encode: false,
            enable_history: true,
            history_max_items: 100,
            show_complete_message: true,
            show_error_message: true,
            play_complete_sound: false,
            sticky_tabs: false,
            auto_crop: false,
            use_sane_audio: true,
            sane_audio_selection: vec![
                "aac".to_string(),
                "libfdk_aac".to_string(),
                "libopus".to_string(),
                "opus".to_string(),
                "ac3".to_string(),
                "eac3".to_string(),
                "flac".to_string(),
                "libvorbis".to_string(),
                "libmp3lame".to_string(),
                "truehd".to_string(),
            ],
            selected_profile: "Standard Profile".to_string(),
            ffmpeg_channel: "latest".to_string(),
            pgs_ocr_enabled: false,
            tesseract_path: find_ffmpeg_file("tesseract"),
            check_updates_on_startup: false,
            max_concurrent_jobs: default_max_concurrent_jobs(),
            last_encoder: None,
            saved_encoder_settings: std::collections::BTreeMap::new(),
            profiles,
        }
    }
}

impl Config {
    /// Load configuration from disk if it exists, otherwise return defaults with env overrides applied.
    pub fn load(portable_mode: bool) -> Result<Self> {
        let path = default_config_path(portable_mode);
        let mut config = if path.exists() {
            let content = fs::read_to_string(&path)?;
            let mut parsed: Config = serde_yaml::from_str(&content)?;
            parsed.config_path = path;
            parsed
        } else {
            Self {
                config_path: path,
                ..Self::default()
            }
        };

        config.apply_env_overrides();
        config.max_concurrent_jobs = config.max_concurrent_jobs.clamp(1, 4);
        if config.profiles.is_empty() {
            config
                .profiles
                .insert("Standard Profile".to_string(), Profile::default());
        }
        if !config.profiles.contains_key(&config.selected_profile) {
            if let Some(first) = config.profiles.keys().next().cloned() {
                config.selected_profile = first;
            }
        }
        Ok(config)
    }

    /// Save configuration atomically to `self.config_path`.
    pub fn save(&self) -> Result<()> {
        if let Some(parent) = self.config_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let yaml = serde_yaml::to_string(self)?;
        let parent = self
            .config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        use std::io::Write;
        tmp.write_all(yaml.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.config_path).map_err(|e| e.error)?;
        Ok(())
    }

    /// Apply `FF_FFMPEG`, `FF_FFPROBE`, `FF_HDR10PLUS` environment overrides and re-discover missing paths.
    pub fn apply_env_overrides(&mut self) {
        if let Ok(val) = env::var("FF_FFMPEG") {
            let p = PathBuf::from(val);
            if p.exists() {
                self.ffmpeg = Some(p);
            }
        }
        if let Ok(val) = env::var("FF_FFPROBE") {
            let p = PathBuf::from(val);
            if p.exists() {
                self.ffprobe = Some(p);
            }
        }
        if let Ok(val) = env::var("FF_HDR10PLUS") {
            let p = PathBuf::from(val);
            if p.exists() {
                self.hdr10plus_parser = Some(p);
            }
        }
        if self.ffmpeg.as_ref().map(|p| !p.exists()).unwrap_or(true) {
            self.ffmpeg = find_ffmpeg_file("ffmpeg");
        }
        if self.ffprobe.as_ref().map(|p| !p.exists()).unwrap_or(true) {
            self.ffprobe = find_ffmpeg_file("ffprobe");
        }
        if self
            .hdr10plus_parser
            .as_ref()
            .map(|p| !p.exists())
            .unwrap_or(true)
        {
            self.hdr10plus_parser = find_hdr10plus_tool();
        }
        if self.nvencc.as_ref().map(|p| !p.exists()).unwrap_or(true) {
            self.nvencc = find_ffmpeg_file("NVEncC64");
        }
        if self.qsvencc.as_ref().map(|p| !p.exists()).unwrap_or(true) {
            self.qsvencc = find_ffmpeg_file("QSVEncC64");
        }
        if self.vceencc.as_ref().map(|p| !p.exists()).unwrap_or(true) {
            self.vceencc = find_ffmpeg_file("VCEEncC64");
        }
        if self.gifski.as_ref().map(|p| !p.exists()).unwrap_or(true) {
            self.gifski = find_ffmpeg_file("gifski");
        }
        if self
            .tesseract_path
            .as_ref()
            .map(|p| !p.exists())
            .unwrap_or(true)
        {
            self.tesseract_path = find_ffmpeg_file("tesseract");
        }
        self.max_concurrent_jobs = self.max_concurrent_jobs.clamp(1, 4);
    }

    pub fn active_profile(&self) -> Profile {
        self.profiles
            .get(&self.selected_profile)
            .cloned()
            .unwrap_or_default()
    }

    pub fn data_dir(&self) -> PathBuf {
        self.config_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(default_data_dir)
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir().join("logs")
    }

    pub fn queue_file(&self) -> PathBuf {
        self.data_dir().join("queue.yaml")
    }

    pub fn history_file(&self) -> PathBuf {
        self.data_dir().join("history.json")
    }

    pub fn ffmpeg_executable(&self) -> String {
        self.ffmpeg
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "ffmpeg".to_string())
    }

    pub fn ffprobe_executable(&self) -> String {
        self.ffprobe
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "ffprobe".to_string())
    }
}

/// Information discovered from the local FFmpeg / FFprobe installation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnvironmentInfo {
    pub ffmpeg_found: bool,
    pub ffprobe_found: bool,
    pub ffmpeg_version: String,
    pub ffprobe_version: String,
    pub libavcodec_version: u32,
    pub ffmpeg_config: Vec<String>,
    pub video_encoders: Vec<String>,
    pub audio_encoders: Vec<String>,
    pub opencl_support: bool,
    #[serde(default)]
    pub gpus: Vec<crate::gpu_detect::GpuInfo>,
    #[serde(default)]
    pub has_nvidia_gpu: bool,
    #[serde(default)]
    pub supports_dual_nvenc: bool,
    #[serde(default)]
    pub cuda_runtime_ok: bool,
    pub error_message: Option<String>,
}

impl EnvironmentInfo {
    pub fn has_ffmpeg_encoder(&self, requires: &str) -> bool {
        if self.ffmpeg_config.iter().any(|c| c == requires) {
            return true;
        }
        let search = match requires {
            "cuda-llvm" => "nvenc",
            other => other,
        };
        self.video_encoders.iter().any(|e| e.contains(search))
    }

    /// True if FFmpeg exposes CUDA/NVDEC/NVENC acceleration.
    pub fn has_cuda(&self) -> bool {
        self.cuda_runtime_ok
            || (self.has_nvidia_gpu
                && (self.ffmpeg_config.iter().any(|f| {
                    matches!(
                        f.as_str(),
                        "cuda" | "cuvid" | "cuda-llvm" | "nvdec" | "nvenc"
                    )
                }) || self.video_encoders.iter().any(|e| e.ends_with("_nvenc"))))
    }
}

pub fn default_data_dir() -> PathBuf {
    ProjectDirs::from("", "", "RustFlix")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Directory where RustFlix stores managed/downloaded external tools.
pub fn managed_tools_dir() -> PathBuf {
    default_data_dir().join("tools")
}

pub fn default_config_path(portable_mode: bool) -> PathBuf {
    if let Ok(custom) = env::var("FF_CONFIG") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    if portable_mode || Path::new("rustflix.yaml").exists() {
        return PathBuf::from("rustflix.yaml");
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("rustflix.yaml");
            if portable.exists() {
                return portable;
            }
        }
    }
    default_data_dir().join("rustflix.yaml")
}

/// Find an executable (`ffmpeg`, `ffprobe`, etc.) using env override, managed tools dir, `PATH`, and common WinGet dirs.
pub fn find_ffmpeg_file(name: &str) -> Option<PathBuf> {
    let env_key = format!("FF_{}", name.to_uppercase());
    if let Ok(val) = env::var(&env_key) {
        let p = PathBuf::from(val);
        if p.exists() {
            return Some(p);
        }
    }
    if let Some(p) = find_in_dir(&managed_tools_dir(), name) {
        return Some(p);
    }
    if let Some(p) = find_in_path(name) {
        return Some(p);
    }
    find_in_winget(name)
}

pub fn find_hdr10plus_tool() -> Option<PathBuf> {
    if let Ok(val) = env::var("FF_HDR10PLUS") {
        let p = PathBuf::from(val);
        if p.exists() {
            return Some(p);
        }
    }
    if let Some(p) = find_in_dir(&managed_tools_dir(), "hdr10plus_tool") {
        return Some(p);
    }
    if let Some(p) = find_in_path("hdr10plus_tool") {
        return Some(p);
    }
    find_in_winget("hdr10plus_tool")
}

fn executable_candidates(name: &str) -> Vec<String> {
    if cfg!(windows) {
        if name.to_lowercase().ends_with(".exe") {
            vec![name.to_string()]
        } else {
            vec![format!("{name}.exe"), name.to_string()]
        }
    } else {
        vec![name.to_string()]
    }
}

fn find_in_dir(dir: &Path, name: &str) -> Option<PathBuf> {
    for cand in executable_candidates(name) {
        let full = dir.join(cand);
        if full.is_file() {
            return Some(full);
        }
    }
    None
}

fn find_in_winget(name: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let local_app_data = env::var_os("LOCALAPPDATA")?;
        let winget_dir = PathBuf::from(local_app_data)
            .join("Microsoft")
            .join("WinGet");
        if let Some(p) = find_in_dir(&winget_dir.join("Links"), name) {
            return Some(p);
        }
        let packages_dir = winget_dir.join("Packages");
        if packages_dir.is_dir() {
            let candidates = executable_candidates(name);
            return search_dir_recursive(&packages_dir, &candidates, 4);
        }
        None
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        None
    }
}

#[cfg(windows)]
fn search_dir_recursive(dir: &Path, candidates: &[String], max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                if candidates.iter().any(|c| fname.eq_ignore_ascii_case(c)) {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = search_dir_recursive(&path, candidates, max_depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        if let Some(full) = find_in_dir(&dir, name) {
            return Some(full);
        }
    }
    None
}
