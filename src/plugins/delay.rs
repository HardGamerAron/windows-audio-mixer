//! Delay visszacsatolással (ring buffer delay line).
use crate::{AudioPlugin, HostControl, SAMPLE_RATE};

#[derive(Debug, Clone, Copy)]
pub enum DelayType { Tap, Smooth }

#[derive(Debug)]
pub struct Delay { delay_time_ms: f32, feedback: f32, mix: f32, delay_type: DelayType, buf: Vec<f32>, pos: usize, lp: f32 }

impl Delay {
    pub fn new(delay_time_ms: f32, feedback: f32, mix: f32, delay_type: DelayType) -> Self {
        Self { delay_time_ms, feedback, mix, delay_type, buf: vec![0.0; (SAMPLE_RATE * 2.0) as usize + 1], pos: 0, lp: 0.0 }
    }
    pub fn delay_time_ms(&self) -> f32 { self.delay_time_ms }
}

impl AudioPlugin for Delay {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let n = self.buf.len();
        let d = ((self.delay_time_ms * SAMPLE_RATE / 1000.0) as usize).clamp(1, n - 1);
        let fb = self.feedback.clamp(0.0, 0.95);
        input.iter().map(|&x| {
            let mut delayed = self.buf[(self.pos + n - d) % n];
            if let DelayType::Smooth = self.delay_type { self.lp += 0.5 * (delayed - self.lp); delayed = self.lp; }
            self.buf[self.pos] = x + delayed * fb;
            self.pos = (self.pos + 1) % n;
            x + delayed * self.mix
        }).collect()
    }
    fn name(&self) -> &str { "Delay" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![HostControl::new("Delay (ms)", self.delay_time_ms, 0.1, 500.0), HostControl::new("Feedback", self.feedback, 0.0, 0.95), HostControl::new("Mix", self.mix, 0.0, 1.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_time_getter() { assert_eq!(Delay::new(100.0, 0.5, 0.5, DelayType::Tap).delay_time_ms(), 100.0); }

    #[test]
    fn echo_arrives_after_delay_time() {
        let mut d = Delay::new(10.0, 0.0, 1.0, DelayType::Tap);
        let mut input = vec![0.0; 1000];
        input[0] = 1.0;
        let out = d.process(&input, 1000);
        assert!((out[480] - 1.0).abs() < 1e-6, "10 ms = 480 minta");
        assert!(out[479].abs() < 1e-6);
    }

    #[test]
    fn state_carries_over_blocks() {
        let mut d = Delay::new(10.0, 0.0, 1.0, DelayType::Tap);
        let mut a = vec![0.0; 300]; a[0] = 1.0;
        d.process(&a, 300);
        let out = d.process(&vec![0.0; 300], 300);
        assert!((out[180] - 1.0).abs() < 1e-6, "a 480. minta a 2. blokk 180. mintája");
    }
}
