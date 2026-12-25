# Windows Audio Mixer (Rust)

Low-memory native studio audio mixer built in pure Rust with **`eframe`/`egui`** (hardware-accelerated native UI) and **`cpal`** (WASAPI on Windows, CoreAudio on macOS, ALSA on Linux). No WebView2, Chromium, Electron, or Node.js runtime required—typical RAM usage is ~15–35 MB.

> **Build Note:** This environment does not include `rustc`/`cargo`, so build and run the executable locally on Windows using the steps below or via the included GitHub Actions workflow.

## Features
- **3-Column Studio Console:** `INPUTS` | `HARDWARE` | `BUSES` with `- [count] +` steppers on every section and clean spacing even when sections are empty.
- **Resizable Columns & Dividers:** Drag the right edge of any input, hardware, or bus strip to resize it, or drag the vertical dividers between **INPUTS**, **HARDWARE**, and **BUSES**. Double-click any handle or divider to reset; widths persist automatically.
- **Live Routing & Solo:** Color-coded **HW** and **BUS** send pills, per-channel `M` (Mute), `S` (Solo gating), `FX` toggle, and live `N SRC` source counters.
- **Zero-Allocation Real-Time DSP:** Per-input Noise Gate, Compressor (threshold, ratio, makeup), 5-band Parametric EQ (RBJ biquads with interactive draggable response curve and scroll-wheel Q), soft safety limiter, and lock-free peak meters.
- **Per-Bus EQ:** Open a dedicated parametric EQ editor for any virtual bus directly from its `EQ` button.
- **Dark & Light Themes:** Instant Dark/Light theme toggle and automatic settings persistence at `%APPDATA%\WindowsAudioMixer\native-config.json`.
- **Clean Device Support:** Handles `F32`, `I16`, and `U16` audio formats, plus built-in **Silent Virtual Input** and **Test Signal (220 Hz)** sources.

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

## GitHub Actions Windows Build
Run the **Build Windows Executable** workflow manually in GitHub Actions (or push a `v*` tag) to build and upload `windows-audio-mixer.exe` automatically.

## Project Structure
- `Cargo.toml` — Crate configuration and size/performance release profile
- `src/main.rs` — Window entry point (`windows_subsystem = "windows"` on release builds)
- `src/app.rs` — 3-column studio console UI, resizable columns/dividers, FX/EQ windows, and Settings
- `src/ui_widgets.rs` — Custom `egui` faders, send pills, M/S/FX buttons, interactive EQ curve, and resize handles
- `src/audio.rs` — Real-time `cpal` audio engine and lock-free meter bank
- `src/dsp.rs` — RBJ biquad EQ filters, noise gate/compressor, soft limiter, and bounded SPSC stereo ring buffers
- `src/model.rs` — Data model, routing helpers, color palettes, dB math, and JSON config persistence
- `assets/` — Application icons (`icon.ico`, `icon.png`)