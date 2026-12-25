# Windows Audio Mixer (Rust)

Low-memory native Windows studio audio mixer built in pure Rust with **`eframe`/`egui`** (hardware-accelerated native UI) and **`cpal`** (Windows WASAPI). No WebView2, Chromium, Electron, or Node.js runtime required—typical RAM usage is ~15–35 MB.

> **Build Note:** Build and run the executable natively on Windows using the steps below or via the included **Build Windows Executable** GitHub Actions workflow.

## Features
- **3-Column Studio Console:** `INPUTS` | `HARDWARE` | `BUSES` with `- [count] +` steppers on every section and clean spacing even when sections are empty.
- **Resizable Columns & Dividers:** Drag the right edge of any input, hardware, or bus strip to resize it, or drag the vertical dividers between **INPUTS**, **HARDWARE**, and **BUSES**. Double-click any handle or divider to reset; widths persist automatically.
- **Live Routing & Solo:** Color-coded **HW** and **BUS** send pills, per-channel `M` (Mute), `S` (Solo gating), `FX` toggle, and live `N SRC` source counters.
- **DSP Node Chains:** Every input and bus has a `DSP` window with an ordered, searchable set of effects (dynamics, EQ and filters, pitch, modulation, reverb, lo-fi, vocal, synthesis).
- **Mute Indicator:** Muted strips get a soft red glow.
- **Themes, Presets & Windows Integration:** Instant Dark/Light/Glass skins, UI presets, Windows startup registry toggle, VST2/VST3 import & folder scanning, compact tray dock, and automatic settings persistence at `%APPDATA%\WindowsAudioMixer\native-config.json`.
- **Clean Device Support:** Handles `F32`, `I16`, and `U16` WASAPI audio formats, plus built-in **Silent Virtual Input** and **Test Signal (220 Hz)** sources.

## Build & Run on Windows
1. Install Rust via [rustup.rs](https://rustup.rs/) (MSVC toolchain + Visual Studio Build Tools C++ workload).
2. Build the optimized release binary:
   ```powershell
   cargo build --release
   ```
3. Run:
   ```powershell
   .\target\release\windows-audio-mixer.exe
   ```

## Create Windows Setup Installer
To create the official Windows Setup Installer (`.exe`) and portable ZIP package:
1. Ensure [Inno Setup 6](https://jrsoftware.org/isinfo.php) is installed:
   ```powershell
   winget install --id JRSoftware.InnoSetup -e
   # or: choco install innosetup -y
   ```
2. Run the automated installer builder script:
   ```powershell
   .\build-installer.ps1
   # Or simply double-click build-installer.bat
   ```
3. The generated setup wizard will be ready in:
   `target\installer\Windows-Audio-Mixer-Setup-v0.1.0.exe`

## GitHub Actions Automated Release
The included `.github/workflows/build-windows.yml` workflow automatically builds `windows-audio-mixer.exe`, compiles the Inno Setup installer, and publishes them to GitHub Releases whenever a version tag (e.g. `v0.1.0`) is pushed.

## Project Structure
- `Cargo.toml` — Crate configuration and size/performance release profile
- `src/main.rs` — Windows native entry point (`windows_subsystem = "windows"` on release builds)
- `src/app.rs` — 3-column studio console UI, custom titlebar, tray dock, hotkeys, and EQ/DSP windows
- `src/settings_ui.rs` — Studio Settings view (General/UI/Hotkeys, VST2/VST3 import, Update Checker, License)
- `src/dsp_ui.rs` — Interactive DSP rack and parametric EQ editor UI
- `src/ui_widgets.rs` — Custom `egui` faders, switches, pills, and resize handles
- `src/audio.rs` — Real-time Windows WASAPI `cpal` audio engine and lock-free meter bank
- `src/dsp.rs` — RBJ biquad EQ filters, soft limiter, and bounded SPSC stereo ring buffers
- `src/fx.rs` / `src/nodes.rs` — Real-time DSP node catalogue and audio processors
- `src/model.rs` — Data model, routing helpers, skin palettes, dB math, and JSON config persistence
- `src/i18n.rs` — Multi-language UI strings
- `assets/` — Application icons (`icon.ico`, `icon.png`)