//! Parametrikus EQ (peaking biquad).
use crate::dsp::Biquad;
use crate::{AudioPlugin, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct EqPlugin { center_freq: f32, gain_db: f32, q: f32, filter: Biquad }

impl EqPlugin {
    pub fn new(center_freq: f32, gain_db: f32, q: f32) -> Self {
        Self { center_freq, gain_db, q, filter: Biquad::peaking(center_freq, gain_db, q, SAMPLE_RATE) }
    }
    fn rebuild(&mut self) { self.filter = Biquad::peaking(self.center_freq, self.gain_db, self.q, SAMPLE_RATE).with_state_of(&self.filter); }
    pub fn set_center_freq(&mut self, freq: f32) { self.center_freq = freq; self.rebuild(); }
    pub fn set_gain(&mut self, gain_db: f32) { self.gain_db = gain_db; self.rebuild(); }
    pub fn set_q(&mut self, q: f32) { self.q = q; self.rebuild(); }
}

impl AudioPlugin for EqPlugin {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        input.iter().map(|&x| self.filter.process(x)).collect()
    }
    fn name(&self) -> &str { "EQ" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![HostControl::new("Freq (Hz)", self.center_freq, 20.0, 20000.0), HostControl::new("Gain (dB)", self.gain_db, -20.0, 20.0), HostControl::new("Q", self.q, 0.1, 10.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sine(f: f32, n: usize) -> Vec<f32> { (0..n).map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / SAMPLE_RATE).sin()).collect() }
    fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }

    #[test]
    fn boost_at_center_frequency() {
        let mut eq = EqPlugin::new(1000.0, 6.0, 1.0);
        let out = eq.process(&sine(1000.0, 48000), 48000);
        let ratio = rms(&out[24000..]) / rms(&sine(1000.0, 48000)[24000..]);
        assert!((ratio - 1.995).abs() < 0.05, "ratio {ratio}");
    }

    #[test]
    fn far_frequency_unaffected() {
        let mut eq = EqPlugin::new(1000.0, 12.0, 4.0);
        let out = eq.process(&sine(100.0, 48000), 48000);
        let ratio = rms(&out[24000..]) / rms(&sine(100.0, 48000)[24000..]);
        assert!((ratio - 1.0).abs() < 0.05, "ratio {ratio}");
    }

    #[test]
    fn zero_gain_is_transparent() {
        let mut eq = EqPlugin::new(500.0, 0.0, 1.0);
        let input = sine(300.0, 1000);
        let out = eq.process(&input, 1000);
        assert!(input.iter().zip(&out).all(|(a, b)| (a - b).abs() < 1e-4));
    }
}
