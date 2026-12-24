<div align="center">

# Windows Audio Mixer

**Adaptive frosted-glass, low-latency audio mixer with per-channel FX rack, parametric EQ, and real-time Web Audio routing.**

**English** · [Français](docs/readme/README.fr.md) · [Español](docs/readme/README.es.md) · [Magyar](docs/readme/README.hu.md) · [Deutsch](docs/readme/README.de.md) · [简体中文](docs/readme/README.zh.md) · [日本語](docs/readme/README.ja.md)

![React](https://img.shields.io/badge/React-19-64748b?style=flat-square&logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-475569?style=flat-square&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-6-334155?style=flat-square&logo=vite&logoColor=white)
![Languages](https://img.shields.io/badge/i18n-7_Languages-6488b5?style=flat-square)
![License](https://img.shields.io/badge/License-MIT-4d9b7c?style=flat-square)

</div>

---

## Overview

Windows Audio Mixer is a clean, lightweight audio routing desk built around a translucent **adaptive frosted-glass UI** that adopts your light/dark system theme and custom tint colors. Create and delete input routes and output buses on the fly, shape every channel with a **7-node real-time FX rack** and **multi-band parametric EQ**, monitor **HW & BUS path latency** live, and switch across **7 languages** instantaneously.

---

## Signal Architecture

```text
┌───────────────────┐     ┌────────────────────────────────────────────────┐     ┌────────────────────┐
│   Input Sources   │ ──▶ │             Per-Route FX Rack                  │ ──▶ │   Output Buses     │
│  Mic / Line / Aux │     │  Noise Supp → Gain → De-Esser → Comp → Limiter │     │  Master / Monitor  │
│  Create & Delete  │     │         → Transient Shaper → Parametric EQ     │     │  Rename · Route    │
└───────────────────┘     └────────────────────────────────────────────────┘     └────────────────────┘
                                              │
                              ┌───────────────┴───────────────┐
                              ▼                               ▼
                   Real-Time Telemetry              System Tray Dock
                  HW / BUS Path Latency            Quick Mute & Restore
```

---

## Key Features

### Mixing & Routing
- **Dynamic Inputs & Outputs** — Create, delete, rename, and reassign input routes and output buses freely from the main rack.
- **Tactile Channel Strips** — Smooth GPU-composited dB meters with optional peak hold, scroll-wheel slider adjustment, and double-click-to-reset (`0 dB` / `100%`).
- **Clear Mute State** — Engaging **M / Mute** glows red on the button while subtly dimming and desaturating the rest of the channel strip so muted tracks stand out immediately.
- **Copy & Paste Settings** — Copy an entire FX chain, individual EQ curve, or channel settings between inputs and output buses in one click.
- **System Volumes Tab** — Dedicated Master Volume and Microphone strips with peak metering and quick mute controls.

### Real-Time FX Rack & Parametric EQ
- **Floating, Resizable Studio Windows** — Drag and resize the FX Rack and Output EQ panels with 8-direction handles.
- **7 Built-In DSP Nodes** — Organized by Beginner, Intermediate, and Advanced parameter tiers:

| Effect | Key Capabilities |
| :--- | :--- |
| **Noise Suppression** | Adaptive noise gating and rumble cleanup with live visualizer |
| **Gain & Pan** | Trim, stereo balance, and phase invert toggle |
| **De-Esser** | Sibilance detection and reduction with listen & delta monitor modes |
| **Compressor** | Threshold, ratio, attack, release, knee, and gain reduction meter |
| **Limiter** | Peak ceiling protection and fast release control |
| **Transient Shaper** | Attack and sustain punch shaping with real-time envelope view |
| **Parametric EQ** | Multi-band biquad EQ (`Peak`, `Low Shelf`, `High Shelf`, `Low Pass`, `High Pass`, `Notch`) with interactive curve editing |

### Adaptive Frosted-Glass UI
- **Auto / Dark / Light Modes** — Desaturated translucent glass with adjustable opacity, blur, and tint color picker.
- **Unified Custom Controls** — Theme-matched buttons, dropdowns with adaptive chevrons, filled-track horizontal & vertical sliders, and slim arrow-free translucent scrollbars.
- **5 Built-In UI/UX Presets** — `Studio Glass`, `Minimal Overlay`, `Deep Slate`, `Daylight Frost`, and `Compact Streamer`.
- **Interface Zoom** — Scale the entire mixer workspace smoothly from `75%` to `135%` (double-click to reset to `100%`).

### Latency Telemetry & Workflow
- **Live Latency Status Bar** — Click **HW** or **BUS** in the top bar for a real-time latency breakdown covering engine buffer, effects DSP, driver, and per-device/bus totals.
- **Hotkeys & Media Keys** — Bind custom keyboard shortcuts and hardware media keys (Play/Pause, Stop, Volume Mute/Up/Down) via the Media Session API.
- **Startup & Tray Dock** — Configure auto-start engine, startup delay, minimize-to-tray on corner `×`, and a compact floating dock for quick mute/start/restore.
- **Settings Hub** — Organized scrollable sub-tabs covering:
  - **General** — Language selector, startup & tray behavior, UI presets, zoom, hotkeys, and layout toggles.
  - **VST2 / VST3 Plugins** — Search-path management, drag-and-drop plugin library import, format filtering, and per-plugin enable toggles.
  - **Updates** — Stable / Pre-release channels, manual check, changelog history, and configurable schedules (`Every startup`, `Every day`, `Every week`, `Every month`, `Never`).
  - **License** — Full MIT license agreement with copy-to-clipboard and acceptance timestamp tracking.

### Multilingual Support (7 Languages)
Switch languages live inside **Settings → General** using the scrollable selector tab list — preferences persist across sessions:

`EN` English · `FR` Français · `ES` Español · `HU` Magyar · `DE` Deutsch · `ZH` 简体中文 · `JA` 日本語

---

## Quick Start

```bash
# Install dependencies
npm install

# Start the development server on port 3000
npm run dev

# Type-check and build for production
npm run lint
npm run build

# Preview the production build
npm run preview
```

### Build as a Native Windows Executable (`.exe`)

The project includes a lightweight **Tauri v2** desktop wrapper (`src-tauri/`) with a native Windows system tray icon, minimize-to-tray on close (`×`), and release optimizations (`lto = true`, `opt-level = 3`, `strip = true`).

- **Build locally on Windows** (requires [Rust](https://rustup.rs/) + MSVC Build Tools):
  ```bash
  npm install
  npm run desktop:build
  ```
  Output:
  - Standalone executable: `src-tauri/target/release/windows-audio-mixer.exe`
  - Installers: `src-tauri/target/release/bundle/nsis/` and `src-tauri/target/release/bundle/msi/`
- **Or build on GitHub Actions (no local Rust needed):** Push to GitHub and run **Actions → Build Windows Executable** (`.github/workflows/build-windows.yml`) to download the compiled `.exe` and installers directly.

---

## Project Structure

```text
src/
├── audio/           # Web Audio engine, DSP helpers, FX nodes, parametric EQ math
├── components/      # FX rack, EQ editor, visualizers, sliders, VST, updates, license, latency bar
├── i18n/            # Translation context, schema, and 7 locale dictionaries
├── App.tsx          # Main mixer desk, System Volumes, Settings hub, and Tray Dock
├── hotkeys.ts       # Keyboard shortcut & hardware media key presets
├── settings.ts      # Persisted app settings, UI presets, and update schedules
├── styles.css       # Adaptive frosted-glass theme, custom sliders, buttons, and scrollbars
└── theme.ts         # Dynamic CSS token generator for dark/light glass palettes
```

---

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [File Structure](docs/FILE_STRUCTURE.md)
- [Build Phases](docs/BUILD_PHASES.md)

---

## License

Licensed under the [MIT License](LICENSE).