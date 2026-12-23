//! Limiter: a kimenet nem lépi túl a plafont.
use crate::dsp::time_coef;
use crate::{AudioPlugin, DbExt, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct Limiter { threshold_db: f32, release_ms: f32, gain: f32 }

impl Limiter {
    pub fn new(threshold_db: f32, release_ms: f32) -> Self { Self { threshold_db, release_ms, gain: 1.0 } }
    pub fn threshold_db(&self) -> f32 { self.threshold_db }
}

impl AudioPlugin for Limiter {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let ceil = self.threshold_db.to_linear();
        let rel = time_coef(self.release_ms, SAMPLE_RATE);
        input.iter().map(|&x| {
            let a = x.abs();
            let target = if a > ceil { ceil / a } else { 1.0 };
            self.gain = if target < self.gain { target } else { rel * self.gain + (1.0 - rel) * target };
            x * self.gain
        }).collect()
    }
    fn name(&self) -> &str { "Limiter" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![HostControl::new("Threshold", self.threshold_db, -60.0, 0.0), HostControl::new("Release (ms)", self.release_ms, 1.0, 100.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_exceeds_ceiling() {
        let mut l = Limiter::new(-1.0, 50.0);
        let ceil = (-1.0f32).to_linear();
        let out = l.process(&[0.9, 1.0, 3.0, -2.0, -1.0, 0.2], 6);
        assert!(out.iter().all(|&x| x.abs() <= ceil + 1e-6));
    }

    #[test]
    fn quiet_signal_untouched() {
        let mut l = Limiter::new(-3.0, 50.0);
        let out = l.process(&[0.5, 0.3, 0.7, -0.4, 0.6], 5);
        assert!((out[0] - 0.5).abs() < 0.01);
    }
}
