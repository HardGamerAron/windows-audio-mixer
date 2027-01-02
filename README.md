<div align="center">

# Windows Audio Mixer

**A low-memory native Windows studio audio mixer in pure Rust.**
`eframe`/`egui` hardware-accelerated UI + `cpal` WASAPI engine — no WebView2, no Chromium, no Electron, no Node.js runtime.

[![Rust](https://img.shields.io/badge/rust-stable-fce68f?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Version](https://img.shields.io/badge/version-v0.1.0-8a2be2)](./Cargo.toml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-0078d4?logo=windows&logoColor=white)](https://github.com/HardGamerAron/windows-audio-mixer)
[![UI](https://img.shields.io/badge/UI-eframe%20%2B%20egui-orange)](https://www.eframe.dev/)
[![Audio](https://img.shields.io/badge/audio-WASAPI%20%2F%20cpal-success)](https://github.com/RustAudio/cpal)
[![Stars](https://img.shields.io/github/stars/HardGamerAron/windows-audio-mixer?style=flat&logo=github&logoColor=white)](https://github.com/HardGamerAron/windows-audio-mixer/stargazers)

</div>

<p align="center">
  <img src="docs/screenshot.png" alt="Windows Audio Mixer — 3-column studio console" width="900">
</p>

---

## About

Windows Audio Mixer turns your Windows audio devices into a **studio-style routing console**: three columns of **Inputs**, **Hardware outputs** and **Buses**, each strip with live routing, meters, mute/solo and a full **DSP rack**.

It is deliberately **native**:

- **Pure Rust** — one binary, no web runtime. The UI is drawn by `egui` (GPU-accelerated), audio runs through `cpal` on top of **WASAPI** (shared + process loopback).
- **Low memory** — tuned release profile (LTO, stripped, `panic = abort`), lock-free meter bank, cached textures.
- **Real-time DSP** — 39 nodes across 10 categories, all parameter-driven and chainable per strip.
- **No drivers required** — works with the cables and apps you already have (Soundweave, VB-Cable, Sonar, Voicemeeter, Patchd, …), plus an optional WDK template for a custom 4-channel virtual cable driver.

---

## Features

| Area | What you get |
|---|---|
| 🎛️ **3-Column Studio Console** | `INPUTS` \| `HARDWARE` \| `BUSES` with `- [count] +` steppers on every section, live routing, solo gating, and per-strip source counters. |
| ↔️ **Resizable Columns & Dividers** | Drag any strip edge or the dividers between sections; double-click a handle to reset. Widths persist in the config. |
| 🔊 **DSP Node Chains** | Every input strip and bus has a `DSP` rack: ordered, searchable chains of **39 real-time nodes** across **10 categories** (dynamics, EQ/filters, pitch, modulation, space/reverb, character/lo-fi, vocal, synthesis). |
| 🎯 **Patchd-Style App Lasso (`APP`)** | Capture individual running Windows apps directly onto any input strip via WASAPI Process Loopback — no virtual cable needed — with a 1-click **Windows App Volume** shortcut to avoid double audio. |
| 🧩 **Virtual Cables Manager** | **Settings → Virtual Cables** auto-detects installed cable pairs (**Soundweave**, **SteelSeries Sonar**, **VB-Cable**, **Voicemeeter**, **Patchd**, **VAC**, **SAR**, **Virtual-Audio-Driver**), offers 1-click **Ensure 4 Virtual Channels** / **Auto-Pair Cables** / **Unlink All**, and binds the next free cable whenever you press **`+` on BUSES** or **`+` on INPUTS**. |
| 🖥️ **Native System Tray** | Click `×` to hide the mixer to the Windows system tray while audio keeps running; left-click restores, right-click offers **Restore** / **Exit**. |
| 🔥 **Mute Glow & Telemetry** | Muted strips get a soft red glow; peak readouts, source badges, and active glow are all toggleable. |
| 🎨 **Themes, Skins & UI Presets** | **5 skins** (`StudioGlass`, `Obsidian`, `AuroraGlass`, `MidnightViolet`, `DaylightGlass`) and **5 UI presets** (`DeepSlate`, `StudioGlass`, `MinimalOverlay`, `DaylightFrost`, `CompactStreamer`) with a purple zoom slider and scroll-wheel support. |
| 🌍 **5 Languages** | English, Hungarian (Magyar), German (Deutsch), Spanish (Español), French (Français) — switchable from General settings. |
| ⌨️ **Global Hotkeys** | 7 bindable actions (engine toggle, master mute, volume up/down, mic mute, FX bypass, tray toggle) with media-key support. |
| 🩺 **Device Formats & Sources** | Handles `F32`, `I16`, `U16` WASAPI formats across many simultaneous output streams, plus **App Capture (No Cable)**, **Silent Virtual Input**, **No Cable (Meter Only)**, and **Test Signal (220 Hz)**. |
| 💾 **Config Persistence** | Everything is saved to `%APPDATA%\WindowsAudioMixer\native-config.json` — routing, skins, hotkeys, VST imports, update schedule, and license state. |

---

## DSP Node Catalogue

| Category | Nodes |
|---|---|
| **UTILITY** | Passthrough · Noise Suppression · Gain |
| **DYNAMICS** | Sidechain Compressor · Gate · Compressor · Limiter · Downward Expander · Upward Expander · De-esser · Transient |
| **EQ & FILTER** | Sidechain EQ · EQ · High-pass · Low-pass |
| **PITCH** | Pitch Shifter · Autotune · Formant Shifter · Harmonizer |
| **MODULATION** | Chorus · Flanger · Phaser · Ring Modulator · Vibrato |
| **SPACE & REVERB** | Reverb · Delay |
| **CHARACTER & DISTORTION** | Saturator · Sub Bass · Monster |
| **LO-FI & COMMS** | Comms · Bitcrush · Comb · Squelch |
| **VOCAL** | Whisper · Intimacy · De-Breath |
| **SYNTHESIS** | Vocoder · Talkbox · Ambient |

---

## Default Hotkeys

| Action | Shortcut | Media Key |
|---|---|---|
| Start / Stop Audio Engine | `Ctrl+Shift+E` | — |
| Mute / Unmute Master Output | — | Volume Mute |
| Master Volume +5% | — | Volume Up |
| Master Volume −5% | — | Volume Down |
| Mute / Unmute Input 1 (Mic) | `Ctrl+Shift+M` | — |
| Bypass / Enable Input 1 FX Chain | `Ctrl+Shift+F` | — |
| Show / Minimize to Tray | `Ctrl+Shift+H` | — |

Hotkeys are fully configurable in **Settings → Hotkeys** and can be disabled entirely.

---

## Download & Build

### Pre-built binaries

Grab the latest **Setup wizard** and **portable ZIP** from [Releases](https://github.com/HardGamerAron/windows-audio-mixer/releases).

### Build from source

1. Install [Rust](https://rustup.rs/) (MSVC toolchain + the *Visual Studio Build Tools → C++* workload).
2. Build the optimized release binary:

   ```powershell
   cargo build --release
   ```

3. Run it:

   ```powershell
   .\target\release\windows-audio-mixer.exe
   ```

### Windows installer & portable package

1. Install [Inno Setup 6](https://jrsoftware.org/isinfo.php):

   ```powershell
   winget install --id JRSoftware.InnoSetup -e
   # or: choco install innosetup -y
   ```

2. Run the builder script:

   ```powershell
   .\build-installer.ps1
   # or double-click build-installer.bat
   ```

3. Output lands in `target\installer\`:
   - `Windows-Audio-Mixer-Setup-v0.1.0.exe` — the setup wizard
   - `Windows-Audio-Mixer-v0.1.0-portable.zip` — portable package

> The script accepts `-SkipCargoBuild` and `-PortableOnly` switches if you want finer control.

---

## GitHub Actions Release

`.github/workflows/build-windows.yml` runs on a `v*` tag push (or manually via *workflow dispatch*): it compiles the release binary, builds the Inno Setup installer, packages the portable ZIP, uploads all artifacts, and publishes them to **GitHub Releases** with auto-generated notes.

---

## Project Structure

```
windows-audio-mixer/
├── Cargo.toml                 # Crate config & minimal-RAM release profile (LTO, strip)
├── installer.iss               # Inno Setup 6 script (x64, LZMA2/ultra)
├── build-installer.ps1 / .bat # One-shot installer + portable ZIP builder
├── .github/workflows/          # Automated Windows build & release
├── assets/                     # icon.ico, icon.png, icon_64.rgba (window icon)
├── docs/                       # README screenshot & docs assets
├── src/
│   ├── main.rs                 # Native entry point (windows_subsystem = "windows")
│   ├── app.rs                  # 3-column console, titlebar, tray dock, hotkeys, EQ/DSP windows
│   ├── settings_ui.rs          # Settings view (General / Virtual Cables / VST / Updates / License)
│   ├── apps.rs                 # Running-app enumeration, WASAPI Process Loopback, volume launchers
│   ├── tray.rs                 # Zero-dependency Win32 system tray ("hidden icons")
│   ├── dsp_ui.rs               # Interactive DSP rack & parametric EQ editor
│   ├── ui_widgets.rs           # egui faders, switches, pills, app lasso, resize handles
│   ├── audio.rs                # Multi-output WASAPI engine (cpal) & lock-free meter bank
│   ├── dsp.rs                  # RBJ biquads, soft limiter, SPSC ring buffers
│   ├── fx.rs / nodes.rs        # DSP node processors & the 39-node catalogue
│   ├── model.rs                # Data model, routing helpers, palettes, dB math, JSON config
│   └── i18n.rs                 # Multi-language UI strings
└── driver/
    └── virtual-cable-starter/  # Optional WDK/SysVAD template for a custom 4-channel cable driver
```

---

## License

MIT License — © 2026 Windows Audio Mixer Contributors. See [LICENSE](./LICENSE).

---

<div align="center">

**Built with ❤️ in Rust** · [Report an issue](https://github.com/HardGamerAron/windows-audio-mixer/issues) · [Releases](https://github.com/HardGamerAron/windows-audio-mixer/releases)

</div>