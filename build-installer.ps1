<#
.SYNOPSIS
    Builds the release binary and compiles the Windows Audio Mixer setup installer.

.DESCRIPTION
    1. Compiles the optimized native Rust binary using `cargo build --release`.
    2. Packages a portable ZIP release in `target\installer`.
    3. Locates or installs Inno Setup 6 compiler (`iscc.exe`).
    4. Compiles `installer.iss` into `Windows-Audio-Mixer-Setup-v0.1.0.exe`.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\build-installer.ps1
#>

[CmdletBinding()]
param(
    [switch]$SkipCargoBuild,
    [switch]$PortableOnly
)

$ErrorActionPreference = 'Stop'

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "         Windows Audio Mixer - Installer Builder          " -ForegroundColor White
Write-Host "==========================================================" -ForegroundColor Cyan

$ProjectRoot = $PSScriptRoot
Set-Location $ProjectRoot

# 1. Ensure release binary is compiled
$ExePath = Join-Path $ProjectRoot "target\release\windows-audio-mixer.exe"

if (-not $SkipCargoBuild -or -not (Test-Path $ExePath)) {
    Write-Host "`n[1/3] Building native Rust release binary (cargo build --release)..." -ForegroundColor Yellow
    & cargo build --release
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Cargo build failed with exit code $LASTEXITCODE."
        exit $LASTEXITCODE
    }
} else {
    Write-Host "`n[1/3] Using existing binary: $ExePath" -ForegroundColor DarkGray
}

if (-not (Test-Path $ExePath)) {
    Write-Error "Release executable not found at $ExePath"
    exit 1
}

$ExeSize = (Get-Item $ExePath).Length / 1MB
Write-Host "  -> Compiled binary size: $('{0:N2}' -f $ExeSize) MB" -ForegroundColor Green

# Ensure target\installer directory exists
$OutputDir = Join-Path $ProjectRoot "target\installer"
if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

# 2. Package Portable ZIP
Write-Host "`n[2/3] Creating portable ZIP archive..." -ForegroundColor Yellow
$ZipPath = Join-Path $OutputDir "Windows-Audio-Mixer-v0.1.0-portable.zip"
if (Test-Path $ZipPath) {
    Remove-Item $ZipPath -Force
}

$TempStaging = Join-Path $OutputDir "portable_temp"
if (Test-Path $TempStaging) {
    Remove-Item $TempStaging -Recurse -Force
}
New-Item -ItemType Directory -Path $TempStaging -Force | Out-Null

Copy-Item $ExePath -Destination $TempStaging
if (Test-Path (Join-Path $ProjectRoot "assets\icon.ico")) {
    Copy-Item (Join-Path $ProjectRoot "assets\icon.ico") -Destination $TempStaging
}
if (Test-Path (Join-Path $ProjectRoot "LICENSE")) {
    Copy-Item (Join-Path $ProjectRoot "LICENSE") -Destination (Join-Path $TempStaging "LICENSE.txt")
}
if (Test-Path (Join-Path $ProjectRoot "README.md")) {
    Copy-Item (Join-Path $ProjectRoot "README.md") -Destination (Join-Path $TempStaging "README.txt")
}

Compress-Archive -Path "$TempStaging\*" -DestinationPath $ZipPath -Force
Remove-Item $TempStaging -Recurse -Force

$ZipSize = (Get-Item $ZipPath).Length / 1MB
Write-Host "  -> Portable ZIP created: $ZipPath ($('{0:N2}' -f $ZipSize) MB)" -ForegroundColor Green

if ($PortableOnly) {
    Write-Host "`n[Done] Portable package completed." -ForegroundColor Cyan
    exit 0
}

# 3. Compile Inno Setup Installer
Write-Host "`n[3/3] Locating Inno Setup 6 compiler (iscc.exe)..." -ForegroundColor Yellow

$IsccCandidates = @(
    (Get-Command iscc.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    "C:\Program Files (x86)\Inno Setup 6\iscc.exe",
    "C:\Program Files\Inno Setup 6\iscc.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\iscc.exe",
    "C:\ProgramData\chocolatey\bin\iscc.exe"
)

$IsccPath = $null
foreach ($Candidate in $IsccCandidates) {
    if ($Candidate -and (Test-Path $Candidate)) {
        $IsccPath = $Candidate
        break
    }
}

if (-not $IsccPath) {
    Write-Host "  Inno Setup 6 compiler was not found in standard paths." -ForegroundColor Yellow
    Write-Host "  You can install it automatically using winget or chocolatey:" -ForegroundColor White
    Write-Host "    winget install --id JRSoftware.InnoSetup -e" -ForegroundColor Cyan
    Write-Host "    OR: choco install innosetup -y" -ForegroundColor Cyan
    Write-Host "`n  (The portable ZIP archive was successfully generated in $OutputDir)" -ForegroundColor Green
    exit 0
}

Write-Host "  Found Inno Setup at: $IsccPath" -ForegroundColor Green
Write-Host "  Compiling installer.iss..." -ForegroundColor DarkGray

$IssPath = Join-Path $ProjectRoot "installer.iss"
& $IsccPath $IssPath

if ($LASTEXITCODE -ne 0) {
    Write-Error "Inno Setup compilation failed with code $LASTEXITCODE."
    exit $LASTEXITCODE
}

$SetupExe = Join-Path $OutputDir "Windows-Audio-Mixer-Setup-v0.1.0.exe"
if (Test-Path $SetupExe) {
    $SetupSize = (Get-Item $SetupExe).Length / 1MB
    Write-Host "`n==========================================================" -ForegroundColor Green
    Write-Host "  SUCCESS! Windows Installer generated:" -ForegroundColor Green
    Write-Host "  $SetupExe ($('{0:N2}' -f $SetupSize) MB)" -ForegroundColor White
    Write-Host "==========================================================" -ForegroundColor Green
} else {
    Write-Warning "Inno Setup completed, but output file was not found at $SetupExe"
}
