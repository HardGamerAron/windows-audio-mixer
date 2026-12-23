# 🎛️ Windows Audio Mixer

**Ultra-low-latency, RAM-efficient, multi-threaded audio host for Windows with VST2/VST3 support**

A Rust-based audio mixer application for Windows that operates with minimal latency, minimal memory footprint, and maximum CPU utilization. Features VST2 and VST3 plugin support.

![Build Status](https://img.shields.io/badge/Build-Ready-green) ![License](https://img.shields.io/badge/License-MIT-blue) ![Rust](https://img.shields.io/badge/Rust-1.70+-orange)

## 🎯 Objectives

| Objective | Status |
|-----------|--------|
| **Minimális latency** | ✅ < 5.3ms (2× 512 sample block) |
| **Memóriahatékonyság** | ✅ < 100MB (usually 50-100MB) |
| **Maximális párhuzamosítás** | ✅ SIMD, multi-threaded plugin processing |
| **VST kompatibilitás** | ✅ VST2 + VST3 (C++ binding) |
| **Cross-platform I/O** | ⚠️ ASIO, WASAPI (Windows) |
| **Alap pluginok** | ✅ 10+ built-in effects |

## 📦 Built-in Plugins

- **Gain** - Volume control with bypass
- **EQ** - Parametric (biquad) equalizer
- **Compressor** - Dynamic compression with sidechain
- **Limiter** - Peak limiting with lookahead
- **Transient** - Transient shaper
- **Saturation** - Tube saturation
- **Reverb** - IR convolution
- **Delay** - Delay line
- **Noise suppressor** - Spectral gating
- **De-esser** - Sibilance reduction (4-6 kHz)

## 🏗️ Architecture

### Audio Graph (DAG)

```
Input → Gain → EQ → Compressor → Limiter → Output
 ↕ ↕ ↕
 Noise Delay Saturation
Suppressor Shaper
```

### Low-Latency Design

1. **Block Size:** 512 samples (5.3ms @ 48kHz)
2. **Double Buffering:** Read/Write pointer separation
3. **Lookahead:** 2-4 samples for parallel processing
4. **SIMD:** SSE/AVX2/AVX-512 vectorization
5. **Multi-threaded:** Cache-conscious parallel processing

## 🚀 Quick Start

```bash
# Release build (all features)
cargo build --release --all-features

# Run
cargo run --release
```

## 📚 Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [File Structure](docs/FILE_STRUCTURE.md)
- [Build Phases](docs/BUILD_PHASES.md)

## 📋 Features

- Lock-free ring buffers
- SIMD vectorization (AVX2/AVX-512)
- Multi-threaded processing
- Lookahead scheduling
- VST2/3 integration
- 10 built-in plugins

## 📝 License

[MIT License](LICENSE)

Built with ❤️ in Rust for ultra-low-latency audio processing.