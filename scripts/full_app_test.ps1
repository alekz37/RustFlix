# RustFlix Full Application Test, Benchmark & Release Build Script
# Compatible with Windows PowerShell 5.1+
[CmdletBinding()]
param(
    [switch]$SkipClippy,
    [switch]$SkipBenchmark,
    [switch]$SkipReleaseBuild
)

$ErrorActionPreference = "Continue"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

$Results = New-Object System.Collections.ArrayList

function Add-StepResult {
    param(
        [string]$Name,
        [string]$Status,
        [double]$DurationSec,
        [string]$Details
    )
    [void]$Results.Add([PSCustomObject]@{
        Step     = $Name
        Status   = $Status
        Duration = ("{0:N1}s" -f $DurationSec)
        Details  = $Details
    })
}

function Run-Header {
    param([string]$Title)
    Write-Host ""
    Write-Host "=================================================================" -ForegroundColor Cyan
    Write-Host "  $Title" -ForegroundColor Cyan
    Write-Host "=================================================================" -ForegroundColor Cyan
}

$OverallOk = $true

# ------------------------------------------------------------------
# 1. Cargo Clippy
# ------------------------------------------------------------------
if (-not $SkipClippy) {
    Run-Header "1/4  cargo clippy --workspace --all-targets"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & cargo clippy --workspace --all-targets 2>&1 | ForEach-Object { Write-Host $_ }
    $code = $LASTEXITCODE
    $sw.Stop()
    if ($code -eq 0) {
        Add-StepResult "Clippy" "PASS" $sw.Elapsed.TotalSeconds "Exit code 0"
    } else {
        $OverallOk = $false
        Add-StepResult "Clippy" "FAIL" $sw.Elapsed.TotalSeconds "Exit code $code"
    }
} else {
    Add-StepResult "Clippy" "SKIP" 0 "Skipped via -SkipClippy"
}

# ------------------------------------------------------------------
# 2. Cargo Test (All Workspace Tests incl. real FFmpeg E2E & GUI)
# ------------------------------------------------------------------
Run-Header "2/4  cargo test --workspace"
$sw = [System.Diagnostics.Stopwatch]::StartNew()
& cargo test --workspace 2>&1 | ForEach-Object { Write-Host $_ }
$code = $LASTEXITCODE
$sw.Stop()
if ($code -eq 0) {
    Add-StepResult "Tests" "PASS" $sw.Elapsed.TotalSeconds "All workspace tests passed"
} else {
    $OverallOk = $false
    Add-StepResult "Tests" "FAIL" $sw.Elapsed.TotalSeconds "Exit code $code"
}

# ------------------------------------------------------------------
# 3. Real Performance Benchmark: CPU decode/scale vs Full-VRAM CUDA
# ------------------------------------------------------------------
if (-not $SkipBenchmark) {
    Run-Header "3/4  Benchmark: CPU decode/scale -> NVENC vs Full-VRAM CUDA + Dual NVENC"
    $ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
    if (-not $ffmpeg) {
        Add-StepResult "Benchmark" "SKIP" 0 "ffmpeg not found on PATH"
        Write-Host "ffmpeg not found on PATH; skipping benchmark." -ForegroundColor Yellow
    } else {
        $benchDir = Join-Path $env:TEMP ("rustflix_bench_" + [guid]::NewGuid().ToString("N"))
        New-Item -ItemType Directory -Path $benchDir -Force | Out-Null
        $inputFile = Join-Path $benchDir "bench_1080p60.mp4"
        $totalFrames = 600 # 10 seconds @ 60fps

        try {
            Write-Host "Generating synthetic 1080p60 H.264 clip ($totalFrames frames)..."
            & ffmpeg -hide_banner -loglevel error -y `
                -f lavfi -i "testsrc2=size=1920x1080:rate=60:duration=10" `
                -c:v libx264 -preset ultrafast -pix_fmt yuv420p -crf 20 `
                $inputFile
            if ($LASTEXITCODE -ne 0 -or -not (Test-Path $inputFile)) {
                Add-StepResult "Benchmark" "SKIP" 0 "Failed to generate synthetic clip"
            } else {
                # Check if hevc_nvenc & scale_cuda actually work on this GPU
                & ffmpeg -hide_banner -loglevel error -y `
                    -hwaccel cuda -hwaccel_output_format cuda -extra_hw_frames 8 `
                    -i $inputFile -frames:v 5 `
                    -vf "scale_cuda=w=1280:h=720:interp_algo=lanczos:format=p010le" `
                    -c:v hevc_nvenc -preset p5 -cq 24 -split_encode_mode forced `
                    -f null NUL 2>$null
                if ($LASTEXITCODE -ne 0) {
                    Add-StepResult "Benchmark" "SKIP" 0 "CUDA/NVENC full-VRAM probe failed on this machine"
                    Write-Host "CUDA/NVENC not available on this machine; skipping benchmark." -ForegroundColor Yellow
                } else {
                    # Run A: CPU decode + CPU scale -> HEVC NVENC (10-bit via -pix_fmt p010le)
                    Write-Host "Running CPU decode/scale -> hevc_nvenc..."
                    $swCpu = [System.Diagnostics.Stopwatch]::StartNew()
                    & ffmpeg -hide_banner -loglevel error -y `
                        -i $inputFile `
                        -vf "scale=1280:720:flags=lanczos" `
                        -pix_fmt p010le `
                        -c:v hevc_nvenc -preset p5 -cq 24 `
                        -f null NUL
                    $cpuCode = $LASTEXITCODE
                    $swCpu.Stop()

                    # Run B: Full-VRAM CUDA NVDEC + scale_cuda + Dual NVENC
                    Write-Host "Running Full-VRAM CUDA NVDEC + scale_cuda + Dual NVENC..."
                    $swCuda = [System.Diagnostics.Stopwatch]::StartNew()
                    & ffmpeg -hide_banner -loglevel error -y `
                        -hwaccel cuda -hwaccel_output_format cuda -extra_hw_frames 8 `
                        -i $inputFile `
                        -vf "scale_cuda=w=1280:h=720:interp_algo=lanczos:format=p010le" `
                        -c:v hevc_nvenc -preset p5 -cq 24 -split_encode_mode forced `
                        -f null NUL
                    $cudaCode = $LASTEXITCODE
                    $swCuda.Stop()

                    if ($cpuCode -eq 0 -and $cudaCode -eq 0 -and $swCpu.Elapsed.TotalSeconds -gt 0 -and $swCuda.Elapsed.TotalSeconds -gt 0) {
                        $cpuFps = $totalFrames / $swCpu.Elapsed.TotalSeconds
                        $cudaFps = $totalFrames / $swCuda.Elapsed.TotalSeconds
                        $speedup = $cudaFps / $cpuFps

                        Write-Host ""
                        Write-Host ("  CPU decode/scale -> NVENC : {0:N2}s  ({1:N1} fps)" -f $swCpu.Elapsed.TotalSeconds, $cpuFps) -ForegroundColor White
                        Write-Host ("  Full-VRAM CUDA + DualNVENC: {0:N2}s  ({1:N1} fps)" -f $swCuda.Elapsed.TotalSeconds, $cudaFps) -ForegroundColor Green
                        Write-Host ("  Speedup factor            : {0:N2}x" -f $speedup) -ForegroundColor Yellow

                        $details = ("CPU: {0:N1} fps | CUDA: {1:N1} fps | {2:N2}x" -f $cpuFps, $cudaFps, $speedup)
                        Add-StepResult "Benchmark" "PASS" ($swCpu.Elapsed.TotalSeconds + $swCuda.Elapsed.TotalSeconds) $details
                    } else {
                        $OverallOk = $false
                        Add-StepResult "Benchmark" "FAIL" ($swCpu.Elapsed.TotalSeconds + $swCuda.Elapsed.TotalSeconds) "cpu_rc=$cpuCode cuda_rc=$cudaCode"
                    }
                }
            }
        } finally {
            if (Test-Path $benchDir) {
                Remove-Item -Path $benchDir -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
    }
} else {
    Add-StepResult "Benchmark" "SKIP" 0 "Skipped via -SkipBenchmark"
}

# ------------------------------------------------------------------
# 4. Release Build
# ------------------------------------------------------------------
if (-not $SkipReleaseBuild) {
    Run-Header "4/4  cargo build --release"
    $running = Get-Process -Name "RustFlix" -ErrorAction SilentlyContinue
    if ($running) {
        Write-Host "Stopping running RustFlix.exe to avoid file lock..." -ForegroundColor Yellow
        & taskkill /F /IM RustFlix.exe 2>&1 | ForEach-Object { Write-Host $_ }
        Start-Sleep -Milliseconds 300
    }

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & cargo build --release 2>&1 | ForEach-Object { Write-Host $_ }
    $code = $LASTEXITCODE
    $sw.Stop()

    $exePath = Join-Path $RepoRoot "target\release\RustFlix.exe"
    if ($code -eq 0 -and (Test-Path $exePath)) {
        $sizeMb = (Get-Item $exePath).Length / 1MB
        Add-StepResult "Release" "PASS" $sw.Elapsed.TotalSeconds ("{0} ({1:N2} MB)" -f $exePath, $sizeMb)
    } else {
        $OverallOk = $false
        Add-StepResult "Release" "FAIL" $sw.Elapsed.TotalSeconds "Exit code $code"
    }
} else {
    Add-StepResult "Release" "SKIP" 0 "Skipped via -SkipReleaseBuild"
}

# ------------------------------------------------------------------
# Summary Table
# ------------------------------------------------------------------
Write-Host ""
Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host "  SUMMARY" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan
$Results | Format-Table -AutoSize | Out-String | ForEach-Object { Write-Host $_ }

if ($OverallOk) {
    Write-Host "ALL CHECKS PASSED." -ForegroundColor Green
    exit 0
} else {
    Write-Host "ONE OR MORE CHECKS FAILED." -ForegroundColor Red
    exit 1
}
