#Requires -RunAsAdministrator
<#
.SYNOPSIS
    Installs a locally compiled & test-signed WAMVirtualCable driver package.
    Requires WAMVirtualCable.sys, WAMVirtualCable.cat, and WAMVirtualCable.inf in this folder.
#>
$ErrorActionPreference = "Stop"

$dir = Split-Path -Parent $MyInvocation.MyCommand.Path
$inf = Join-Path $dir "WAMVirtualCable.inf"
$sys = Join-Path $dir "WAMVirtualCable.sys"
$cat = Join-Path $dir "WAMVirtualCable.cat"

foreach ($f in @($inf, $sys)) {
    if (-not (Test-Path $f)) {
        Write-Error "Missing required file: $f`nCompile the SysVAD-based driver with Visual Studio + WDK first (see README.md)."
        exit 1
    }
}

Write-Host "Checking Windows Test Signing status..." -ForegroundColor Cyan
$bcd = (bcdedit /enum '{current}' 2>&1) -join "`n"
if ($bcd -notmatch "testsigning\s+Yes") {
    Write-Warning "Windows Test Signing Mode is currently OFF."
    Write-Host "To load a self-signed test driver locally, run:" -ForegroundColor Yellow
    Write-Host "    bcdedit /set testsigning on" -ForegroundColor Yellow
    Write-Host "then reboot Windows and run this script again." -ForegroundColor Yellow
    Write-Host "(For production/public builds, sign with SignPath or Microsoft Partner Center instead.)"
    exit 1
}

if (-not (Test-Path $cat)) {
    Write-Warning "WAMVirtualCable.cat not found. Creating a catalog is recommended via Inf2Cat (WDK) before signing."
}

$certName = "CN=WAM Virtual Cable Local Test"
$cert = Get-ChildItem Cert:\LocalMachine\My | Where-Object { $_.Subject -eq $certName } | Select-Object -First 1
if (-not $cert) {
    Write-Host "Creating local test signing certificate..." -ForegroundColor Cyan
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $certName -CertStoreLocation "Cert:\LocalMachine\My"
}

$cerPath = Join-Path $dir "WAMTestCert.cer"
Export-Certificate -Cert $cert -FilePath $cerPath -Force | Out-Null
Import-Certificate -FilePath $cerPath -CertStoreLocation "Cert:\LocalMachine\Root" | Out-Null
Import-Certificate -FilePath $cerPath -CertStoreLocation "Cert:\LocalMachine\TrustedPublisher" | Out-Null

$signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue
if ($signtool) {
    Write-Host "Signing WAMVirtualCable.sys..." -ForegroundColor Cyan
    & $signtool.Source sign /v /s My /n "WAM Virtual Cable Local Test" /fd SHA256 $sys
    if (Test-Path $cat) {
        & $signtool.Source sign /v /s My /n "WAM Virtual Cable Local Test" /fd SHA256 $cat
    }
} else {
    Write-Warning "signtool.exe not found in PATH. Make sure your .sys/.cat files are already signed before installing."
}

Write-Host "Installing driver package via pnputil..." -ForegroundColor Cyan
pnputil /add-driver $inf /install
Write-Host "Done! Open Windows Audio Mixer -> Settings -> Virtual Cables and click Refresh Devices." -ForegroundColor Green
