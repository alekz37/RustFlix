use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub vendor: GpuVendor,
    pub vram_mib: Option<u64>,
    pub driver_version: Option<String>,
    /// True for Ada/Blackwell NVIDIA GPUs (RTX 4070 Ti / 4080 / 4090 / 50xx) that feature Dual NVENC.
    pub supports_dual_nvenc: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GpuVendor {
    Nvidia,
    Intel,
    Amd,
    #[default]
    Unknown,
}

fn hidden_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Heuristic check for NVIDIA Dual NVENC hardware (RTX 4070 Ti / 4080 / 4090 / 50xx / Ada workstation).
pub fn is_dual_nvenc_gpu(name: &str) -> bool {
    let upper = name.to_uppercase();
    if !upper.contains("NVIDIA") && !upper.contains("RTX") {
        return false;
    }
    [
        "4070 TI",
        "4080",
        "4090",
        "5070 TI",
        "5080",
        "5090",
        "L40",
        "RTX 6000 ADA",
        "RTX 5000 ADA",
        "RTX 4500 ADA",
    ]
    .iter()
    .any(|model| upper.contains(model))
}

/// Detect installed GPUs using `nvidia-smi` (fast, no console window).
pub fn detect_gpus() -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    if let Ok(out) = hidden_cmd("nvidia-smi")
        .args([
            "--query-gpu=name,driver_version,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let parts: Vec<&str> = line.split(',').map(str::trim).collect();
                if let Some(name) = parts.first().filter(|s| !s.is_empty()) {
                    let driver_version = parts
                        .get(1)
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string());
                    let vram_mib = parts.get(2).and_then(|s| s.parse::<u64>().ok());
                    gpus.push(GpuInfo {
                        name: name.to_string(),
                        vendor: GpuVendor::Nvidia,
                        vram_mib,
                        driver_version,
                        supports_dual_nvenc: is_dual_nvenc_gpu(name),
                    });
                }
            }
        }
    }
    gpus
}

/// Returns true if any detected NVIDIA GPU supports Dual NVENC (`--split-enc auto`).
pub fn has_dual_nvenc(gpus: &[GpuInfo]) -> bool {
    gpus.iter().any(|g| g.supports_dual_nvenc)
}
