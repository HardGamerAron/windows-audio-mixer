//! Windows Audio Mixer: audio feldolgozó könyvtár (plugin lánc, beépített effektek, ring buffer).
//!
//! ## Példa
//! ```
//! use windows_audio_mixer::{engine::{shared, AudioGraph}, plugins::gain::GainPlugin};
//!
//! let mut graph = AudioGraph::new();
//! graph.add_plugin(&shared(GainPlugin::new(6.0)));
//! let out = graph.process(&[0.1, 0.2], 2);
//! assert!((out[0] - 0.2).abs() < 0.01);
//! ```

pub mod core;
pub mod dsp;
pub mod engine;
pub mod eq;
pub mod fx;
pub mod plugins;
pub mod scheduler;
pub mod vst;

pub use dsp::DbExt;

/// A beépített effektek mintavételi frekvenciája (Hz).
pub const SAMPLE_RATE: f32 = 48_000.0;

/// Minden audio plugin ezt valósítja meg.
pub trait AudioPlugin: Send {
    /// Egy blokk feldolgozása. A kimenet hossza megegyezik a bemenetével.
    fn process(&mut self, input: &[f32], num_samples: usize) -> Vec<f32>;
    /// A plugin neve.
    fn name(&self) -> &str;
    /// UI paraméterek.
    fn parameters(&self) -> Vec<HostControl>;
}

/// Plugin paraméter a UI számára.
#[derive(Debug, Clone)]
pub struct HostControl {
    pub name: String,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub display: String,
}

impl HostControl {
    pub fn new(name: &str, value: f32, min: f32, max: f32) -> Self {
        Self { name: name.to_string(), value, min, max, display: format!("{:.1}", value) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_trait() {
        struct SimplePlugin;
        impl AudioPlugin for SimplePlugin {
            fn process(&mut self, input: &[f32], _n: usize) -> Vec<f32> { input.iter().map(|&x| x * 0.5).collect() }
            fn name(&self) -> &str { "Simple" }
            fn parameters(&self) -> Vec<HostControl> { vec![] }
        }
        assert_eq!(SimplePlugin.name(), "Simple");
    }

    #[test]
    fn test_host_control() {
        let control = HostControl::new("Gain", -3.0, -20.0, 0.0);
        assert_eq!(control.name, "Gain");
        assert_eq!(control.display, "-3.0");
    }
}
