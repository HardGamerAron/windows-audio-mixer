//! Kompresszor soft knee-vel.
use crate::dsp::time_coef;
use crate::{AudioPlugin, DbExt, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct CompressorPlugin { threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32, knee_db: f32, env_db: f32 }

impl CompressorPlugin {
    pub fn new(threshold_db: f32, ratio: f32, attack_ms: f32, release_ms: f32, knee_db: f32) -> Self {
        Self { threshold_db, ratio, attack_ms, release_ms, knee_db, env_db: 0.0 }
    }
    pub fn ratio(&self) -> f32 { self.ratio }
    pub fn threshold_db(&self) -> f32 { self.threshold_db }

    /// Kívánt gain reduction dB-ben (pozitív szám) egy adott szinthez.
    fn gain_reduction_db(&self, level_db: f32) -> f32 {
        let slope = 1.0 - 1.0 / self.ratio.max(1.0);
        let over = level_db - self.threshold_db;
        let knee = self.knee_db.max(0.0);
        if 2.0 * over < -knee { 0.0 }
        else if 2.0 * over.abs() <= knee { slope * (over + knee * 0.5).powi(2) / (2.0 * knee.max(1e-6)) }
        else { slope * over }
    }
}

impl AudioPlugin for CompressorPlugin {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let ca = time_coef(self.attack_ms, SAMPLE_RATE);
        let cr = time_coef(self.release_ms, SAMPLE_RATE);
        input.iter().map(|&x| {
            let target = self.gain_reduction_db(x.abs().to_db());
            let c = if target > self.env_db { ca } else { cr };
            self.env_db = c * self.env_db + (1.0 - c) * target;
            x * (-self.env_db).to_linear()
        }).collect()
    }
    fn name(&self) -> &str { "Compressor" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![
            HostControl::new("Threshold", self.threshold_db, -60.0, 0.0),
            HostControl::new("Ratio", self.ratio, 1.0, 20.0),
            HostControl::new("Attack (ms)", self.attack_ms, 0.1, 50.0),
            HostControl::new("Release (ms)", self.release_ms, 10.0, 1000.0),
            HostControl::new("Knee (dB)", self.knee_db, 0.0, 10.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getters() {
        let c = CompressorPlugin::new(-40.0, 4.0, 5.0, 50.0, 3.0);
        assert_eq!(c.ratio(), 4.0);
        assert_eq!(c.threshold_db(), -40.0);
    }

    #[test]
    fn loud_signal_is_reduced_quiet_is_not() {
        let mut c = CompressorPlugin::new(-20.0, 4.0, 1.0, 50.0, 0.0);
        let loud = c.process(&vec![0.9; 4800], 4800);
        assert!(loud[4799] < 0.5, "loud {}", loud[4799]);
        let mut c = CompressorPlugin::new(-20.0, 4.0, 1.0, 50.0, 0.0);
        let quiet = c.process(&vec![0.01; 4800], 4800);
        assert!((quiet[4799] - 0.01).abs() < 1e-4);
    }
}
