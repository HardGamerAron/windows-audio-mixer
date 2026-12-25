@echo off
setlocal
cd /d "%~dp0"
echo ==========================================================
echo Starting Windows Audio Mixer Installer Build...
echo ==========================================================
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-installer.ps1"
if %ERRORLEVEL% NEQ 0 (
    echo.
    echo [ERROR] Build script failed with error code %ERRORLEVEL%.
)
echo.
pause
