//! Gain plugin: hangerő szabályozás.
use crate::{AudioPlugin, DbExt, HostControl};

#[derive(Debug)]
pub struct GainPlugin { gain: f32, bypass: bool }

impl GainPlugin {
    pub fn new(gain_db: f32) -> Self { Self { gain: gain_db.to_linear(), bypass: false } }
    pub fn set_gain(&mut self, gain_db: f32) { self.gain = gain_db.to_linear(); }
    pub fn get_gain_db(&self) -> f32 { self.gain.to_db() }
    pub fn set_bypass(&mut self, bypass: bool) { self.bypass = bypass; }
}

impl AudioPlugin for GainPlugin {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        if self.bypass { return input.to_vec(); }
        input.iter().map(|&x| x * self.gain).collect()
    }
    fn name(&self) -> &str { "Gain" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![HostControl::new("Gain", self.gain, 0.1, 10.0), HostControl::new("dB", self.gain.to_db(), -20.0, 20.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minus_3db_is_about_0_708() {
        let mut p = GainPlugin::new(-3.0);
        let out = p.process(&[1.0, 2.0, 3.0], 3);
        assert!((out[0] - 0.708).abs() < 0.01 && (out[1] - 1.416).abs() < 0.01 && (out[2] - 2.124).abs() < 0.01);
    }

    #[test]
    fn plus_6db_is_about_double() {
        let mut p = GainPlugin::new(6.0);
        let out = p.process(&[1.0, 2.0, 3.0], 3);
        assert!((out[0] - 1.995).abs() < 0.01 && (out[2] - 5.985).abs() < 0.03);
    }

    #[test]
    fn bypass_returns_input() {
        let mut p = GainPlugin::new(10.0);
        p.set_bypass(true);
        assert_eq!(p.process(&[1.0, 2.0, 3.0], 3), vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn db_roundtrip() {
        let p = GainPlugin::new(-12.0);
        assert!((p.get_gain_db() + 12.0).abs() < 0.001);
    }
}
