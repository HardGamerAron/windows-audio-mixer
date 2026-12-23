//! Reverb (Freeverb-jellegű: 8 comb + 4 allpass szűrő).
use crate::{AudioPlugin, HostControl, SAMPLE_RATE};

#[derive(Debug)]
struct Comb { buf: Vec<f32>, idx: usize, store: f32, feedback: f32, damp: f32 }
impl Comb {
    fn process(&mut self, x: f32) -> f32 {
        let out = self.buf[self.idx];
        self.store = out * (1.0 - self.damp) + self.store * self.damp;
        self.buf[self.idx] = x + self.store * self.feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        out
    }
}
#[derive(Debug)]
struct Allpass { buf: Vec<f32>, idx: usize }
impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let b = self.buf[self.idx];
        self.buf[self.idx] = x + b * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        b - x
    }
}

#[derive(Debug)]
pub struct Reverb { decay_time: f32, mix: f32, size: f32, dampening: f32, combs: Vec<Comb>, allpass: Vec<Allpass> }

impl Reverb {
    /// `ir_length`: kompatibilitási paraméter (nincs használva, a reverb nem konvolúciós). `size`: 1..10.
    pub fn new(_ir_length: usize, decay_time: f32, mix: f32, size: f32, dampening: f32) -> Self {
        let scale = SAMPLE_RATE / 44_100.0 * (0.5 + size.clamp(0.1, 10.0) * 0.5);
        let combs = [1116usize, 1188, 1277, 1356, 1422, 1491, 1557, 1617].iter().map(|&l| {
            let len = ((l as f32 * scale) as usize).max(8);
            // RT60 -> comb visszacsatolás: -60 dB a decay_time alatt
            let feedback = 10f32.powf(-3.0 * len as f32 / (SAMPLE_RATE * decay_time.max(0.05))).min(0.98);
            Comb { buf: vec![0.0; len], idx: 0, store: 0.0, feedback, damp: dampening.clamp(0.0, 0.95) }
        }).collect();
        let allpass = [556usize, 441, 341, 225].iter().map(|&l| Allpass { buf: vec![0.0; ((l as f32 * scale) as usize).max(8)], idx: 0 }).collect();
        Self { decay_time, mix, size, dampening, combs, allpass }
    }
    pub fn decay_time(&self) -> f32 { self.decay_time }
}

impl AudioPlugin for Reverb {
    fn process(&mut self, input: &[f32], _num_samples: usize) -> Vec<f32> {
        let mix = self.mix.clamp(0.0, 1.0);
        input.iter().map(|&x| {
            let inp = x * 0.015;
            let mut wet: f32 = self.combs.iter_mut().map(|c| c.process(inp)).sum();
            for a in &mut self.allpass { wet = a.process(wet); }
            x * (1.0 - mix) + wet * 3.0 * mix
        }).collect()
    }
    fn name(&self) -> &str { "Reverb" }
    fn parameters(&self) -> Vec<HostControl> {
        vec![
            HostControl::new("Decay (s)", self.decay_time, 0.1, 10.0),
            HostControl::new("Mix", self.mix, 0.0, 1.0),
            HostControl::new("Size", self.size, 1.0, 10.0),
            HostControl::new("Dampening", self.dampening, 0.1, 1.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_getter() { assert_eq!(Reverb::new(1024, 2.0, 0.5, 1.0, 0.5).decay_time(), 2.0); }

    #[test]
    fn produces_a_tail_after_an_impulse() {
        let mut r = Reverb::new(0, 2.0, 1.0, 1.0, 0.3);
        let mut input = vec![0.0; 20000];
        input[0] = 1.0;
        let out = r.process(&input, input.len());
        assert!(out[5000..].iter().any(|v| v.abs() > 1e-4), "kell lecsengő farok");
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn dry_mix_passes_input() {
        let mut r = Reverb::new(0, 2.0, 0.0, 1.0, 0.5);
        assert_eq!(r.process(&[0.1, 0.2, 0.3], 3), vec![0.1, 0.2, 0.3]);
    }
}
