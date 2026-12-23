//! Transient shaper: a gyors és a lassú burkoló különbségéből erősíti vagy halkítja a támadást.
use crate::dsp::time_coef;
use crate::{AudioPlugin, DbExt, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct Transient { attack_db: f32, release_db: f32, shape_amount: f32, threshold_db: f32, fast: f32, slow: f32 }

impl Transient {
    /// `attack_db`: a támadás dB-ben, `release_db`: a lecsengés dB-ben, `shape_amount`: 0..1, `threshold_db`: e szint alatt nem nyúl a jelhez.
    pub fn new(attack_db: f32, release_db: f32, shape_amount: f32, threshold_db: f32) -> Self {
        Self { attack_db, release_db, shape_amount, threshold_db, fast: 0.0, slow: 0.0 }
    }
    pub fn attack_db(&self) -> f32 { self.attack_db }
}

impl AudioPlugin for Transient {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let (cf, cs) = (time_coef(1.0, SAMPLE_RATE), time_coef(30.0, SAMPLE_RATE));
        let gate = self.threshold_db.to_linear();
        input.iter().map(|&x| {
            let a = x.abs();
            self.fast = cf * self.fast + (1.0 - cf) * a;
            self.slow = cs * self.slow + (1.0 - cs) * a;
            if self.slow < gate { return x; }
            let t = ((self.fast - self.slow) / (self.slow + 1e-9)).clamp(-1.0, 1.0);
            let gain_db = if t > 0.0 { self.attack_db * t } else { self.release_db * -t } * self.shape_amount;
            x * gain_db.to_linear()
        }).collect()
    }
    fn name(&self) -> &str { "Transient" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![
            HostControl::new("Attack (dB)", self.attack_db, -20.0, 20.0),
            HostControl::new("Release (dB)", self.release_db, -20.0, 20.0),
            HostControl::new("Shape", self.shape_amount, 0.0, 1.0),
            HostControl::new("Threshold", self.threshold_db, -60.0, 0.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn getter_and_length() {
        let mut t = Transient::new(-10.0, 5.0, 0.5, -40.0);
        assert_eq!(t.attack_db(), -10.0);
        assert_eq!(t.process(&[1.0, 2.0, 3.0, 4.0, 5.0], 5).len(), 5);
    }

    #[test]
    fn positive_attack_boosts_onset() {
        let mut input = vec![0.0; 2000];
        input.extend(vec![0.5; 12000]);
        let mut t = Transient::new(12.0, 0.0, 1.0, -60.0);
        let out = t.process(&input, input.len());
        let peak = out.iter().cloned().fold(0.0f32, f32::max);
        assert!(peak > 0.55, "peak {peak}");
        assert!((out[13999] - 0.5).abs() < 0.05, "a lecsengés végén a jel marad: {}", out[13999]);
    }
}
