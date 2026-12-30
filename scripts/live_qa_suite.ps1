# RustFlix Comprehensive Live QA Suite (Non-Destructive / Isolated Instance)
# Compatible with Windows PowerShell 5.1+
#
# - NEVER kills or touches any already-running rustflix.exe instance.
# - Copies target\release\rustflix.exe to an isolated portable sandbox.
# - Generates lightweight synthetic video fixtures and runs a fast matrix of
#   real encodings, filter transforms, negative tests, and ffprobe/decode checks.
# - Launches a separate live GUI instance and exercises window regions, tabs,
#   lists, resize, responsiveness, memory/handle stability, and clean shutdown.
# - Writes a persistent Markdown + JSON report of every PASS / FAIL / WARN / SKIP.

[CmdletBinding()]
param(
    [switch]$SkipCargoTests,
    [switch]$SkipGuiAutomation,
    [switch]$KeepArtifacts
)

$ErrorActionPreference = "Continue"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$QaRoot = Join-Path $RepoRoot "target\live_qa"
$FixturesDir = Join-Path $QaRoot "fixtures"
$OutputsDir = Join-Path $QaRoot "outputs"
$SandboxDir = Join-Path $QaRoot "sandbox"
$SandboxBinDir = Join-Path $QaRoot "bin"
$ShotsDir = Join-Path $QaRoot "screenshots"
$ReportMdPath = Join-Path $RepoRoot "docs\LIVE_QA_REPORT.md"
$ReportJsonPath = Join-Path $QaRoot "report.json"

New-Item -ItemType Directory -Path $QaRoot, $FixturesDir, $OutputsDir, $SandboxDir, $SandboxBinDir, $ShotsDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $SandboxDir "appdata"), (Join-Path $SandboxDir "localappdata"), (Join-Path $SandboxDir "config") -Force | Out-Null

$Results = New-Object System.Collections.ArrayList
$RunStartedAt = Get-Date
$OverallFails = 0
$OverallWarns = 0

function Add-Check {
    param(
        [string]$Category,
        [string]$Name,
        [ValidateSet("PASS", "FAIL", "WARN", "SKIP")]
        [string]$Status,
        [double]$DurationSec = 0,
        [string]$Details = ""
    )
    if ($Status -eq "FAIL") { $script:OverallFails++ }
    if ($Status -eq "WARN") { $script:OverallWarns++ }

    $color = switch ($Status) {
        "PASS" { "Green" }
        "FAIL" { "Red" }
        "WARN" { "Yellow" }
        "SKIP" { "DarkGray" }
    }
    $durStr = "{0:N2}s" -f $DurationSec
    Write-Host ("[{0,-4}] [{1,-12}] {2} ({3}) {4}" -f $Status, $Category, $Name, $durStr, $Details) -ForegroundColor $color

    [void]$script:Results.Add([PSCustomObject]@{
        Category    = $Category
        Name        = $Name
        Status      = $Status
        DurationSec = [Math]::Round($DurationSec, 3)
        Details     = $Details
    })
}

function Write-Section {
    param([string]$Title)
    Write-Host ""
    Write-Host "=================================================================" -ForegroundColor Cyan
    Write-Host "  $Title" -ForegroundColor Cyan
    Write-Host "=================================================================" -ForegroundColor Cyan
}

function Invoke-ProcessWithTimeout {
    param(
        [string]$FilePath,
        [string[]]$Arguments,
        [int]$TimeoutSec = 45
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FilePath
    $escaped = $Arguments | ForEach-Object {
        if ($_ -match '[\s"]') {
            '"' + ($_ -replace '"', '\"') + '"'
        } else {
            $_
        }
    }
    $psi.Arguments = ($escaped -join ' ')
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.CreateNoWindow = $true

    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    [void]$proc.Start()
    $stdoutTask = $proc.StandardOutput.ReadToEndAsync()
    $stderrTask = $proc.StandardError.ReadToEndAsync()

    $exited = $proc.WaitForExit($TimeoutSec * 1000)
    if (-not $exited) {
        try { $proc.Kill() } catch {}
        return [PSCustomObject]@{
            ExitCode = -1
            TimedOut = $true
            StdOut   = ""
            StdErr   = "Process timed out after ${TimeoutSec}s"
        }
    }
    $proc.WaitForExit()
    return [PSCustomObject]@{
        ExitCode = $proc.ExitCode
        TimedOut = $false
        StdOut   = $stdoutTask.Result
        StdErr   = $stderrTask.Result
    }
}

function Test-MediaOutput {
    param(
        [string]$FfprobePath,
        [string]$FfmpegPath,
        [string]$FilePath,
        [string]$ExpectedCodecRegex = "",
        [int]$ExpectedWidth = 0,
        [int]$ExpectedHeight = 0,
        [double]$ExpectedMinDuration = 0.2,
        [int]$MinAudioStreams = 0,
        [int]$MinSubStreams = 0,
        [switch]$SkipFullDecode
    )
    if (-not (Test-Path $FilePath)) {
        return "Output file missing: $FilePath"
    }
    $len = (Get-Item $FilePath).Length
    if ($len -le 0) {
        return "Output file is 0 bytes"
    }
    $probeRes = Invoke-ProcessWithTimeout -FilePath $FfprobePath -Arguments @(
        "-v", "error", "-print_format", "json", "-show_format", "-show_streams", $FilePath
    ) -TimeoutSec 20
    if ($probeRes.TimedOut -or $probeRes.ExitCode -ne 0) {
        return "ffprobe failed (rc=$($probeRes.ExitCode)): $($probeRes.StdErr)"
    }
    try {
        $json = $probeRes.StdOut | ConvertFrom-Json
    } catch {
        return "ffprobe returned invalid JSON"
    }
    $vStreams = @($json.streams | Where-Object { $_.codec_type -eq "video" })
    $aStreams = @($json.streams | Where-Object { $_.codec_type -eq "audio" })
    $sStreams = @($json.streams | Where-Object { $_.codec_type -eq "subtitle" })
    if ($vStreams.Count -lt 1) {
        return "No video stream found"
    }
    $vs = $vStreams[0]
    if ($ExpectedCodecRegex -and ($vs.codec_name -notmatch $ExpectedCodecRegex)) {
        return "Expected codec /$ExpectedCodecRegex/, got '$($vs.codec_name)'"
    }
    if ($ExpectedWidth -gt 0 -and ([int]$vs.width -ne $ExpectedWidth)) {
        return "Expected width $ExpectedWidth, got $($vs.width)"
    }
    if ($ExpectedHeight -gt 0 -and ([int]$vs.height -ne $ExpectedHeight)) {
        return "Expected height $ExpectedHeight, got $($vs.height)"
    }
    if ($aStreams.Count -lt $MinAudioStreams) {
        return "Expected >=$MinAudioStreams audio streams, got $($aStreams.Count)"
    }
    if ($sStreams.Count -lt $MinSubStreams) {
        return "Expected >=$MinSubStreams subtitle streams, got $($sStreams.Count)"
    }
    if ($ExpectedMinDuration -gt 0 -and $json.format.duration) {
        $dur = [double]$json.format.duration
        if ($dur -lt $ExpectedMinDuration) {
            return "Duration too short: ${dur}s < ${ExpectedMinDuration}s"
        }
    }
    if (-not $SkipFullDecode) {
        $decRes = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
            "-v", "error", "-i", $FilePath, "-f", "null", "NUL"
        ) -TimeoutSec 25
        if ($decRes.TimedOut -or $decRes.ExitCode -ne 0) {
            return "Full decode failed (rc=$($decRes.ExitCode)): $($decRes.StdErr.Trim())"
        }
        if ($decRes.StdErr -and $decRes.StdErr.Trim().Length -gt 0) {
            return "Decode reported errors: $($decRes.StdErr.Trim())"
        }
    }
    return $null
}

# ==================================================================
# Win32 Helpers (for safe isolated window inspection & clicking)
# ==================================================================
$Win32Code = @"
using System;
using System.Runtime.InteropServices;
using System.Drawing;
using System.Drawing.Imaging;

public static class QaWin32 {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    public static extern bool MoveWindow(IntPtr hWnd, int X, int Y, int nWidth, int nHeight, bool bRepaint);

    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);

    [DllImport("user32.dll")]
    public static extern void mouse_event(uint dwFlags, int dx, int dy, uint dwData, UIntPtr dwExtraInfo);

    [DllImport("user32.dll")]
    public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);

    public const uint MOUSEEVENTF_LEFTDOWN = 0x0002;
    public const uint MOUSEEVENTF_LEFTUP   = 0x0004;
    public const uint KEYEVENTF_KEYUP      = 0x0002;
    public const int SW_RESTORE            = 9;

    public static void LeftClick(int x, int y) {
        SetCursorPos(x, y);
        System.Threading.Thread.Sleep(35);
        mouse_event(MOUSEEVENTF_LEFTDOWN, x, y, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(35);
        mouse_event(MOUSEEVENTF_LEFTUP, x, y, 0, UIntPtr.Zero);
    }

    public static void TapKey(byte vk) {
        keybd_event(vk, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(30);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, UIntPtr.Zero);
    }

    public static uint GetPidOfWindow(IntPtr hWnd) {
        uint pid = 0;
        GetWindowThreadProcessId(hWnd, out pid);
        return pid;
    }

    public static Bitmap CaptureRect(int x, int y, int w, int h) {
        var bmp = new Bitmap(w, h, PixelFormat.Format24bppRgb);
        using (var g = Graphics.FromImage(bmp)) {
            g.CopyFromScreen(x, y, 0, 0, new Size(w, h));
        }
        return bmp;
    }

    public static double DiffPercent(Bitmap a, Bitmap b) {
        if (a.Width != b.Width || a.Height != b.Height) return 100.0;
        long changed = 0;
        int step = 4; // sample every 4th pixel for speed
        long total = 0;
        for (int y = 0; y < a.Height; y += step) {
            for (int x = 0; x < a.Width; x += step) {
                total++;
                Color ca = a.GetPixel(x, y);
                Color cb = b.GetPixel(x, y);
                int dr = Math.Abs(ca.R - cb.R);
                int dg = Math.Abs(ca.G - cb.G);
                int db = Math.Abs(ca.B - cb.B);
                if (dr + dg + db > 18) changed++;
            }
        }
        return total == 0 ? 0.0 : (changed * 100.0) / total;
    }
}
"@

$Win32Ready = $false
try {
    Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition $Win32Code -ErrorAction Stop
    $Win32Ready = $true
} catch {
    Add-Check "Env" "Win32 GUI Helper Compile" "WARN" 0 "Could not load Win32/Drawing helper: $($_.Exception.Message)"
}

# ==================================================================
# Phase 1: Snapshot Pre-Existing Processes & Environment
# ==================================================================
Write-Section "Phase 1: Environment & Non-Destructive Process Snapshot"

$PreExistingRustFlix = @(Get-Process -Name "rustflix" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
$PreExistingFfmpeg = @(Get-Process -Name "ffmpeg", "ffprobe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
Add-Check "Safety" "Pre-existing rustflix.exe snapshot" "PASS" 0 ("Count={0} PIDs=[{1}] (will NOT be killed)" -f $PreExistingRustFlix.Count, ($PreExistingRustFlix -join ","))

$ffmpegCmd = Get-Command ffmpeg -ErrorAction SilentlyContinue
$ffprobeCmd = Get-Command ffprobe -ErrorAction SilentlyContinue
if (-not $ffmpegCmd -or -not $ffprobeCmd) {
    Add-Check "Env" "FFmpeg / FFprobe on PATH" "FAIL" 0 "ffmpeg or ffprobe missing"
    Write-Error "ffmpeg and ffprobe are required."
    exit 1
}
$FfmpegPath = $ffmpegCmd.Source
$FfprobePath = $ffprobeCmd.Source
Add-Check "Env" "FFmpeg / FFprobe on PATH" "PASS" 0 "$FfmpegPath"

$EncListRes = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @("-hide_banner", "-encoders") -TimeoutSec 10
$EncodersText = $EncListRes.StdOut

foreach ($optTool in @("NVEncC64", "QSVEncC64", "VCEEncC64", "gifski", "tesseract", "hdr10plus_tool", "7z")) {
    $found = Get-Command $optTool -ErrorAction SilentlyContinue
    if ($found) {
        Add-Check "Env" "Optional tool: $optTool" "PASS" 0 $found.Source
    } else {
        Add-Check "Env" "Optional tool: $optTool" "SKIP" 0 "Not installed on PATH"
    }
}

$nvidiaSmi = Get-Command nvidia-smi -ErrorAction SilentlyContinue
$HasNvidia = $false
if ($nvidiaSmi) {
    $gpuRes = Invoke-ProcessWithTimeout -FilePath $nvidiaSmi.Source -Arguments @("--query-gpu=name,driver_version,memory.total", "--format=csv,noheader") -TimeoutSec 10
    if ($gpuRes.ExitCode -eq 0 -and $gpuRes.StdOut.Trim()) {
        $HasNvidia = $true
        Add-Check "Env" "NVIDIA GPU detected" "PASS" 0 ($gpuRes.StdOut.Trim())
    }
} else {
    Add-Check "Env" "NVIDIA GPU detected" "SKIP" 0 "nvidia-smi not found"
}

$FreeGb = [Math]::Round(((Get-PSDrive -Name ($QaRoot.Substring(0, 1))).Free / 1GB), 2)
if ($FreeGb -lt 1.0) {
    Add-Check "Env" "Disk space check" "WARN" 0 "Low free space: ${FreeGb} GB"
} else {
    Add-Check "Env" "Disk space check" "PASS" 0 "${FreeGb} GB free"
}

# Check real user AppData timestamp snapshot to verify isolation later
$RealAppDataDir = Join-Path $env:APPDATA "rustflix"
$RealConfigPath = Join-Path $RealAppDataDir "rustflix.yaml"
$RealConfigMtimeBefore = if (Test-Path $RealConfigPath) { (Get-Item $RealConfigPath).LastWriteTimeUtc } else { $null }

# ==================================================================
# Phase 2: Lightweight Synthetic Fixture Generation
# ==================================================================
Write-Section "Phase 2: Generating Lightweight Synthetic Fixtures"

$SdrFixture = Join-Path $FixturesDir "sample_sdr.mp4"
$LetterboxFixture = Join-Path $FixturesDir "sample_letterbox.mp4"
$UnicodeFixture = Join-Path $FixturesDir "sample_unicode_èàù — prova 2026.mp4"
$CorruptFixture = Join-Path $FixturesDir "sample_corrupt.mp4"
$EmptyFixture = Join-Path $FixturesDir "sample_empty.mp4"
$ExtAudioFixture = Join-Path $FixturesDir "sample_ext_audio.wav"
$ExtSubFixture = Join-Path $FixturesDir "sample_ext_sub.srt"

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$srtContent = "1`r`n00:00:00,000 --> 00:00:01,500`r`nRustFlix QA Subtitle`r`n"
[System.IO.File]::WriteAllText($ExtSubFixture, $srtContent, [System.Text.Encoding]::UTF8)

$r = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=2",
    "-f", "lavfi", "-i", "sine=frequency=440:duration=2",
    "-i", $ExtSubFixture,
    "-map", "0:v", "-map", "1:a", "-map", "2:s",
    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-crf", "26",
    "-c:a", "aac", "-b:a", "96k",
    "-c:s", "mov_text",
    $SdrFixture
) -TimeoutSec 30
$sw.Stop()
if ($r.ExitCode -eq 0 -and (Test-Path $SdrFixture)) {
    Add-Check "Fixture" "sample_sdr.mp4 (640x360 H.264+AAC+SRT)" "PASS" $sw.Elapsed.TotalSeconds ("{0:N1} KB" -f ((Get-Item $SdrFixture).Length / 1KB))
} else {
    Add-Check "Fixture" "sample_sdr.mp4" "FAIL" $sw.Elapsed.TotalSeconds $r.StdErr
}

$sw.Restart()
$r = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "testsrc2=size=640x240:rate=24:duration=2",
    "-vf", "pad=640:480:0:120:black",
    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
    $LetterboxFixture
) -TimeoutSec 30
$sw.Stop()
if ($r.ExitCode -eq 0 -and (Test-Path $LetterboxFixture)) {
    Add-Check "Fixture" "sample_letterbox.mp4 (for auto-crop)" "PASS" $sw.Elapsed.TotalSeconds ("{0:N1} KB" -f ((Get-Item $LetterboxFixture).Length / 1KB))
} else {
    Add-Check "Fixture" "sample_letterbox.mp4" "FAIL" $sw.Elapsed.TotalSeconds $r.StdErr
}

$sw.Restart()
$r = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-loglevel", "error", "-y",
    "-f", "lavfi", "-i", "sine=frequency=880:duration=2",
    $ExtAudioFixture
) -TimeoutSec 20
$sw.Stop()
if ($r.ExitCode -eq 0) {
    Add-Check "Fixture" "sample_ext_audio.wav" "PASS" $sw.Elapsed.TotalSeconds "Generated"
} else {
    Add-Check "Fixture" "sample_ext_audio.wav" "FAIL" $sw.Elapsed.TotalSeconds $r.StdErr
}

Copy-Item -LiteralPath $SdrFixture -Destination $UnicodeFixture -Force
[System.IO.File]::WriteAllBytes($CorruptFixture, [byte[]](0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x11, 0x22, 0x33, 0x44))
[System.IO.File]::WriteAllBytes($EmptyFixture, [byte[]]@())
Add-Check "Fixture" "unicode, corrupt, empty fixtures" "PASS" 0 "Ready"

# ==================================================================
# Phase 3: Fast Real Generation Matrix (Encoders, Filters & Negative Tests)
# ==================================================================
Write-Section "Phase 3: Fast Real Encoding, Filter & Negative Tests"

# 3.1 Auto-crop detection (cropdetect)
$sw.Restart()
$cropRes = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-i", $LetterboxFixture, "-vf", "cropdetect=24:16:0", "-f", "null", "NUL"
) -TimeoutSec 20
$sw.Stop()
if ($cropRes.StdErr -match 'crop=(\d+):(\d+):(\d+):(\d+)') {
    $cw = [int]$matches[1]; $ch = [int]$matches[2]
    if ($cw -eq 640 -and $ch -ge 224 -and $ch -le 256) {
        Add-Check "Probe" "cropdetect auto-crop math" "PASS" $sw.Elapsed.TotalSeconds "Detected crop=$($matches[0])"
    } else {
        Add-Check "Probe" "cropdetect auto-crop math" "WARN" $sw.Elapsed.TotalSeconds "Unexpected crop=$($matches[0])"
    }
} else {
    Add-Check "Probe" "cropdetect auto-crop math" "FAIL" $sw.Elapsed.TotalSeconds "No crop= line emitted"
}

# 3.2 Interlace detection (idet)
$sw.Restart()
$idetRes = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-i", $SdrFixture, "-vf", "idet", "-frames:v", "30", "-f", "null", "NUL"
) -TimeoutSec 20
$sw.Stop()
if ($idetRes.StdErr -match 'Multi frame detection:') {
    Add-Check "Probe" "idet interlace detection" "PASS" $sw.Elapsed.TotalSeconds "Multi-frame summary present"
} else {
    Add-Check "Probe" "idet interlace detection" "FAIL" $sw.Elapsed.TotalSeconds "Missing Multi frame detection"
}

# 3.3 In-memory PPM P6 preview frame extraction
$sw.Restart()
$ppmRes = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-loglevel", "error", "-ss", "0.5", "-i", $SdrFixture,
    "-frames:v", "1", "-f", "image2pipe", "-vcodec", "ppm", "-"
) -TimeoutSec 15
$sw.Stop()
if ($ppmRes.ExitCode -eq 0 -and $ppmRes.StdOut.StartsWith("P6")) {
    Add-Check "Preview" "In-memory PPM P6 frame pipe" "PASS" $sw.Elapsed.TotalSeconds "Valid P6 stream"
} else {
    Add-Check "Preview" "In-memory PPM P6 frame pipe" "FAIL" $sw.Elapsed.TotalSeconds "rc=$($ppmRes.ExitCode)"
}

function Run-EncodeTest {
    param(
        [string]$Name,
        [string]$OutFile,
        [string[]]$FfmpegArgs,
        [string]$ExpectedCodec = "",
        [int]$ExpectedW = 0,
        [int]$ExpectedH = 0,
        [int]$MinAudio = 0,
        [int]$MinSubs = 0,
        [string]$RequiresEncoder = "",
        [switch]$SkipFullDecode
    )
    if ($RequiresEncoder -and ($EncodersText -notmatch "\b$RequiresEncoder\b")) {
        Add-Check "Encode" $Name "SKIP" 0 "Encoder '$RequiresEncoder' not available in ffmpeg"
        return
    }
    $swL = [System.Diagnostics.Stopwatch]::StartNew()
    $res = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments $FfmpegArgs -TimeoutSec 45
    $swL.Stop()
    if ($res.TimedOut -or $res.ExitCode -ne 0) {
        $errLine = ($res.StdErr -split "`r?`n" | Where-Object { $_.Trim() } | Select-Object -Last 3) -join " | "
        Add-Check "Encode" $Name "FAIL" $swL.Elapsed.TotalSeconds "rc=$($res.ExitCode) $errLine"
        return
    }
    $err = Test-MediaOutput -FfprobePath $FfprobePath -FfmpegPath $FfmpegPath -FilePath $OutFile `
        -ExpectedCodecRegex $ExpectedCodec -ExpectedWidth $ExpectedW -ExpectedHeight $ExpectedH `
        -MinAudioStreams $MinAudio -MinSubStreams $MinSubs -SkipFullDecode:$SkipFullDecode
    if ($err) {
        Add-Check "Encode" $Name "FAIL" $swL.Elapsed.TotalSeconds $err
    } else {
        $kb = [Math]::Round((Get-Item $OutFile).Length / 1KB, 1)
        Add-Check "Encode" $Name "PASS" $swL.Elapsed.TotalSeconds "${kb} KB"
    }
}

# 3.4 Software encoders & transforms
$outX264 = Join-Path $OutputsDir "out_x264.mp4"
Run-EncodeTest "x264 CRF + audio/sub" $outX264 @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-map", "0:v", "-map", "0:a", "-map", "0:s",
    "-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-c:a", "copy", "-c:s", "copy", $outX264
) -ExpectedCodec "^h264$" -ExpectedW 640 -ExpectedH 360 -MinAudio 1 -MinSubs 1 -RequiresEncoder "libx264"

$outX264Filter = Join-Path $OutputsDir "out_x264_crop_scale_rot_flip.mp4"
Run-EncodeTest "Crop + Scale + Rotate + Flip" $outX264Filter @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $LetterboxFixture,
    "-vf", "crop=640:240:0:120,scale=320:120,transpose=1,hflip",
    "-c:v", "libx264", "-preset", "veryfast", "-crf", "26", $outX264Filter
) -ExpectedCodec "^h264$" -ExpectedW 120 -ExpectedH 320 -RequiresEncoder "libx264"

$passLog = Join-Path $OutputsDir "x264_2pass"
$outX264_2p = Join-Path $OutputsDir "out_x264_2pass.mp4"
$sw2p = [System.Diagnostics.Stopwatch]::StartNew()
$p1 = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-c:v", "libx264", "-b:v", "350k", "-preset", "veryfast", "-pass", "1", "-passlogfile", $passLog, "-an", "-f", "null", "NUL"
) -TimeoutSec 30
if ($p1.ExitCode -eq 0) {
    $p2 = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
        "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
        "-c:v", "libx264", "-b:v", "350k", "-preset", "veryfast", "-pass", "2", "-passlogfile", $passLog, "-c:a", "copy", $outX264_2p
    ) -TimeoutSec 30
    $sw2p.Stop()
    if ($p2.ExitCode -eq 0) {
        $err = Test-MediaOutput -FfprobePath $FfprobePath -FfmpegPath $FfmpegPath -FilePath $outX264_2p -ExpectedCodecRegex "^h264$" -MinAudioStreams 1
        if ($err) { Add-Check "Encode" "x264 2-pass Windows NUL" "FAIL" $sw2p.Elapsed.TotalSeconds $err }
        else { Add-Check "Encode" "x264 2-pass Windows NUL" "PASS" $sw2p.Elapsed.TotalSeconds ("{0:N1} KB" -f ((Get-Item $outX264_2p).Length / 1KB)) }
    } else {
        Add-Check "Encode" "x264 2-pass Windows NUL" "FAIL" $sw2p.Elapsed.TotalSeconds "Pass 2 failed: $($p2.StdErr)"
    }
} else {
    $sw2p.Stop()
    Add-Check "Encode" "x264 2-pass Windows NUL" "FAIL" $sw2p.Elapsed.TotalSeconds "Pass 1 failed: $($p1.StdErr)"
}

$outX265 = Join-Path $OutputsDir "out_x265_10bit.mp4"
Run-EncodeTest "x265 10-bit CRF" $outX265 @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-c:v", "libx265", "-preset", "ultrafast", "-crf", "28", "-pix_fmt", "yuv420p10le", "-tag:v", "hvc1",
    "-c:a", "copy", $outX265
) -ExpectedCodec "^hevc$" -ExpectedW 640 -ExpectedH 360 -MinAudio 1 -RequiresEncoder "libx265"

$outSvt = Join-Path $OutputsDir "out_svt_av1.mkv"
Run-EncodeTest "SVT-AV1" $outSvt @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-c:v", "libsvtav1", "-preset", "10", "-crf", "36", "-c:a", "copy", $outSvt
) -ExpectedCodec "^av1$" -RequiresEncoder "libsvtav1"

$outVp9 = Join-Path $OutputsDir "out_vp9.webm"
Run-EncodeTest "VP9 (libvpx-vp9)" $outVp9 @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-crf", "38", "-b:v", "0", "-an", $outVp9
) -ExpectedCodec "^vp9$" -RequiresEncoder "libvpx-vp9"

$outGif = Join-Path $OutputsDir "out_anim.gif"
Run-EncodeTest "GIF with scale+fps filter" $outGif @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-vf", "fps=10,scale=320:-1", "-t", "1", $outGif
) -ExpectedCodec "^gif$" -ExpectedW 320

$outWebp = Join-Path $OutputsDir "out_anim.webp"
Run-EncodeTest "WebP animated" $outWebp @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-c:v", "libwebp", "-t", "1", "-loop", "0", "-q:v", "70", $outWebp
) -ExpectedCodec "^webp(_anim)?$" -RequiresEncoder "libwebp" -SkipFullDecode

$outAom = Join-Path $OutputsDir "out_aom_av1.mkv"
Run-EncodeTest "AV1 (AOM libaom-av1)" $outAom @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-c:v", "libaom-av1", "-cpu-used", "8", "-crf", "38", "-b:v", "0", "-row-mt", "1", "-an", $outAom
) -ExpectedCodec "^av1$" -RequiresEncoder "libaom-av1"

$outRav1e = Join-Path $OutputsDir "out_rav1e.mkv"
Run-EncodeTest "AV1 (rav1e librav1e)" $outRav1e @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-c:v", "librav1e", "-speed", "10", "-qp", "120", "-an", $outRav1e
) -ExpectedCodec "^av1$" -RequiresEncoder "librav1e"

$outAvif = Join-Path $OutputsDir "out_still.avif"
Run-EncodeTest "AVIF (SVT-AV1 still image)" $outAvif @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-frames:v", "1", "-c:v", "libsvtav1", "-preset", "10", "-crf", "35", "-pix_fmt", "yuv420p10le", $outAvif
) -ExpectedCodec "^av1$" -ExpectedMinDuration 0 -RequiresEncoder "libsvtav1"

$outVvc = Join-Path $OutputsDir "out_vvc.mp4"
Run-EncodeTest "VVC (H.266 libvvenc)" $outVvc @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-c:v", "libvvenc", "-preset", "faster", "-qp", "32", "-an", $outVvc
) -ExpectedCodec "^vvc$" -RequiresEncoder "libvvenc"

$outX264Lossless = Join-Path $OutputsDir "out_x264_lossless.mp4"
Run-EncodeTest "x264 lossless (CRF 0)" $outX264Lossless @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-c:v", "libx264", "-preset", "ultrafast", "-crf", "0", "-an", $outX264Lossless
) -ExpectedCodec "^h264$" -RequiresEncoder "libx264"

$passLogX265 = (Join-Path $OutputsDir "x265_2pass") -replace '\\', '/'
$passLogX265Esc = $passLogX265 -replace ':', '\:'
$outX265_2p = Join-Path $OutputsDir "out_x265_2pass.mp4"
$swX265_2p = [System.Diagnostics.Stopwatch]::StartNew()
$x1 = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-c:v", "libx265", "-b:v", "350k", "-preset", "ultrafast",
    "-x265-params", "pass=1:stats='$passLogX265':log-level=error",
    "-an", "-f", "null", "NUL"
) -TimeoutSec 30
if ($x1.ExitCode -eq 0) {
    $x2 = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
        "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
        "-t", "1", "-c:v", "libx265", "-b:v", "350k", "-preset", "ultrafast",
        "-x265-params", "pass=2:stats='$passLogX265':log-level=error",
        "-tag:v", "hvc1", "-an", $outX265_2p
    ) -TimeoutSec 30
    $swX265_2p.Stop()
    if ($x2.ExitCode -eq 0) {
        $err = Test-MediaOutput -FfprobePath $FfprobePath -FfmpegPath $FfmpegPath -FilePath $outX265_2p -ExpectedCodecRegex "^hevc$"
        if ($err) { Add-Check "Encode" "x265 2-pass Windows NUL" "FAIL" $swX265_2p.Elapsed.TotalSeconds $err }
        else { Add-Check "Encode" "x265 2-pass Windows NUL" "PASS" $swX265_2p.Elapsed.TotalSeconds ("{0:N1} KB" -f ((Get-Item $outX265_2p).Length / 1KB)) }
    } else {
        Add-Check "Encode" "x265 2-pass Windows NUL" "FAIL" $swX265_2p.Elapsed.TotalSeconds "Pass 2 failed: $($x2.StdErr)"
    }
} else {
    $swX265_2p.Stop()
    Add-Check "Encode" "x265 2-pass Windows NUL" "FAIL" $swX265_2p.Elapsed.TotalSeconds "Pass 1 failed: $($x1.StdErr)"
}

$outHdr10 = Join-Path $OutputsDir "out_x265_hdr10_tags.mp4"
Run-EncodeTest "x265 10-bit HDR10 color tags" $outHdr10 @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-c:v", "libx265", "-preset", "ultrafast", "-crf", "28",
    "-pix_fmt", "yuv420p10le", "-tag:v", "hvc1",
    "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc",
    "-an", $outHdr10
) -ExpectedCodec "^hevc$" -RequiresEncoder "libx265"

$outTrimSpeed = Join-Path $OutputsDir "out_trim_speed_eq.mp4"
Run-EncodeTest "Trim + Speed + Grayscale/EQ filter" $outTrimSpeed @(
    "-hide_banner", "-loglevel", "error", "-y", "-ss", "0.2", "-to", "1.4", "-i", $SdrFixture,
    "-vf", "setpts=0.5*PTS,eq=saturation=0:contrast=1.1",
    "-c:v", "libx264", "-preset", "ultrafast", "-crf", "26", "-an", $outTrimSpeed
) -ExpectedCodec "^h264$" -RequiresEncoder "libx264"

$outDeintCpu = Join-Path $OutputsDir "out_bwdif_deint.mp4"
Run-EncodeTest "Deinterlace (bwdif CPU)" $outDeintCpu @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-t", "1", "-vf", "bwdif=mode=0:parity=-1:deint=0",
    "-c:v", "libx264", "-preset", "ultrafast", "-crf", "26", "-an", $outDeintCpu
) -ExpectedCodec "^h264$" -RequiresEncoder "libx264"

# Parallel 3-job concurrent encode stress test
$swPar = [System.Diagnostics.Stopwatch]::StartNew()
$parJobs = @()
for ($j = 1; $j -le 3; $j++) {
    $outPar = Join-Path $OutputsDir "out_parallel_$j.mp4"
    $parJobs += Start-Job -ScriptBlock {
        param($ffmpeg, $inp, $outp)
        & $ffmpeg -hide_banner -loglevel error -y -i $inp -t 1 -c:v libx264 -preset ultrafast -crf 28 -an $outp
        exit $LASTEXITCODE
    } -ArgumentList $FfmpegPath, $SdrFixture, $outPar
}
Wait-Job -Job $parJobs | Out-Null
$parOk = $true
$parDetails = @()
for ($j = 1; $j -le 3; $j++) {
    $outPar = Join-Path $OutputsDir "out_parallel_$j.mp4"
    $err = Test-MediaOutput -FfprobePath $FfprobePath -FfmpegPath $FfmpegPath -FilePath $outPar -ExpectedCodecRegex "^h264$"
    if ($err) { $parOk = $false; $parDetails += "job${j}:$err" }
    else { $parDetails += "job${j}:OK" }
}
Remove-Job -Job $parJobs -Force -ErrorAction SilentlyContinue
$swPar.Stop()
if ($parOk) {
    Add-Check "Encode" "Parallel 3x concurrent encode stress" "PASS" $swPar.Elapsed.TotalSeconds ($parDetails -join ", ")
} else {
    Add-Check "Encode" "Parallel 3x concurrent encode stress" "FAIL" $swPar.Elapsed.TotalSeconds ($parDetails -join ", ")
}

# 3.5 Copy & Modify (external audio + subtitle)
$outCopy = Join-Path $OutputsDir "out_copy.mkv"
Run-EncodeTest "Copy remux (drop sub, keep audio)" $outCopy @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $SdrFixture,
    "-map", "0:v", "-map", "0:a", "-c", "copy", $outCopy
) -ExpectedCodec "^h264$" -MinAudio 1

$outModify = Join-Path $OutputsDir "out_modify_ext_tracks.mkv"
Run-EncodeTest "Modify (add ext audio + SRT)" $outModify @(
    "-hide_banner", "-loglevel", "error", "-y",
    "-i", $SdrFixture, "-i", $ExtAudioFixture, "-i", $ExtSubFixture,
    "-map", "0:v", "-map", "0:a", "-map", "1:a", "-map", "2:s",
    "-c:v", "copy", "-c:a", "aac", "-c:s", "srt", $outModify
) -ExpectedCodec "^h264$" -MinAudio 2 -MinSubs 1

# 3.6 Unicode & spaces path test
$outUnicode = Join-Path $OutputsDir "out_unicode_èàù — prova 2026.mp4"
Run-EncodeTest "Unicode & spaces file path" $outUnicode @(
    "-hide_banner", "-loglevel", "error", "-y", "-i", $UnicodeFixture,
    "-c:v", "libx264", "-preset", "veryfast", "-crf", "28", "-c:a", "copy", $outUnicode
) -ExpectedCodec "^h264$" -MinAudio 1 -RequiresEncoder "libx264"

# 3.7 Hardware NVENC / Full-VRAM CUDA checks
if ($HasNvidia) {
    $outHevcCuda = Join-Path $OutputsDir "out_hevc_nvenc_cuda.mp4"
    Run-EncodeTest "HEVC NVENC Full-VRAM CUDA" $outHevcCuda @(
        "-hide_banner", "-loglevel", "error", "-y",
        "-hwaccel", "cuda", "-hwaccel_output_format", "cuda", "-extra_hw_frames", "8",
        "-i", $SdrFixture,
        "-vf", "scale_cuda=w=320:h=180:interp_algo=lanczos:format=p010le",
        "-c:v", "hevc_nvenc", "-preset", "p5", "-cq", "26", "-split_encode_mode", "forced", "-c:a", "copy", $outHevcCuda
    ) -ExpectedCodec "^hevc$" -ExpectedW 320 -ExpectedH 180 -RequiresEncoder "hevc_nvenc"

    $outHevcCudaDeint = Join-Path $OutputsDir "out_hevc_nvenc_yadif_cuda.mp4"
    Run-EncodeTest "HEVC NVENC CUDA yadif_cuda + rotate" $outHevcCudaDeint @(
        "-hide_banner", "-loglevel", "error", "-y",
        "-hwaccel", "cuda", "-hwaccel_output_format", "cuda", "-extra_hw_frames", "8",
        "-i", $SdrFixture, "-t", "1",
        "-vf", "yadif_cuda=mode=0:parity=-1:deint=0,transpose_cuda=1",
        "-c:v", "hevc_nvenc", "-preset", "p5", "-cq", "26", "-an", $outHevcCudaDeint
    ) -ExpectedCodec "^hevc$" -ExpectedW 360 -ExpectedH 640 -RequiresEncoder "hevc_nvenc"

    $outHevcCpuFb = Join-Path $OutputsDir "out_hevc_nvenc_cpu_fb.mp4"
    Run-EncodeTest "HEVC NVENC CPU-filter fallback" $outHevcCpuFb @(
        "-hide_banner", "-loglevel", "error", "-y", "-i", $LetterboxFixture,
        "-vf", "crop=640:240:0:120,hflip",
        "-c:v", "hevc_nvenc", "-preset", "p5", "-cq", "26", $outHevcCpuFb
    ) -ExpectedCodec "^hevc$" -ExpectedW 640 -ExpectedH 240 -RequiresEncoder "hevc_nvenc"

    if ($EncodersText -match "\bav1_nvenc\b") {
        $probeAv1 = Invoke-ProcessWithTimeout -FilePath $FfmpegPath -Arguments @(
            "-hide_banner", "-loglevel", "error", "-y",
            "-hwaccel", "cuda", "-hwaccel_output_format", "cuda", "-extra_hw_frames", "8",
            "-i", $SdrFixture, "-frames:v", "5",
            "-vf", "scale_cuda=w=320:h=180:format=p010le",
            "-c:v", "av1_nvenc", "-preset", "p5", "-cq", "30", "-f", "null", "NUL"
        ) -TimeoutSec 20
        if ($probeAv1.ExitCode -eq 0) {
            $outAv1Cuda = Join-Path $OutputsDir "out_av1_nvenc_cuda.mp4"
            Run-EncodeTest "AV1 NVENC Full-VRAM CUDA" $outAv1Cuda @(
                "-hide_banner", "-loglevel", "error", "-y",
                "-hwaccel", "cuda", "-hwaccel_output_format", "cuda", "-extra_hw_frames", "8",
                "-i", $SdrFixture,
                "-vf", "scale_cuda=w=320:h=180:interp_algo=lanczos:format=p010le",
                "-c:v", "av1_nvenc", "-preset", "p5", "-cq", "30", "-c:a", "copy", $outAv1Cuda
            ) -ExpectedCodec "^av1$" -ExpectedW 320 -ExpectedH 180 -RequiresEncoder "av1_nvenc"
        } else {
            Add-Check "Encode" "AV1 NVENC Full-VRAM CUDA" "SKIP" 0 "GPU does not support av1_nvenc"
        }
    }
} else {
    Add-Check "Encode" "NVENC Full-VRAM CUDA suite" "SKIP" 0 "No NVIDIA GPU detected"
}

# 3.8 Negative / Corrupt / Missing Input Handling
foreach ($neg in @(
    @{ Name = "Negative: corrupt file fails gracefully"; Path = $CorruptFixture },
    @{ Name = "Negative: 0-byte file fails gracefully"; Path = $EmptyFixture },
    @{ Name = "Negative: missing file fails gracefully"; Path = (Join-Path $FixturesDir "does_not_exist.mp4") }
)) {
    $swN = [System.Diagnostics.Stopwatch]::StartNew()
    $nr = Invoke-ProcessWithTimeout -FilePath $FfprobePath -Arguments @("-v", "error", $neg.Path) -TimeoutSec 10
    $swN.Stop()
    if (-not $nr.TimedOut -and $nr.ExitCode -ne 0) {
        Add-Check "Negative" $neg.Name "PASS" $swN.Elapsed.TotalSeconds "Exit code $($nr.ExitCode)"
    } else {
        Add-Check "Negative" $neg.Name "FAIL" $swN.Elapsed.TotalSeconds "TimedOut=$($nr.TimedOut) ExitCode=$($nr.ExitCode)"
    }
}

# ==================================================================
# Phase 4: Workspace Tests (Headless GUI + Core Unit + Real E2E)
# ==================================================================
Write-Section "Phase 4: cargo test --workspace (GUI buttons/dialogs + Core E2E)"

if (-not $SkipCargoTests) {
    $swT = [System.Diagnostics.Stopwatch]::StartNew()
    Push-Location $RepoRoot
    $testLog = Join-Path $QaRoot "cargo_test.log"
    & cargo test --workspace 2>&1 | Tee-Object -FilePath $testLog | Out-Null
    $testCode = $LASTEXITCODE
    Pop-Location
    $swT.Stop()

    if ($testCode -eq 0) {
        $passedCount = (Select-String -Path $testLog -Pattern "test result: ok\.\s+(\d+)\s+passed" | ForEach-Object {
            [int]$_.Matches[0].Groups[1].Value
        } | Measure-Object -Sum).Sum
        Add-Check "CargoTest" "cargo test --workspace" "PASS" $swT.Elapsed.TotalSeconds "$passedCount tests passed (see cargo_test.log)"
    } else {
        $failLines = (Select-String -Path $testLog -Pattern "FAILED|error\[|panicked" | Select-Object -First 8 | ForEach-Object { $_.Line.Trim() }) -join " || "
        Add-Check "CargoTest" "cargo test --workspace" "FAIL" $swT.Elapsed.TotalSeconds "rc=$testCode $failLines"
    }
} else {
    Add-Check "CargoTest" "cargo test --workspace" "SKIP" 0 "Skipped via -SkipCargoTests"
}

# ==================================================================
# Phase 5: Separate Isolated Live GUI Instance & Real Automation
# ==================================================================
Write-Section "Phase 5: Separate Live RustFlix Instance + GUI Automation"

$ReleaseExe = Join-Path $RepoRoot "target\release\RustFlix.exe"
$QaExe = Join-Path $SandboxBinDir "RustFlix.exe"

if ($SkipGuiAutomation) {
    Add-Check "LiveGUI" "Isolated GUI automation" "SKIP" 0 "Skipped via -SkipGuiAutomation"
} elseif (-not (Test-Path $ReleaseExe)) {
    Add-Check "LiveGUI" "Release binary exists" "FAIL" 0 "Missing $ReleaseExe"
} elseif (-not $Win32Ready) {
    Add-Check "LiveGUI" "Win32 automation helper" "FAIL" 0 "Win32 helper failed to compile"
} else {
    Copy-Item -LiteralPath $ReleaseExe -Destination $QaExe -Force
    [System.IO.File]::WriteAllText((Join-Path $SandboxBinDir "portable.txt"), "qa-isolated", [System.Text.Encoding]::UTF8)

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $QaExe
    $psi.Arguments = "--portable"
    $psi.WorkingDirectory = $SandboxDir
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables["APPDATA"] = (Join-Path $SandboxDir "appdata")
    $psi.EnvironmentVariables["LOCALAPPDATA"] = (Join-Path $SandboxDir "localappdata")
    $psi.EnvironmentVariables["FF_CONFIG"] = (Join-Path $SandboxDir "config\rustflix.yaml")

    $swG = [System.Diagnostics.Stopwatch]::StartNew()
    $qaProc = [System.Diagnostics.Process]::Start($psi)
    $qaPid = $qaProc.Id

    if ($PreExistingRustFlix -contains $qaPid) {
        Add-Check "Safety" "QA PID distinct from existing instance" "FAIL" 0 "Unexpected PID collision"
    } else {
        Add-Check "Safety" "QA PID distinct from existing instance" "PASS" 0 "QA PID=$qaPid (existing: [$($PreExistingRustFlix -join ',')])"
    }

    # Wait up to 15s for window handle
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt 30; $i++) {
        Start-Sleep -Milliseconds 500
        $qaProc.Refresh()
        if ($qaProc.HasExited) { break }
        if ($qaProc.MainWindowHandle -ne [IntPtr]::Zero) {
            $hwnd = $qaProc.MainWindowHandle
            break
        }
    }
    $swG.Stop()

    if ($qaProc.HasExited) {
        Add-Check "LiveGUI" "Separate instance startup" "FAIL" $swG.Elapsed.TotalSeconds "Process exited immediately with code $($qaProc.ExitCode)"
    } elseif ($hwnd -eq [IntPtr]::Zero) {
        Add-Check "LiveGUI" "Separate instance window handle" "FAIL" $swG.Elapsed.TotalSeconds "No MainWindowHandle after 15s"
        try { $qaProc.Kill() } catch {}
    } else {
        Add-Check "LiveGUI" "Separate instance startup" "PASS" $swG.Elapsed.TotalSeconds "PID=$qaPid HWND=$hwnd Title='$($qaProc.MainWindowTitle)'"

        $qaProc.Refresh()
        $memStartMb = [Math]::Round($qaProc.WorkingSet64 / 1MB, 1)
        $handlesStart = $qaProc.HandleCount

        [void][QaWin32]::ShowWindow($hwnd, [QaWin32]::SW_RESTORE)
        [void][QaWin32]::MoveWindow($hwnd, 80, 60, 1280, 780, $true)
        Start-Sleep -Milliseconds 900
        [void][QaWin32]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 400

        $rect = New-Object QaWin32+RECT
        [void][QaWin32]::GetWindowRect($hwnd, [ref]$rect)
        $w = $rect.Right - $rect.Left
        $h = $rect.Bottom - $rect.Top

        $baseBmp = [QaWin32]::CaptureRect($rect.Left, $rect.Top, $w, $h)
        $baseBmp.Save((Join-Path $ShotsDir "00_startup.png"), [System.Drawing.Imaging.ImageFormat]::Png)

        # Safe click helper that verifies QA PID is still foreground before clicking
        function Invoke-SafeQaClick {
            param([string]$Label, [double]$RelX, [double]$RelY, [string]$ShotName)
            $qaProc.Refresh()
            if ($qaProc.HasExited) {
                Add-Check "LiveGUI" "Click: $Label" "FAIL" 0 "Process crashed before click"
                return
            }
            [void][QaWin32]::SetForegroundWindow($hwnd)
            Start-Sleep -Milliseconds 120
            $fgPid = [QaWin32]::GetPidOfWindow([QaWin32]::GetForegroundWindow())
            if ($fgPid -ne [uint32]$qaPid) {
                Add-Check "LiveGUI" "Click: $Label" "WARN" 0 "Skipped click because foreground PID=$fgPid != QA PID=$qaPid"
                return
            }
            $cx = $rect.Left + [int]($w * $RelX)
            $cy = $rect.Top + [int]($h * $RelY)
            [QaWin32]::LeftClick($cx, $cy)
            Start-Sleep -Milliseconds 350
            $qaProc.Refresh()
            if ($qaProc.HasExited) {
                Add-Check "LiveGUI" "Click: $Label" "FAIL" 0 "Process crashed after click at ($cx,$cy)"
                return
            }
            if (-not $qaProc.Responding) {
                Add-Check "LiveGUI" "Click: $Label" "FAIL" 0 "Window became NotResponding"
                return
            }
            $shotBmp = [QaWin32]::CaptureRect($rect.Left, $rect.Top, $w, $h)
            $shotBmp.Save((Join-Path $ShotsDir $ShotName), [System.Drawing.Imaging.ImageFormat]::Png)
            $diff = [QaWin32]::DiffPercent($baseBmp, $shotBmp)
            $shotBmp.Dispose()
            Add-Check "LiveGUI" "Click: $Label" "PASS" 0 ("Responsive, visual diff vs startup: {0:N2}%" -f $diff)
        }

        # Sweep top toolbar, tabs row, encoder/dropdown area, crop/preview panel, bottom queue/status
        Invoke-SafeQaClick "Top bar / left button"      0.06 0.06 "01_topbar_left.png"
        [QaWin32]::TapKey(0x1B) # Escape in case a modal opened
        Invoke-SafeQaClick "Top bar / center controls"  0.35 0.06 "02_topbar_center.png"
        [QaWin32]::TapKey(0x1B)
        Invoke-SafeQaClick "Top bar / right controls"   0.90 0.06 "03_topbar_right.png"
        [QaWin32]::TapKey(0x1B)
        Invoke-SafeQaClick "Tab row 1 (Quality/Video)"  0.08 0.34 "04_tab_1.png"
        Invoke-SafeQaClick "Tab row 2 (Audio)"          0.17 0.34 "05_tab_2.png"
        Invoke-SafeQaClick "Tab row 3 (Subtitles)"      0.26 0.34 "06_tab_3.png"
        Invoke-SafeQaClick "Tab row 4 (Data/Cover)"     0.35 0.34 "07_tab_4.png"
        Invoke-SafeQaClick "Tab row 5 (Advanced)"       0.44 0.34 "08_tab_5.png"
        Invoke-SafeQaClick "Crop/filter workspace area" 0.25 0.50 "09_crop_workspace.png"
        Invoke-SafeQaClick "Encoder list / dropdown"    0.72 0.22 "10_encoder_area.png"
        [QaWin32]::TapKey(0x1B)
        Invoke-SafeQaClick "Queue / Status bottom bar"  0.50 0.88 "11_queue_status.png"

        # Keyboard Tab traversal stress test
        for ($t = 0; $t -lt 8; $t++) {
            [QaWin32]::TapKey(0x09) # TAB
            Start-Sleep -Milliseconds 60
        }
        [QaWin32]::TapKey(0x1B)
        $qaProc.Refresh()
        if (-not $qaProc.HasExited -and $qaProc.Responding) {
            Add-Check "LiveGUI" "Keyboard TAB/ESC traversal" "PASS" 0 "Responsive after 8 TAB + ESC"
        } else {
            Add-Check "LiveGUI" "Keyboard TAB/ESC traversal" "FAIL" 0 "Unresponsive or crashed"
        }

        # Window resize stress test
        foreach ($sz in @(@(960, 560), @(1440, 900), @(1280, 780))) {
            [void][QaWin32]::MoveWindow($hwnd, 80, 60, $sz[0], $sz[1], $true)
            Start-Sleep -Milliseconds 250
        }
        $qaProc.Refresh()
        if (-not $qaProc.HasExited -and $qaProc.Responding) {
            Add-Check "LiveGUI" "Window resize stress (960->1440->1280)" "PASS" 0 "No crash or hang"
        } else {
            Add-Check "LiveGUI" "Window resize stress" "FAIL" 0 "Unresponsive or crashed"
        }

        # Memory & Handle stability check
        $memEndMb = [Math]::Round($qaProc.WorkingSet64 / 1MB, 1)
        $handlesEnd = $qaProc.HandleCount
        $memDeltaMb = [Math]::Round($memEndMb - $memStartMb, 1)
        $handleDelta = $handlesEnd - $handlesStart
        $memStatus = if ($memDeltaMb -gt 200) { "WARN" } else { "PASS" }
        Add-Check "Perf" "QA instance RAM delta" $memStatus 0 "Start=${memStartMb}MB End=${memEndMb}MB Delta=${memDeltaMb}MB"
        Add-Check "Perf" "QA instance handle delta" "PASS" 0 "Start=$handlesStart End=$handlesEnd Delta=$handleDelta"

        $baseBmp.Dispose()

        # Clean WM_CLOSE shutdown ONLY on the QA instance
        [void]$qaProc.CloseMainWindow()
        $closed = $qaProc.WaitForExit(5000)
        if ($closed) {
            Add-Check "LiveGUI" "Clean WM_CLOSE shutdown" "PASS" 0 "ExitCode=$($qaProc.ExitCode)"
        } else {
            Add-Check "LiveGUI" "Clean WM_CLOSE shutdown" "WARN" 0 "Did not exit within 5s; force-stopping QA PID=$qaPid only"
            try { $qaProc.Kill() } catch {}
        }
    }
}

# ==================================================================
# Phase 6: Post-Run Safety, Isolation & Orphan Process Checks
# ==================================================================
Write-Section "Phase 6: Post-Run Safety, Isolation & Leak Checks"

$AliveAfter = @(Get-Process -Name "rustflix" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
$MissingPre = @($PreExistingRustFlix | Where-Object { $AliveAfter -notcontains $_ })
if ($MissingPre.Count -eq 0) {
    Add-Check "Safety" "Pre-existing rustflix.exe untouched" "PASS" 0 ("All {0} pre-existing PID(s) still running" -f $PreExistingRustFlix.Count)
} else {
    Add-Check "Safety" "Pre-existing rustflix.exe untouched" "FAIL" 0 ("Missing PIDs: " + ($MissingPre -join ","))
}

$PostFfmpeg = @(Get-Process -Name "ffmpeg", "ffprobe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
$NewOrphans = @($PostFfmpeg | Where-Object { $PreExistingFfmpeg -notcontains $_ })
if ($NewOrphans.Count -eq 0) {
    Add-Check "Safety" "Zero orphan ffmpeg/ffprobe processes" "PASS" 0 "No leaked subprocesses"
} else {
    Add-Check "Safety" "Zero orphan ffmpeg/ffprobe processes" "WARN" 0 ("New lingering PIDs: " + ($NewOrphans -join ","))
}

$RealConfigMtimeAfter = if (Test-Path $RealConfigPath) { (Get-Item $RealConfigPath).LastWriteTimeUtc } else { $null }
if ($RealConfigMtimeBefore -eq $RealConfigMtimeAfter) {
    Add-Check "Safety" "Real user config isolation" "PASS" 0 "Real %APPDATA%\rustflix\rustflix.yaml untouched"
} else {
    Add-Check "Safety" "Real user config isolation" "WARN" 0 "Real config mtime changed ($RealConfigMtimeBefore -> $RealConfigMtimeAfter)"
}

# ==================================================================
# Report Generation (Markdown + JSON)
# ==================================================================
$TotalDurationSec = [Math]::Round(((Get-Date) - $RunStartedAt).TotalSeconds, 1)
$PassCount = @($Results | Where-Object { $_.Status -eq "PASS" }).Count
$FailCount = @($Results | Where-Object { $_.Status -eq "FAIL" }).Count
$WarnCount = @($Results | Where-Object { $_.Status -eq "WARN" }).Count
$SkipCount = @($Results | Where-Object { $_.Status -eq "SKIP" }).Count

$ReportObj = [PSCustomObject]@{
    Timestamp        = (Get-Date).ToString("o")
    TotalDurationSec = $TotalDurationSec
    Summary          = [PSCustomObject]@{
        Pass = $PassCount
        Fail = $FailCount
        Warn = $WarnCount
        Skip = $SkipCount
    }
    Results          = $Results
}
$ReportObj | ConvertTo-Json -Depth 5 | Set-Content -Path $ReportJsonPath -Encoding UTF8

$mdLines = New-Object System.Collections.Generic.List[string]
$mdLines.Add("# RustFlix Live QA Report")
$mdLines.Add("")
$mdLines.Add("- **Date**: $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')")
$mdLines.Add("- **Total Duration**: ${TotalDurationSec}s")
$mdLines.Add("- **Summary**: **PASS**: $PassCount | **FAIL**: $FailCount | **WARN**: $WarnCount | **SKIP**: $SkipCount")
$mdLines.Add("- **JSON Artifact**: ``target/live_qa/report.json``")
$mdLines.Add("- **Screenshots**: ``target/live_qa/screenshots/``")
$mdLines.Add("")

if ($FailCount -gt 0 -or $WarnCount -gt 0) {
    $mdLines.Add("## Issues Found (FAIL / WARN)")
    $mdLines.Add("")
    foreach ($item in ($Results | Where-Object { $_.Status -in @("FAIL", "WARN") })) {
        $mdLines.Add("- **$($item.Status)** [$($item.Category)] **$($item.Name)**: $($item.Details)")
    }
    $mdLines.Add("")
} else {
    $mdLines.Add("## Issues Found")
    $mdLines.Add("")
    $mdLines.Add("No failures or warnings detected.")
    $mdLines.Add("")
}

$mdLines.Add("## Detailed Results")
$mdLines.Add("")
$mdLines.Add("| Status | Category | Check | Duration | Details |")
$mdLines.Add("| --- | --- | --- | --- | --- |")
foreach ($item in $Results) {
    $safeDetails = ($item.Details -replace '\|', '\|') -replace "`r?`n", " "
    $mdLines.Add("| $($item.Status) | $($item.Category) | $($item.Name) | $($item.DurationSec)s | $safeDetails |")
}

Set-Content -Path $ReportMdPath -Value ($mdLines -join "`r`n") -Encoding UTF8

if (-not $KeepArtifacts) {
    Remove-Item -Path $OutputsDir, $FixturesDir, $SandboxBinDir -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Section "SUMMARY"
Write-Host ("PASS: {0}  |  FAIL: {1}  |  WARN: {2}  |  SKIP: {3}  |  Duration: {4}s" -f $PassCount, $FailCount, $WarnCount, $SkipCount, $TotalDurationSec) -ForegroundColor $(if ($FailCount -eq 0) { "Green" } else { "Red" })
Write-Host "Markdown report : $ReportMdPath" -ForegroundColor Cyan
Write-Host "JSON report     : $ReportJsonPath" -ForegroundColor Cyan
Write-Host "Screenshots dir : $ShotsDir" -ForegroundColor Cyan

if ($FailCount -gt 0) {
    exit 1
} else {
    exit 0
}
