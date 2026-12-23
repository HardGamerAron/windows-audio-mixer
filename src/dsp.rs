//! Közös DSP segédek: dB átváltás, időállandó, biquad szűrő.
use std::f32::consts::PI;

pub trait DbExt {
    fn to_linear(self) -> f32;
    fn to_db(self) -> f32;
}
impl DbExt for f32 {
    #[inline] fn to_linear(self) -> f32 { 10f32.powf(self / 20.0) }
    #[inline] fn to_db(self) -> f32 { 20.0 * self.max(1e-9).log10() }
}

/// Egypólusú szűrő együttható adott időállandóhoz (ms).
#[inline]
pub fn time_coef(ms: f32, sr: f32) -> f32 { (-1.0 / (ms.max(0.01) * 0.001 * sr)).exp() }

/// Biquad szűrő (RBJ cookbook), transzponált direct form II.
#[derive(Debug, Clone, Copy, Default)]
pub struct Biquad { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z1: f32, z2: f32 }

impl Biquad {
    fn from_raw(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    pub fn peaking(freq: f32, gain_db: f32, q: f32, sr: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * PI * freq.clamp(10.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q.max(0.05));
        Self::from_raw(1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a)
    }
    pub fn bandpass(freq: f32, q: f32, sr: f32) -> Self {
        let w = 2.0 * PI * freq.clamp(10.0, sr * 0.49) / sr;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q.max(0.05));
        Self::from_raw(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * c, 1.0 - alpha)
    }
    /// Új együtthatók, a szűrő állapotát megtartja (nincs kattanás paraméterváltáskor).
    pub fn with_state_of(mut self, old: &Biquad) -> Self { self.z1 = old.z1; self.z2 = old.z2; self }
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}
