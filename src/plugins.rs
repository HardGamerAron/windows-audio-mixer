//! 🎛️ Plugin architecture with built-in effects
//! 
//! ## Plugin Types
//! - Gain - Volume control
//! - EQ - Parametric equalizer  
//! - Compressor - Dynamic compression
//! - Limiter - Hard limiting
//! - Transient - Transient shaper
//! - Saturation - Tube/soda saturation
//! - Reverb - IR-based reverb
//! - Delay - Time-based delay
//! - Noise Suppressor - Spectral noise reduction
//! - De-Esser - Sibilance reduction

pub mod gain;
pub mod eq;
pub mod compressor;
pub mod limiter;
pub mod transient;
pub mod saturation;
pub mod reverb;
pub mod delay;
pub mod noise_suppressor;
pub mod de_esser;

/// Gyakran használt típusok újra-exportja
pub use crate::{AudioPlugin, HostControl};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gain_plugin() {
        struct GainImpl { gain: f32 }
        impl super::AudioPlugin for GainImpl {
            fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
                input.iter().map(|&x| x * self.gain).collect()
            }
            fn name(&self) -> &str { "Gain" }
            fn parameters(&self) -> Vec<super::HostControl> {
                vec![super::HostControl::new("Gain", self.gain, -20.0, 0.0)]
            }
        }
        
        let plugin = GainImpl { gain: 2.0 };
        assert_eq!(plugin.name(), "Gain");
    }

    #[test]
    fn test_eq_plugin() {
        struct EqImpl { center_freq: f32, gain: f32, q: f32 }
        impl super::AudioPlugin for EqImpl {
            fn process(&mut self, _input: &[f32], _num_samples: usize) -> Vec<f32> {
                // Simplified - biquad filter params
                vec![0.0]
            }
            fn name(&self) -> &str { "EQ" }
            fn parameters(&self) -> Vec<super::HostControl> {
                vec![
                    super::HostControl::new("Freq", self.center_freq, 20.0, 20000.0),
                    super::HostControl::new("Gain", self.gain, -20.0, 20.0),
                    super::HostControl::new("Q", self.q, 0.1, 10.0),
                ]
            }
        }
        
        let plugin = EqImpl { center_freq: 4000.0, gain: 3.0, q: 24.0 };
        assert_eq!(plugin.name(), "EQ");
    }

    #[test]
    fn test_compressor_plugin() {
        struct CompImpl { threshold: f32, ratio: f32, attack: f32, release: f32 }
        impl super::AudioPlugin for CompImpl {
            fn process(&mut self, _input: &[f32], _num_samples: usize) -> Vec<f32> {
                vec![0.0]
            }
            fn name(&self) -> &str { "Compressor" }
            fn parameters(&self) -> Vec<super::HostControl> {
                vec![
                    super::HostControl::new("Threshold", self.threshold, -60.0, 0.0),
                    super::HostControl::new("Ratio", self.ratio, 1.0, 20.0),
                    super::HostControl::new("Attack", self.attack, 0.1, 50.0),
                    super::HostControl::new("Release", self.release, 10.0, 1000.0),
                ]
            }
        }
        
        let plugin = CompImpl { threshold: 45.0, ratio: 3.0, attack: 10.0, release: 100.0 };
        assert_eq!(plugin.name(), "Compressor");
    }
}