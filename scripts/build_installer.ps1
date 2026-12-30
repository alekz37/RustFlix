# RustFlix Windows Packaging Script (Portable ZIP + Inno Setup Installer)
# Compatible with Windows PowerShell 5.1+
# Never kills or touches any already-running rustflix.exe instance.

[CmdletBinding()]
param(
    [switch]$SkipPortableZip,
    [switch]$SkipInnoSetup
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$ReleaseExe = Join-Path $RepoRoot "target\release\RustFlix.exe"
$DistDir = Join-Path $RepoRoot "target\dist"
$IssPath = Join-Path $RepoRoot "installer\RustFlix.iss"

if (-not (Test-Path $ReleaseExe)) {
    throw "Missing release binary: $ReleaseExe. Run 'cargo build --release' first."
}

# Read version from workspace Cargo.toml
$cargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
$version = "0.1.0"
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
}

New-Item -ItemType Directory -Path $DistDir -Force | Out-Null

# 1. Portable ZIP package (always works without extra tools)
if (-not $SkipPortableZip) {
    $stageDir = Join-Path $DistDir "staging_portable"
    $zipPath = Join-Path $DistDir "RustFlix-portable-$version-win64.zip"
    if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force }
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

    New-Item -ItemType Directory -Path $stageDir -Force | Out-Null
    Copy-Item $ReleaseExe -Destination (Join-Path $stageDir "RustFlix.exe") -Force
    Copy-Item (Join-Path $RepoRoot "LICENSE") -Destination (Join-Path $stageDir "LICENSE") -Force -ErrorAction SilentlyContinue
    Copy-Item (Join-Path $RepoRoot "README.md") -Destination (Join-Path $stageDir "README.md") -Force -ErrorAction SilentlyContinue
    Set-Content -Path (Join-Path $stageDir "portable.txt") -Value "Portable mode enabled" -Encoding UTF8

    Compress-Archive -Path (Join-Path $stageDir "*") -DestinationPath $zipPath -CompressionLevel Optimal -Force
    Remove-Item $stageDir -Recurse -Force
    $zipMb = [Math]::Round((Get-Item $zipPath).Length / 1MB, 2)
    Write-Host "[OK] Portable ZIP created: $zipPath ($zipMb MB)" -ForegroundColor Green
}

# 2. Inno Setup Windows Installer (.exe)
if (-not $SkipInnoSetup) {
    $isccCmd = Get-Command iscc -ErrorAction SilentlyContinue
    $isccCandidates = @(
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe",
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")
    )
    $isccPath = if ($isccCmd) { $isccCmd.Source } else { $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1 }

    if ($isccPath) {
        Write-Host "Building Inno Setup installer with: $isccPath" -ForegroundColor Cyan
        & $isccPath "/DAppVersion=$version" $IssPath
        if ($LASTEXITCODE -ne 0) {
            throw "ISCC.exe failed with exit code $LASTEXITCODE"
        }
        $setupExe = Join-Path $DistDir "RustFlix-Installer-$version-x64.exe"
        if (Test-Path $setupExe) {
            $setupMb = [Math]::Round((Get-Item $setupExe).Length / 1MB, 2)
            Write-Host "[OK] Windows Installer created: $setupExe ($setupMb MB)" -ForegroundColor Green
        }
    } else {
        Write-Host "[INFO] Inno Setup (ISCC.exe) not found on this machine." -ForegroundColor Yellow
        Write-Host "       Install it with: winget install --id JRSoftware.InnoSetup -e" -ForegroundColor Yellow
        Write-Host "       Then re-run: powershell -NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"" -ForegroundColor Yellow
    }
}
