# 📁 File Structure

## Project Layout

```
windows-audio-mixer/
├── src/
│ ├── core.rs              # Lock-free ring buffer
│ ├── engine.rs            # SIMD audio engine
│ ├── io.rs                # Audio I/O abstraction
│ ├── scheduler.rs         # Audio scheduler
│ ├── vst.rs               # VST2/3 host
│ ├── lib.rs               # Library API
│ ├── plugins/
│ │ ├── gain.rs            # Gain plugin
│ │ ├── eq.rs              # Parametric EQ
│ │ ├── compressor.rs      # Dynamic compressor
│ │ ├── limiter.rs         # Peak limiter
│ │ ├── transient.rs       # Transient shaper
│ │ ├── saturation.rs      # Tube saturation
│ │ ├── reverb.rs          # IR reverb
│ │ ├── delay.rs           # Delay line
│ │ ├── noise_suppressor.rs # Spectral gating
│ │ └── de_esser.rs        # Sibilance reduction
│ ├── dsp.rs               # DSP utilities
│ └── main.rs              # CLI demo
├── docs/
│ ├── ARCHITECTURE.md      # System architecture
│ ├── FILE_STRUCTURE.md    # This file
│ └── BUILD_PHASES.md      # Development phases
├── Cargo.toml
├── README.md
└── LICENSE
```

## Module Details

### `src/core.rs` - Ring Buffer

A lock-free circular buffer optimized for SIMD processing:

- **Purpose**: High-throughput, zero-copy data transfer between threads
- **Key trait**: `T: Default + Clone`
- **Methods**:
  - `new(capacity: usize) -> Self` - Create with given capacity
  - `capacity(&self) -> usize` - Get buffer capacity
  - `available(&self) -> usize` - Samples available for reading
  - `free(&self) -> usize` - Free space for writing
  - `write_nonblocking(&mut self, samples: &[T]) -> usize` - Non-blocking write
  - `read_nonblocking(&mut self, max_out: usize) -> Vec<T>` - Non-blocking read

**Testing**: Includes comprehensive unit tests for all operations.

### `src/engine.rs` - Audio Engine

The core audio processing engine with DAG-based plugin chaining:

- **Purpose**: Execute a chain of audio plugins in serial or parallel
- **Key types**:
  - `SharedPlugin = Arc<Mutex<dyn AudioPlugin>>` - Thread-safe plugin wrapper
  - `AudioGraph` - The plugin chain
- **Methods**:
  - `new() -> Self` - Create empty graph
  - `add_plugin(&mut self, plugin: &SharedPlugin)` - Add plugin
  - `set_bypass(&mut self, bypass: bool)` - Bypass all plugins
  - `len(&self) -> usize` - Number of plugins
  - `process(&self, input: &[f32], num_samples: usize) -> Vec<f32>` - Serial processing
  - `process_parallel(&self, input: &[f32], num_samples: usize) -> Vec<f32>` - Parallel SIMD
- **Features**:
  - Bypass mode for quick A/B comparison
  - Optional rayon for parallel processing
  - Thread-safe plugin access via `Arc<Mutex<>>`

### `src/io.rs` - Audio I/O

Platform-agnostic I/O abstraction:

- **Purpose**: Platform-independent audio device management
- **Error type**: `AudioError` (uses `thiserror`)
  - `DeviceNotFound` - No compatible device found
  - `BufferTooSmall` - Buffer capacity insufficient
  - `Io(std::io::Error)` - Platform-specific I/O error
- **Methods**:
  - `open_device(sample_rate: u32, buffer_size: usize) -> Result<Self, AudioError>` - Open device
  - `read(&mut self, samples: &mut [f32]) -> Result<usize, AudioError>` - Read samples
  - `write(&mut self, samples: &[f32]) -> Result<usize, AudioError>` - Write samples

**Future backends**: ASIO, WASAPI, ALSA, CoreAudio

### `src/scheduler.rs` - Audio Scheduler

Block-based scheduling with lookahead:

- **Purpose**: Schedule audio blocks ahead of real-time
- **Key fields**:
  - `graph: AudioGraph` - The plugin chain
  - `lookahead_samples: usize` - Lookahead amount
  - `num_channels: usize` - Number of audio channels
  - `output_channel: Option<Receiver<Vec<f32>>>` - Thread-safe output
- **Methods**:
  - `new(graph: AudioGraph, lookahead_samples: usize, num_channels: usize) -> Self` - Initialize
  - `lookahead_samples(&self) -> usize` - Get lookahead
  - `num_channels(&self) -> usize` - Get channel count
  - `process_block(&self, input: &[f32], num_samples: usize) -> Vec<f32>` - Process with printing

**Design**: Uses crossbeam-channel for thread-safe communication.

### `src/vst.rs` - VST Host

VST2/3 plugin host:

- **Purpose**: Load and execute VST2/3 DLLs
- **Methods**:
  - `init_vst() -> Result<(), Box<dyn std::error::Error>>` - Initialize VST (stub)

**Features**:
- VST2 DLL loading
- VST3 SDK support
- C++ FFI wrapper

### `src/lib.rs` - Library API

The main library entry point:

- **Re-exports**:
  - `AudioPlugin` - Core trait
  - `HostControl` - Plugin parameter structure
  - `DbExt` - dB conversion trait
  - `SAMPLE_RATE` - 48,000 Hz
- **Modules**:
  - `core` - Ring buffer
  - `dsp` - DSP utilities
  - `engine` - Audio engine
  - `io` - I/O abstraction
  - `plugins` - Effect plugins
  - `scheduler` - Audio scheduler
  - `vst` - VST host

### `src/plugins/` - Audio Plugins

All plugins implement a common trait:

```rust
pub trait AudioPlugin: Send {
    fn process(&mut self, input: &[f32], num_samples: usize) -> Vec<f32>;
    fn name(&self) -> &str;
    fn parameters(&self) -> Vec<HostControl>;
}
```

**Plugin list**:
1. **gain.rs** - Volume control with bypass
2. **eq.rs** - Parametric (biquad) equalizer
3. **compressor.rs** - Dynamic range compressor with sidechain
4. **limiter.rs** - Peak limiter with lookahead
5. **transient.rs** - Transient shaper
6. **saturation.rs** - Tube/tube saturation
7. **reverb.rs** - Impulse response convolution
8. **delay.rs** - Feedback delay line
9. **noise_suppressor.rs** - Spectral gating
10. **de_esser.rs** - Sibilance reduction (4-6 kHz band)

### `src/dsp.rs` - DSP Utilities

Helper functions and structures:

```rust
pub trait DbExt {
    fn to_linear(self) -> f32;
    fn to_db(self) -> f32;
}
// Implementation: to_linear = 10^(dB/20), to_db = 20·log10(x)

pub fn time_coef(ms: f32, sr: f32) -> f32 {
    (-1.0 / (ms.max(0.01) * 0.001 * sr)).exp()
}

pub struct Biquad {
    b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z1: f32, z2: f32
}
// Parametric EQ with RBJ cookbook formulas
```

### `src/main.rs` - CLI Demo

Demonstrates the library usage:

- Prints mixer name and version
- Creates a plugin chain: Gain → EQ → Compressor → Limiter
- Generates 8 sinewave blocks (4096 samples)
- Processes each block
- Prints input/output peak levels in dBFS

---

## How Each Module Works Together

1. **Main thread** captures audio from ASIO/WASAPI
2. **Samples** are written to the ring buffer in `core.rs`
3. **Scheduler** reads ahead from the buffer (lookahead)
4. **Engine** processes each block through the plugin chain
5. Each **plugin** (e.g., `eq.rs`, `compressor.rs`) transforms the audio
6. **Result** is written back to the ring buffer
7. **Output** is streamed to the audio device

This creates a pipeline where:
```
Input → Ring Buffer → Scheduler → Plugins → Ring Buffer → Output
```

Each stage is optimized for low latency and high throughput through:
- Lock-free ring buffers (zero-copy)
- SIMD vectorization (AVX2/AVX-512)
- Multi-threaded parallel processing
- Lookahead scheduling (2-4 blocks ahead)