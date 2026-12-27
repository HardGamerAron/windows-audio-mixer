#Requires -RunAsAdministrator
<#
.SYNOPSIS
    Removes the WAMVirtualCable driver package from the Windows Driver Store.
#>
$ErrorActionPreference = "Stop"

Write-Host "Searching Driver Store for WAMVirtualCable.inf..." -ForegroundColor Cyan
$raw = (pnputil /enum-drivers 2>&1) -join "`n"
$blocks = $raw -split "\r?\n\r?\n"
$removed = 0

foreach ($block in $blocks) {
    if ($block -match "WAMVirtualCable\.inf" -and $block -match "Published Name\s*:\s*(oem\d+\.inf)") {
        $oem = $Matches[1]
        Write-Host "Removing $oem..." -ForegroundColor Yellow
        pnputil /delete-driver $oem /uninstall /force
        $removed++
    }
}

if ($removed -eq 0) {
    Write-Host "No WAMVirtualCable driver package found in Driver Store." -ForegroundColor Gray
} else {
    Write-Host "Removed $removed driver package(s). Reboot Windows to complete cleanup." -ForegroundColor Green
}
