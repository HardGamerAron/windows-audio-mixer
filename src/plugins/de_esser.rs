//! De-esser: a szibilancia sávot (bandpass) detektálja, és csak azt halkítja.
use crate::dsp::{time_coef, Biquad};
use crate::{AudioPlugin, DbExt, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct DeEsser { center_freq: f32, threshold_db: f32, attack_ms: f32, release_ms: f32, knee_db: f32, band: Biquad, env_db: f32 }

impl DeEsser {
    pub fn new(center_freq: f32, threshold_db: f32, attack_ms: f32, release_ms: f32, knee_db: f32) -> Self {
        Self { center_freq, threshold_db, attack_ms, release_ms, knee_db, band: Biquad::bandpass(center_freq, 1.5, SAMPLE_RATE), env_db: 0.0 }
    }
    pub fn center_freq(&self) -> f32 { self.center_freq }
}

impl AudioPlugin for DeEsser {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let (ca, cr) = (time_coef(self.attack_ms, SAMPLE_RATE), time_coef(self.release_ms, SAMPLE_RATE));
        let ratio = 8.0f32;
        let knee = self.knee_db.max(0.0);
        input.iter().map(|&x| {
            let band = self.band.process(x);
            let over = band.abs().to_db() - self.threshold_db;
            let target = if 2.0 * over < -knee { 0.0 } else { (1.0 - 1.0 / ratio) * (over + knee * 0.5).max(0.0) };
            let c = if target > self.env_db { ca } else { cr };
            self.env_db = c * self.env_db + (1.0 - c) * target;
            x - band * (1.0 - (-self.env_db).to_linear()) // csak a sávot halkítja
        }).collect()
    }
    fn name(&self) -> &str { "De-Esser" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![
            HostControl::new("Frequency (Hz)", self.center_freq, 3000.0, 9000.0),
            HostControl::new("Threshold (dB)", self.threshold_db, -60.0, 0.0),
            HostControl::new("Attack (ms)", self.attack_ms, 0.1, 10.0),
            HostControl::new("Release (ms)", self.release_ms, 20.0, 200.0),
            HostControl::new("Knee (dB)", self.knee_db, 0.0, 6.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sine(f: f32, amp: f32, n: usize) -> Vec<f32> { (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * f * i as f32 / SAMPLE_RATE).sin()).collect() }
    fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }

    #[test]
    fn frequency_getter() { assert_eq!(DeEsser::new(5000.0, -40.0, 5.0, 50.0, 4.0).center_freq(), 5000.0); }

    #[test]
    fn sibilance_is_reduced_low_tones_are_not() {
        let mut d = DeEsser::new(6000.0, -30.0, 1.0, 50.0, 0.0);
        let hi = d.process(&sine(6000.0, 0.5, 48000), 48000);
        assert!(rms(&hi[24000..]) < 0.5 * 0.707 * 0.7, "6 kHz csillapodik");
        let mut d = DeEsser::new(6000.0, -30.0, 1.0, 50.0, 0.0);
        let lo = d.process(&sine(200.0, 0.5, 48000), 48000);
        assert!((rms(&lo[24000..]) / (0.5 * 0.707) - 1.0).abs() < 0.05, "200 Hz marad");
    }
}
