//! Telítés (tanh waveshaper), tone lowpass-szal.
use crate::{AudioPlugin, HostControl, SAMPLE_RATE};

#[derive(Debug)]
pub struct Saturation { amount: f32, tone: f32, mix: f32, lp: f32 }

impl Saturation {
    /// `amount`: drive (0..10), `tone`: a telített jel felső vágása Hz-ben, `mix`: 0..1.
    pub fn new(amount: f32, tone: f32, mix: f32) -> Self { Self { amount, tone, mix, lp: 0.0 } }
    pub fn amount(&self) -> f32 { self.amount }
}

impl AudioPlugin for Saturation {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let drive = 1.0 + self.amount.abs();
        let norm = 1.0 / drive.tanh();
        let k = 1.0 - (-2.0 * std::f32::consts::PI * self.tone.clamp(20.0, 20000.0) / SAMPLE_RATE).exp();
        let mix = self.mix.clamp(0.0, 1.0);
        input.iter().map(|&x| {
            let wet = (x * drive).tanh() * norm;
            self.lp += k * (wet - self.lp);
            x * (1.0 - mix) + self.lp * mix
        }).collect()
    }
    fn name(&self) -> &str { "Saturation" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![HostControl::new("Amount", self.amount, 0.0, 10.0), HostControl::new("Tone", self.tone, 20.0, 20000.0), HostControl::new("Mix", self.mix, 0.0, 1.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amount_getter() { assert_eq!(Saturation::new(0.5, 1000.0, 1.0).amount(), 0.5); }

    #[test]
    fn output_is_bounded() {
        let mut s = Saturation::new(10.0, 20000.0, 1.0);
        let out = s.process(&vec![5.0; 2000], 2000);
        assert!(out.iter().all(|v| v.abs() <= 1.001));
    }

    #[test]
    fn dry_mix_is_transparent() {
        let mut s = Saturation::new(5.0, 1000.0, 0.0);
        assert_eq!(s.process(&[0.1, -0.2, 0.3], 3), vec![0.1, -0.2, 0.3]);
    }
}
