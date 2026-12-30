use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{find_ffmpeg_file, find_hdr10plus_tool, managed_tools_dir, Config};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolId {
    Ffmpeg,
    Ffprobe,
    Hdr10PlusTool,
    NVEncC,
    QSVEncC,
    VCEEncC,
    Gifski,
}

impl ToolId {
    pub fn display_name(&self) -> &'static str {
        match self {
            ToolId::Ffmpeg => "FFmpeg",
            ToolId::Ffprobe => "FFprobe",
            ToolId::Hdr10PlusTool => "hdr10plus_tool",
            ToolId::NVEncC => "NVEncC",
            ToolId::QSVEncC => "QSVEncC",
            ToolId::VCEEncC => "VCEEncC",
            ToolId::Gifski => "gifski",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ToolId::Ffmpeg => "Core video and audio encoding engine",
            ToolId::Ffprobe => "Media stream, codec, and HDR metadata analyzer",
            ToolId::Hdr10PlusTool => "Optional parser for HDR10+ dynamic metadata (HEVC)",
            ToolId::NVEncC => "Optional NVIDIA hardware encoder CLI by rigaya",
            ToolId::QSVEncC => "Optional Intel QuickSync hardware encoder CLI by rigaya",
            ToolId::VCEEncC => "Optional AMD VCE hardware encoder CLI by rigaya",
            ToolId::Gifski => "Optional high-quality GIF encoder",
        }
    }

    pub fn is_required(&self) -> bool {
        match self {
            ToolId::Ffmpeg | ToolId::Ffprobe => true,
            ToolId::Hdr10PlusTool
            | ToolId::NVEncC
            | ToolId::QSVEncC
            | ToolId::VCEEncC
            | ToolId::Gifski => false,
        }
    }

    pub fn install_group(&self) -> &'static str {
        match self {
            ToolId::Ffmpeg | ToolId::Ffprobe => "FFmpeg Suite",
            ToolId::Hdr10PlusTool => "HDR10+ Tool",
            ToolId::NVEncC => "NVEncC",
            ToolId::QSVEncC => "QSVEncC",
            ToolId::VCEEncC => "VCEEncC",
            ToolId::Gifski => "gifski",
        }
    }

    fn exe_name(&self) -> &'static str {
        match self {
            ToolId::Ffmpeg => {
                if cfg!(windows) {
                    "ffmpeg.exe"
                } else {
                    "ffmpeg"
                }
            }
            ToolId::Ffprobe => {
                if cfg!(windows) {
                    "ffprobe.exe"
                } else {
                    "ffprobe"
                }
            }
            ToolId::Hdr10PlusTool => {
                if cfg!(windows) {
                    "hdr10plus_tool.exe"
                } else {
                    "hdr10plus_tool"
                }
            }
            ToolId::NVEncC => {
                if cfg!(windows) {
                    "NVEncC64.exe"
                } else {
                    "nvencc"
                }
            }
            ToolId::QSVEncC => {
                if cfg!(windows) {
                    "QSVEncC64.exe"
                } else {
                    "qsvencc"
                }
            }
            ToolId::VCEEncC => {
                if cfg!(windows) {
                    "VCEEncC64.exe"
                } else {
                    "vceencc"
                }
            }
            ToolId::Gifski => {
                if cfg!(windows) {
                    "gifski.exe"
                } else {
                    "gifski"
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ToolStatus {
    pub id: ToolId,
    pub installed: bool,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub required: bool,
    pub description: &'static str,
}

/// Compute and verify a file's SHA-256 digest on Windows via PowerShell `Get-FileHash`.
#[cfg(windows)]
pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), String> {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; (Get-FileHash -Path '{}' -Algorithm SHA256).Hash",
        ps_escape(&path.to_string_lossy())
    );
    let actual = run_powershell(&script)?
        .trim()
        .to_lowercase();
    let expected = expected_hex.trim().to_lowercase();
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for '{}': expected {expected}, got {actual}",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn verify_file_sha256(_path: &Path, _expected_hex: &str) -> Result<(), String> {
    Ok(())
}

pub fn tools_dir() -> PathBuf {
    managed_tools_dir()
}

pub fn check_all_tools(config: &Config) -> Vec<ToolStatus> {
    [
        ToolId::Ffmpeg,
        ToolId::Ffprobe,
        ToolId::Hdr10PlusTool,
        ToolId::NVEncC,
        ToolId::QSVEncC,
        ToolId::VCEEncC,
        ToolId::Gifski,
    ]
    .into_iter()
    .map(|id| check_tool(id, config))
    .collect()
}

fn check_tool(id: ToolId, config: &Config) -> ToolStatus {
    let configured = match id {
        ToolId::Ffmpeg => config.ffmpeg.as_ref(),
        ToolId::Ffprobe => config.ffprobe.as_ref(),
        ToolId::Hdr10PlusTool => config.hdr10plus_parser.as_ref(),
        ToolId::NVEncC => config.nvencc.as_ref(),
        ToolId::QSVEncC => config.qsvencc.as_ref(),
        ToolId::VCEEncC => config.vceencc.as_ref(),
        ToolId::Gifski => config.gifski.as_ref(),
    };

    let path = configured
        .filter(|p| p.is_file())
        .cloned()
        .or_else(|| match id {
            ToolId::Ffmpeg => find_ffmpeg_file("ffmpeg"),
            ToolId::Ffprobe => find_ffmpeg_file("ffprobe"),
            ToolId::Hdr10PlusTool => find_hdr10plus_tool(),
            ToolId::NVEncC => find_ffmpeg_file("NVEncC64"),
            ToolId::QSVEncC => find_ffmpeg_file("QSVEncC64"),
            ToolId::VCEEncC => find_ffmpeg_file("VCEEncC64"),
            ToolId::Gifski => find_ffmpeg_file("gifski"),
        });

    let version = path.as_deref().and_then(|p| probe_tool_version(id, p));

    ToolStatus {
        id,
        installed: path.is_some(),
        path,
        version,
        required: id.is_required(),
        description: id.description(),
    }
}

fn new_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn probe_tool_version(id: ToolId, path: &Path) -> Option<String> {
    let arg = match id {
        ToolId::Ffmpeg | ToolId::Ffprobe => "-version",
        ToolId::Hdr10PlusTool
        | ToolId::NVEncC
        | ToolId::QSVEncC
        | ToolId::VCEEncC
        | ToolId::Gifski => "--version",
    };

    let output = new_command(&path.to_string_lossy())
        .arg(arg)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let stdout_text = String::from_utf8_lossy(&output.stdout);
    let stderr_text = String::from_utf8_lossy(&output.stderr);
    let text = if stdout_text.trim().is_empty() {
        stderr_text.as_ref()
    } else {
        stdout_text.as_ref()
    };
    let first_line = text.lines().find(|l| !l.trim().is_empty())?.trim();

    match id {
        ToolId::Ffmpeg | ToolId::Ffprobe => first_line
            .split_whitespace()
            .nth(2)
            .map(ToString::to_string)
            .or_else(|| Some(first_line.to_string())),
        ToolId::Hdr10PlusTool => Some(
            first_line
                .strip_prefix("hdr10plus_tool ")
                .unwrap_or(first_line)
                .trim()
                .to_string(),
        ),
        ToolId::NVEncC | ToolId::QSVEncC | ToolId::VCEEncC => Some(
            first_line
                .split_whitespace()
                .find(|tok| tok.chars().next().is_some_and(|c| c.is_ascii_digit()))
                .unwrap_or(first_line)
                .to_string(),
        ),
        ToolId::Gifski => Some(
            first_line
                .strip_prefix("gifski ")
                .unwrap_or(first_line)
                .trim()
                .to_string(),
        ),
    }
}

pub fn install_tool<F>(tool: ToolId, target_dir: &Path, mut on_log: F) -> Result<PathBuf, String>
where
    F: FnMut(String),
{
    match tool {
        ToolId::Ffmpeg => install_ffmpeg_suite(target_dir, on_log).map(|(ffmpeg, _)| ffmpeg),
        ToolId::Ffprobe => install_ffmpeg_suite(target_dir, on_log).map(|(_, ffprobe)| ffprobe),
        ToolId::Hdr10PlusTool => install_hdr10plus_tool(target_dir, &mut on_log),
        ToolId::NVEncC => {
            install_github_tool(ToolId::NVEncC, "rigaya/NVEnc", "x64", target_dir, &mut on_log)
        }
        ToolId::QSVEncC => {
            install_github_tool(ToolId::QSVEncC, "rigaya/QSVEnc", "x64", target_dir, &mut on_log)
        }
        ToolId::VCEEncC => {
            install_github_tool(ToolId::VCEEncC, "rigaya/VCEEnc", "x64", target_dir, &mut on_log)
        }
        ToolId::Gifski => {
            install_github_tool(ToolId::Gifski, "ImageOptim/gifski", "win", target_dir, &mut on_log)
        }
    }
}

pub fn install_ffmpeg_suite<F>(
    target_dir: &Path,
    on_log: F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(String),
{
    install_ffmpeg_suite_for_channel(target_dir, FfmpegChannel::Latest, on_log)
}

pub fn install_ffmpeg_suite_for_channel<F>(
    target_dir: &Path,
    channel: FfmpegChannel,
    mut on_log: F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(String),
{
    #[cfg(not(windows))]
    {
        let _ = (target_dir, channel, &mut on_log);
        Err(
            "Automatic FFmpeg installation is currently supported on Windows only. \
             Please install ffmpeg and ffprobe using your system package manager \
             (e.g. apt, dnf, pacman, or brew)."
                .to_string(),
        )
    }

    #[cfg(windows)]
    {
        install_ffmpeg_suite_windows(target_dir, channel, &mut on_log)
    }
}

#[cfg(windows)]
fn install_ffmpeg_suite_windows<F>(
    target_dir: &Path,
    channel: FfmpegChannel,
    on_log: &mut F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(String),
{
    fs::create_dir_all(target_dir).map_err(|e| {
        format!(
            "Failed to create tools directory '{}': {e}",
            target_dir.display()
        )
    })?;

    let btbn = (
        "BtbN GPL (with libx265/HDR10+)",
        "https://github.com/BtbN/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip",
    );
    let gyan = (
        "gyan.dev Essentials (Stable)",
        "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
    );
    let sources = match channel {
        FfmpegChannel::Stable => [gyan, btbn],
        FfmpegChannel::Latest => [btbn, gyan],
    };

    let mut last_err = String::new();

    for (label, url) in sources {
        match download_and_extract_ffmpeg(label, url, target_dir, on_log) {
            Ok(paths) => return Ok(paths),
            Err(e) => {
                on_log(format!("Download from {label} failed: {e}"));
                last_err = e;
            }
        }
    }

    on_log("Trying fallback installation via winget (Gyan.FFmpeg)...".to_string());
    match run_winget_ffmpeg(on_log) {
        Ok(paths) => Ok(paths),
        Err(winget_err) => Err(format!(
            "FFmpeg installation failed. Direct download error: {last_err}. WinGet fallback error: {winget_err}"
        )),
    }
}

#[cfg(windows)]
fn download_and_extract_ffmpeg<F>(
    label: &str,
    url: &str,
    target_dir: &Path,
    on_log: &mut F,
) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(String),
{
    let temp = tempfile::tempdir().map_err(|e| format!("Failed to create temp directory: {e}"))?;
    let zip_path = temp.path().join("ffmpeg.zip");
    let extract_dir = temp.path().join("extract");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create extraction directory: {e}"))?;

    on_log(format!("Downloading FFmpeg suite from {label}..."));
    download_file_with_fallback(url, &zip_path, on_log)?;

    on_log("Extracting FFmpeg archive...".to_string());
    ps_extract_zip(&zip_path, &extract_dir)?;

    let src_ffmpeg = find_file_recursive(&extract_dir, "ffmpeg.exe")
        .ok_or_else(|| "ffmpeg.exe not found inside downloaded archive".to_string())?;
    let src_ffprobe = find_file_recursive(&extract_dir, "ffprobe.exe")
        .ok_or_else(|| "ffprobe.exe not found inside downloaded archive".to_string())?;

    let dst_ffmpeg = target_dir.join(ToolId::Ffmpeg.exe_name());
    let dst_ffprobe = target_dir.join(ToolId::Ffprobe.exe_name());

    on_log(format!("Installing binaries into {}...", target_dir.display()));
    fs::copy(&src_ffmpeg, &dst_ffmpeg)
        .map_err(|e| format!("Failed to copy ffmpeg.exe to '{}': {e}", dst_ffmpeg.display()))?;
    fs::copy(&src_ffprobe, &dst_ffprobe)
        .map_err(|e| format!("Failed to copy ffprobe.exe to '{}': {e}", dst_ffprobe.display()))?;

    let ffmpeg_ver = probe_tool_version(ToolId::Ffmpeg, &dst_ffmpeg)
        .ok_or_else(|| "Installed ffmpeg.exe failed verification (-version)".to_string())?;
    let ffprobe_ver = probe_tool_version(ToolId::Ffprobe, &dst_ffprobe)
        .ok_or_else(|| "Installed ffprobe.exe failed verification (-version)".to_string())?;

    on_log(format!(
        "Verified FFmpeg {ffmpeg_ver} and FFprobe {ffprobe_ver}."
    ));
    Ok((dst_ffmpeg, dst_ffprobe))
}

#[cfg(windows)]
fn run_winget_ffmpeg<F>(on_log: &mut F) -> Result<(PathBuf, PathBuf), String>
where
    F: FnMut(String),
{
    let output = new_command("winget")
        .args([
            "install",
            "--id",
            "Gyan.FFmpeg",
            "-e",
            "--accept-source-agreements",
            "--accept-package-agreements",
        ])
        .output()
        .map_err(|e| format!("Failed to launch winget: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "winget exited with {:?}: {} {}",
            output.status.code(),
            stdout.trim(),
            stderr.trim()
        ));
    }

    on_log("WinGet finished installing Gyan.FFmpeg. Scanning for binaries...".to_string());
    let ffmpeg = find_ffmpeg_file("ffmpeg")
        .ok_or_else(|| "ffmpeg.exe could not be located after winget installation".to_string())?;
    let ffprobe = find_ffmpeg_file("ffprobe")
        .ok_or_else(|| "ffprobe.exe could not be located after winget installation".to_string())?;

    on_log(format!(
        "Found FFmpeg at {} and FFprobe at {}.",
        ffmpeg.display(),
        ffprobe.display()
    ));
    Ok((ffmpeg, ffprobe))
}

fn install_hdr10plus_tool<F>(target_dir: &Path, on_log: &mut F) -> Result<PathBuf, String>
where
    F: FnMut(String),
{
    #[cfg(not(windows))]
    {
        let _ = (target_dir, on_log);
        Err(
            "Automatic hdr10plus_tool installation is currently supported on Windows only. \
             Please download it from https://github.com/quietvoid/hdr10plus_tool/releases."
                .to_string(),
        )
    }

    #[cfg(windows)]
    {
        install_hdr10plus_tool_windows(target_dir, on_log)
    }
}

#[cfg(windows)]
fn install_hdr10plus_tool_windows<F>(target_dir: &Path, on_log: &mut F) -> Result<PathBuf, String>
where
    F: FnMut(String),
{
    fs::create_dir_all(target_dir).map_err(|e| {
        format!(
            "Failed to create tools directory '{}': {e}",
            target_dir.display()
        )
    })?;

    on_log("Resolving latest hdr10plus_tool release from GitHub...".to_string());
    let url = resolve_latest_hdr10plus_asset_url(on_log)?;

    let temp = tempfile::tempdir().map_err(|e| format!("Failed to create temp directory: {e}"))?;
    let zip_path = temp.path().join("hdr10plus_tool.zip");
    let extract_dir = temp.path().join("extract");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create extraction directory: {e}"))?;

    on_log(format!("Downloading hdr10plus_tool from {url}..."));
    download_file_with_fallback(&url, &zip_path, on_log)?;

    on_log("Extracting hdr10plus_tool archive...".to_string());
    ps_extract_zip(&zip_path, &extract_dir)?;

    let src = find_file_recursive(&extract_dir, "hdr10plus_tool.exe")
        .ok_or_else(|| "hdr10plus_tool.exe not found inside downloaded archive".to_string())?;
    let dst = target_dir.join(ToolId::Hdr10PlusTool.exe_name());

    on_log(format!("Installing hdr10plus_tool into {}...", target_dir.display()));
    fs::copy(&src, &dst).map_err(|e| {
        format!(
            "Failed to copy hdr10plus_tool.exe to '{}': {e}",
            dst.display()
        )
    })?;

    let ver = probe_tool_version(ToolId::Hdr10PlusTool, &dst)
        .ok_or_else(|| "Installed hdr10plus_tool.exe failed verification (--version)".to_string())?;
    on_log(format!("Verified hdr10plus_tool {ver}."));
    Ok(dst)
}

fn install_github_tool<F>(
    tool: ToolId,
    repo: &str,
    preferred_hint: &str,
    target_dir: &Path,
    on_log: &mut F,
) -> Result<PathBuf, String>
where
    F: FnMut(String),
{
    #[cfg(not(windows))]
    {
        let _ = (preferred_hint, target_dir, on_log);
        Err(format!(
            "Automatic {} installation is currently supported on Windows only. \
             Please download it from https://github.com/{repo}/releases.",
            tool.display_name()
        ))
    }

    #[cfg(windows)]
    {
        install_github_tool_windows(tool, repo, preferred_hint, target_dir, on_log)
    }
}

#[cfg(windows)]
fn install_github_tool_windows<F>(
    tool: ToolId,
    repo: &str,
    preferred_hint: &str,
    target_dir: &Path,
    on_log: &mut F,
) -> Result<PathBuf, String>
where
    F: FnMut(String),
{
    fs::create_dir_all(target_dir).map_err(|e| {
        format!(
            "Failed to create tools directory '{}': {e}",
            target_dir.display()
        )
    })?;

    let tool_name = tool.display_name();
    on_log(format!("Resolving latest {tool_name} release from {repo}..."));
    let (asset_name, url) = resolve_github_windows_asset(repo, preferred_hint, on_log)?;

    let temp = tempfile::tempdir().map_err(|e| format!("Failed to create temp directory: {e}"))?;
    let archive_path = temp.path().join(&asset_name);
    let extract_dir = temp.path().join("extract");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create extraction directory: {e}"))?;

    on_log(format!("Downloading {tool_name} ({asset_name}) from {url}..."));
    download_file_with_fallback(&url, &archive_path, on_log)?;

    let lower_name = asset_name.to_lowercase();
    if lower_name.ends_with(".7z") {
        let seven_zip = find_seven_zip_windows().ok_or_else(|| {
            format!(
                "{tool_name} release archive '{asset_name}' requires 7-Zip to extract, \
                 but 7z.exe was not found. Please install 7-Zip (e.g. `winget install 7zip.7zip`) and retry."
            )
        })?;
        on_log(format!("Extracting {asset_name} using {}...", seven_zip.display()));
        let output = new_command(&seven_zip.to_string_lossy())
            .args([
                "x",
                &archive_path.to_string_lossy(),
                &format!("-o{}", extract_dir.to_string_lossy()),
                "-y",
            ])
            .output()
            .map_err(|e| format!("Failed to launch 7-Zip: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "7-Zip extraction failed ({:?}): {}",
                output.status.code(),
                stderr.trim()
            ));
        }
    } else if lower_name.ends_with(".tar.xz") || lower_name.ends_with(".tar.gz") {
        on_log(format!("Extracting {asset_name} using tar..."));
        let output = new_command("tar")
            .args([
                "-xf",
                &archive_path.to_string_lossy(),
                "-C",
                &extract_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("Failed to launch tar: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "tar extraction failed ({:?}): {}",
                output.status.code(),
                stderr.trim()
            ));
        }
    } else if lower_name.ends_with(".zip") {
        on_log(format!("Extracting {asset_name}..."));
        ps_extract_zip(&archive_path, &extract_dir)?;
    } else {
        return Err(format!("Unsupported archive format for {tool_name}: {asset_name}"));
    }

    let exe_name = tool.exe_name();
    let src = find_file_recursive(&extract_dir, exe_name)
        .ok_or_else(|| format!("{exe_name} not found inside downloaded archive '{asset_name}'"))?;
    let dst = target_dir.join(exe_name);

    // For rigaya tools, copy sibling DLLs/files if present in the same directory as the exe.
    if let Some(src_dir) = src.parent() {
        if matches!(tool, ToolId::NVEncC | ToolId::QSVEncC | ToolId::VCEEncC) {
            if let Ok(entries) = fs::read_dir(src_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                            if ext.eq_ignore_ascii_case("dll") {
                                if let Some(fname) = p.file_name() {
                                    let _ = fs::copy(&p, target_dir.join(fname));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    on_log(format!("Installing {exe_name} into {}...", target_dir.display()));
    fs::copy(&src, &dst)
        .map_err(|e| format!("Failed to copy {exe_name} to '{}': {e}", dst.display()))?;

    let ver = probe_tool_version(tool, &dst).unwrap_or_else(|| "unknown".to_string());
    on_log(format!("Verified {tool_name} ({ver})."));
    Ok(dst)
}

#[cfg(windows)]
fn resolve_github_windows_asset<F>(
    repo: &str,
    preferred_hint: &str,
    on_log: &mut F,
) -> Result<(String, String), String>
where
    F: FnMut(String),
{
    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let body = match run_powershell(&format!(
        "$ErrorActionPreference = 'Stop'; \
         [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         (Invoke-WebRequest -Uri '{}' -Headers @{{'User-Agent'='RustFlix'}} -UseBasicParsing -TimeoutSec 20).Content",
        ps_escape(&api_url)
    )) {
        Ok(out) => out,
        Err(ps_err) => {
            on_log(format!("PowerShell GitHub API lookup failed ({ps_err}), trying curl.exe..."));
            let out = new_command("curl.exe")
                .args([
                    "-fsSL",
                    "--retry",
                    "2",
                    "--connect-timeout",
                    "15",
                    "-H",
                    "User-Agent: RustFlix",
                    &api_url,
                ])
                .output()
                .map_err(|e| format!("Failed to launch curl.exe: {e}"))?;
            if !output_success_nonempty(&out) {
                return Err(format!(
                    "Unable to reach GitHub API for {repo}: PowerShell ({ps_err}), curl ({})",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            String::from_utf8_lossy(&out.stdout).into_owned()
        }
    };

    let json: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("Invalid GitHub release JSON for {repo}: {e}"))?;
    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("No assets found in latest release for {repo}"))?;

    let hint_lower = preferred_hint.to_lowercase();
    let is_archive = |name: &str| {
        let l = name.to_lowercase();
        l.ends_with(".zip") || l.ends_with(".7z") || l.ends_with(".tar.xz") || l.ends_with(".tar.gz")
    };
    let is_not_x86 = |name: &str| {
        let l = name.to_lowercase();
        !l.contains("win32") && !l.contains("x86.") && !l.contains("arm64") && !l.contains("linux") && !l.contains("mac")
    };

    let pick = |pred: &dyn Fn(&str) -> bool| -> Option<(String, String)> {
        assets.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            if is_archive(name) && is_not_x86(name) && pred(&name.to_lowercase()) {
                Some((name.to_string(), url.to_string()))
            } else {
                None
            }
        })
    };

    pick(&|n| n.contains(&hint_lower) && n.ends_with(".zip"))
        .or_else(|| pick(&|n| n.contains(&hint_lower) && n.ends_with(".7z")))
        .or_else(|| pick(&|n| n.contains(&hint_lower)))
        .or_else(|| pick(&|n| n.ends_with(".zip")))
        .or_else(|| pick(&|n| n.ends_with(".7z")))
        .or_else(|| pick(&|_| true))
        .ok_or_else(|| format!("No compatible Windows archive asset found in latest release for {repo}"))
}

#[cfg(windows)]
fn resolve_latest_hdr10plus_asset_url<F>(on_log: &mut F) -> Result<String, String>
where
    F: FnMut(String),
{
    let script = concat!(
        "$ErrorActionPreference = 'Stop'; ",
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; ",
        "$rel = Invoke-RestMethod -Uri 'https://api.github.com/repos/quietvoid/hdr10plus_tool/releases/latest' ",
        "-Headers @{ 'User-Agent' = 'RustFlix' } -TimeoutSec 20; ",
        "$asset = $rel.assets | Where-Object { $_.name -like '*x86_64-pc-windows-msvc*.zip' } | Select-Object -First 1; ",
        "if (-not $asset) { $asset = $rel.assets | Where-Object { $_.name -like '*windows*.zip' } | Select-Object -First 1 }; ",
        "if (-not $asset) { throw 'No Windows zip asset found in latest hdr10plus_tool release' }; ",
        "Write-Output $asset.browser_download_url"
    );
    match run_powershell(script) {
        Ok(out) => {
            if let Some(u) = out
                .lines()
                .map(str::trim)
                .find(|l| l.starts_with("https://"))
            {
                return Ok(u.to_string());
            }
            on_log(format!("Unexpected GitHub API output from PowerShell: {out}"));
        }
        Err(ps_err) => {
            on_log(format!("PowerShell TLS 1.2 GitHub lookup failed: {ps_err}"));
        }
    }

    // Fallback 1: curl.exe against GitHub API (avoids PowerShell/.NET TLS stack issues).
    on_log("Trying curl.exe fallback to resolve latest hdr10plus_tool release...".to_string());
    if let Ok(out) = new_command("curl.exe")
        .args([
            "-fsSL",
            "--retry",
            "2",
            "--connect-timeout",
            "15",
            "-H",
            "User-Agent: RustFlix",
            "https://api.github.com/repos/quietvoid/hdr10plus_tool/releases/latest",
        ])
        .output()
    {
        if output_success_nonempty(&out) {
            let body = String::from_utf8_lossy(&out.stdout);
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
                    let chosen = assets
                        .iter()
                        .find(|a| {
                            a.get("name")
                                .and_then(|n| n.as_str())
                                .is_some_and(|n| n.contains("x86_64-pc-windows-msvc") && n.ends_with(".zip"))
                        })
                        .or_else(|| {
                            assets.iter().find(|a| {
                                a.get("name")
                                    .and_then(|n| n.as_str())
                                    .is_some_and(|n| n.to_lowercase().contains("windows") && n.ends_with(".zip"))
                            })
                        });
                    if let Some(url) = chosen
                        .and_then(|a| a.get("browser_download_url"))
                        .and_then(|u| u.as_str())
                    {
                        return Ok(url.to_string());
                    }
                }
            }
        }
    }

    // Fallback 2: resolve tag via HTTP redirect on github.com (bypasses api.github.com rate limit).
    if let Ok(out) = new_command("curl.exe")
        .args([
            "-fsSLI",
            "--connect-timeout",
            "15",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            "https://github.com/quietvoid/hdr10plus_tool/releases/latest",
        ])
        .output()
    {
        if output_success_nonempty(&out) {
            let effective = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if let Some(tag) = effective.rsplit('/').next().filter(|t| !t.is_empty() && *t != "latest") {
                return Ok(format!(
                    "https://github.com/quietvoid/hdr10plus_tool/releases/download/{tag}/hdr10plus_tool-{tag}-x86_64-pc-windows-msvc.zip"
                ));
            }
        }
    }

    Err(
        "Unable to reach GitHub to download hdr10plus_tool (TLS 1.2 + curl fallbacks failed). \
         Check your internet connection, firewall, or proxy settings."
            .to_string(),
    )
}

#[cfg(windows)]
fn output_success_nonempty(out: &std::process::Output) -> bool {
    out.status.success() && !out.stdout.is_empty()
}

#[cfg(windows)]
fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

#[cfg(windows)]
fn download_file_with_fallback<F>(url: &str, out_file: &Path, on_log: &mut F) -> Result<(), String>
where
    F: FnMut(String),
{
    match ps_download(url, out_file) {
        Ok(()) => Ok(()),
        Err(ps_err) => {
            on_log(format!("PowerShell download failed ({ps_err}), trying curl.exe..."));
            curl_download(url, out_file)
                .map_err(|curl_err| format!("PowerShell error: {ps_err}. curl.exe error: {curl_err}"))
        }
    }
}

#[cfg(windows)]
fn curl_download(url: &str, out_file: &Path) -> Result<(), String> {
    let output = new_command("curl.exe")
        .args([
            "-fsSL",
            "--retry",
            "2",
            "--connect-timeout",
            "15",
            "--max-time",
            "600",
            "-o",
            &out_file.to_string_lossy(),
            url,
        ])
        .output()
        .map_err(|e| format!("Failed to launch curl.exe: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "curl.exe exited with {:?}: {}",
            output.status.code(),
            stderr.trim()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn ps_download(url: &str, out_file: &Path) -> Result<(), String> {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
         [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing -TimeoutSec 120",
        ps_escape(url),
        ps_escape(&out_file.to_string_lossy())
    );
    run_powershell(&script).map(|_| ())
}

#[cfg(windows)]
fn ps_extract_zip(zip_file: &Path, dest_dir: &Path) -> Result<(), String> {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
         Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
        ps_escape(&zip_file.to_string_lossy()),
        ps_escape(&dest_dir.to_string_lossy())
    );
    run_powershell(&script).map(|_| ())
}

#[cfg(windows)]
fn run_powershell(script: &str) -> Result<String, String> {
    let output = new_command("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("Failed to launch PowerShell: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "PowerShell failed ({:?}): {} {}",
            output.status.code(),
            stderr.trim(),
            stdout.trim()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(windows)]
fn find_file_recursive(dir: &Path, target_name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if name.eq_ignore_ascii_case(target_name) {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, target_name) {
                return Some(found);
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfmpegChannel {
    Stable,
    Latest,
}

impl FfmpegChannel {
    pub fn from_config(val: &str) -> Self {
        if val.eq_ignore_ascii_case("stable") {
            Self::Stable
        } else {
            Self::Latest
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Latest => "latest",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub body: String,
}

/// Locate 7-Zip on Windows (`PATH` or standard Program Files paths).
pub fn find_seven_zip_windows() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(p) = find_ffmpeg_file("7z") {
            return Some(p);
        }
        for candidate in [
            r"C:\Program Files\7-Zip\7z.exe",
            r"C:\Program Files (x86)\7-Zip\7z.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Query GitHub Releases API for the latest release of `repo` (e.g. `"cdgriffith/FastFlix"`).
pub fn check_latest_github_release(repo: &str) -> Result<Option<ReleaseInfo>, String> {
    #[cfg(windows)]
    {
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let script = format!(
            "$ErrorActionPreference = 'Stop'; \
             $r = Invoke-RestMethod -Uri '{}' -Headers @{{'User-Agent'='RustFlix'}} -TimeoutSec 12; \
             @{{ tag_name = $r.tag_name; html_url = $r.html_url; body = ($r.body | Out-String) }} | ConvertTo-Json -Compress",
            ps_escape(&url)
        );
        let raw = run_powershell(&script)?;
        let val: serde_json::Value =
            serde_json::from_str(raw.trim()).map_err(|e| format!("Invalid release JSON: {e}"))?;
        let tag = val
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if tag.is_empty() {
            return Ok(None);
        }
        Ok(Some(ReleaseInfo {
            tag_name: tag,
            html_url: val
                .get("html_url")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            body: val
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
        }))
    }
    #[cfg(not(windows))]
    {
        let _ = repo;
        Ok(None)
    }
}
