//! Zajcsökkentő: gate/expander típusú (nem spektrális). A küszöb alatti jelet csillapítja.
use crate::dsp::time_coef;
use crate::{AudioPlugin, DbExt, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct NoiseSuppressor { threshold_db: f32, bandwidth: f32, attack_ms: f32, release_ms: f32, env: f32, gain: f32 }

impl NoiseSuppressor {
    /// `bandwidth`: csillapítás erőssége (1.0 = 12 dB, max. 60 dB a küszöb alatt).
    pub fn new(threshold_db: f32, bandwidth: f32, attack_ms: f32, release_ms: f32) -> Self {
        Self { threshold_db, bandwidth, attack_ms, release_ms, env: 0.0, gain: 1.0 }
    }
    pub fn threshold_db(&self) -> f32 { self.threshold_db }
}

impl AudioPlugin for NoiseSuppressor {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let thr = self.threshold_db.to_linear();
        let floor = (-(self.bandwidth * 12.0).clamp(0.0, 60.0)).to_linear();
        let (ca, cr) = (time_coef(self.attack_ms, SAMPLE_RATE), time_coef(self.release_ms, SAMPLE_RATE));
        let ce = time_coef(5.0, SAMPLE_RATE);
        input.iter().map(|&x| {
            self.env = ce * self.env + (1.0 - ce) * x.abs();
            let target = if self.env >= thr { 1.0 } else { floor };
            let c = if target > self.gain { ca } else { cr }; // nyitás = attack, zárás = release
            self.gain = c * self.gain + (1.0 - c) * target;
            x * self.gain
        }).collect()
    }
    fn name(&self) -> &str { "Noise Suppressor" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![
            HostControl::new("Threshold (dB)", self.threshold_db, -60.0, 0.0),
            HostControl::new("Strength", self.bandwidth, 0.0, 5.0),
            HostControl::new("Attack (ms)", self.attack_ms, 0.1, 50.0),
            HostControl::new("Release (ms)", self.release_ms, 10.0, 500.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_getter() { assert_eq!(NoiseSuppressor::new(-40.0, 0.5, 10.0, 100.0).threshold_db(), -40.0); }

    #[test]
    fn noise_is_attenuated_signal_passes() {
        let mut ns = NoiseSuppressor::new(-30.0, 2.0, 1.0, 20.0);
        let quiet = ns.process(&vec![0.005; 9600], 9600);
        assert!(quiet[9599] < 0.005 * 0.2, "zaj lecsökken: {}", quiet[9599]);
        let mut ns = NoiseSuppressor::new(-30.0, 2.0, 1.0, 20.0);
        let loud = ns.process(&vec![0.5; 9600], 9600);
        assert!((loud[9599] - 0.5).abs() < 0.01);
    }
}
