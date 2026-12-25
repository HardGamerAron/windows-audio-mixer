use crate::model::{db_to_gain, EqBand, FilterKind};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Stereo Direct Form II Transposed biquad filter (RBJ Audio EQ Cookbook).
#[derive(Debug, Clone)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::identity()
    }
}

impl Biquad {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, band: &EqBand, sample_rate: f32) {
        if !band.enabled {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }

        let sr = sample_rate.max(8_000.0);
        let freq = band.freq_hz.clamp(20.0, sr * 0.48);
        let q = band.q.clamp(0.1, 18.0);
        let gain_db = band.gain_db.clamp(-18.0, 18.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a_lin = 10.0_f32.powf(gain_db / 40.0);

        let (b0, b1, b2, a0, a1, a2) = match band.kind {
            FilterKind::Peak => (
                1.0 + alpha * a_lin,
                -2.0 * cos_w0,
                1.0 - alpha * a_lin,
                1.0 + alpha / a_lin,
                -2.0 * cos_w0,
                1.0 - alpha / a_lin,
            ),
            FilterKind::LowShelf => {
                let s_term = 2.0 * a_lin.sqrt() * alpha;
                (
                    a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + s_term),
                    2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0),
                    a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - s_term),
                    (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + s_term,
                    -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0),
                    (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - s_term,
                )
            }
            FilterKind::HighShelf => {
                let s_term = 2.0 * a_lin.sqrt() * alpha;
                (
                    a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + s_term),
                    -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0),
                    a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - s_term),
                    (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + s_term,
                    2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0),
                    (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - s_term,
                )
            }
            FilterKind::LowPass => (
                (1.0 - cos_w0) * 0.5,
                1.0 - cos_w0,
                (1.0 - cos_w0) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterKind::HighPass => (
                (1.0 + cos_w0) * 0.5,
                -(1.0 + cos_w0),
                (1.0 + cos_w0) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterKind::Notch => (
                1.0,
                -2.0 * cos_w0,
                1.0,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
        };

        let inv_a0 = 1.0 / a0.max(1e-7);
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let out_l = self.b0 * l + self.z1_l;
        self.z1_l = self.b1 * l - self.a1 * out_l + self.z2_l;
        self.z2_l = self.b2 * l - self.a2 * out_l;

        let out_r = self.b0 * r + self.z1_r;
        self.z1_r = self.b1 * r - self.a1 * out_r + self.z2_r;
        self.z2_r = self.b2 * r - self.a2 * out_r;

        (out_l, out_r)
    }

    pub fn magnitude_db(&self, freq_hz: f32, sample_rate: f32) -> f32 {
        let w = 2.0 * PI * freq_hz.clamp(10.0, sample_rate * 0.49) / sample_rate.max(8_000.0);
        let cw1 = w.cos();
        let sw1 = -w.sin();
        let cw2 = (2.0 * w).cos();
        let sw2 = -(2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cw1 + self.b2 * cw2;
        let num_im = self.b1 * sw1 + self.b2 * sw2;
        let den_re = 1.0 + self.a1 * cw1 + self.a2 * cw2;
        let den_im = self.a1 * sw1 + self.a2 * sw2;

        let num_mag = (num_re * num_re + num_im * num_im).sqrt();
        let den_mag = (den_re * den_re + den_im * den_im).sqrt().max(1e-7);
        (20.0 * (num_mag / den_mag).max(1e-6).log10()).clamp(-24.0, 24.0)
    }
}

/// Evaluates combined EQ magnitude in dB for UI plotting (no allocations).
pub fn eq_response_db(bands: &[EqBand], freq_hz: f32, sample_rate: f32) -> f32 {
    let mut tmp = Biquad::identity();
    let mut total = 0.0_f32;
    for b in bands {
        if b.enabled {
            tmp.set_coeffs(b, sample_rate);
            total += tmp.magnitude_db(freq_hz, sample_rate);
        }
    }
    total.clamp(-18.0, 18.0)
}

/// Real-time Noise Gate + Compressor with smoothed envelope follower.
#[derive(Debug, Clone, Default)]
pub struct Dynamics {
    env: f32,
    gate_gain: f32,
}

impl Dynamics {
    pub fn new() -> Self {
        Self {
            env: 0.0,
            gate_gain: 1.0,
        }
    }

    #[inline]
    pub fn process_stereo(
        &mut self,
        l: f32,
        r: f32,
        sample_rate: f32,
        gate_enabled: bool,
        gate_thresh_db: f32,
        comp_enabled: bool,
        comp_thresh_db: f32,
        comp_ratio: f32,
        comp_makeup_db: f32,
    ) -> (f32, f32) {
        let peak = l.abs().max(r.abs());
        let att = (-1.0 / (0.004 * sample_rate.max(8_000.0))).exp();
        let rel = (-1.0 / (0.085 * sample_rate.max(8_000.0))).exp();
        if peak > self.env {
            self.env = att * self.env + (1.0 - att) * peak;
        } else {
            self.env = rel * self.env + (1.0 - rel) * peak;
        }

        let mut gain = 1.0_f32;

        if gate_enabled {
            let thresh = db_to_gain(gate_thresh_db);
            let target = if self.env >= thresh { 1.0 } else { 0.0 };
            let smooth = if target > self.gate_gain { 0.04 } else { 0.002 };
            self.gate_gain += (target - self.gate_gain) * smooth;
            gain *= self.gate_gain;
        } else {
            self.gate_gain = 1.0;
        }

        if comp_enabled {
            let env_db = 20.0 * self.env.max(1e-6).log10();
            if env_db > comp_thresh_db {
                let ratio = comp_ratio.max(1.0);
                let over = env_db - comp_thresh_db;
                let reduced = over / ratio;
                let gr_db = reduced - over;
                gain *= 10.0_f32.powf(gr_db / 20.0);
            }
            gain *= 10.0_f32.powf(comp_makeup_db / 20.0);
        }

        (l * gain, r * gain)
    }
}

/// Bounded lock-free SPSC stereo ring buffer (fixed capacity = low predictable RAM).
pub struct StereoRingBuffer {
    buf: Box<[std::cell::UnsafeCell<f32>]>,
    mask: usize, // capacity_floats - 1 (must be power of two)
    write_pos: AtomicUsize,
    read_pos: AtomicUsize,
}

// Safety: Single-producer (input callback) and single-consumer (output mixer callback).
unsafe impl Send for StereoRingBuffer {}
unsafe impl Sync for StereoRingBuffer {}

impl StereoRingBuffer {
    /// Creates a stereo ring buffer with `frames_pow2` stereo frames (must be power of two).
    pub fn new(frames_pow2: usize) -> Self {
        let len = (frames_pow2 * 2).next_power_of_two();
        let mut v = Vec::with_capacity(len);
        for _ in 0..len {
            v.push(std::cell::UnsafeCell::new(0.0));
        }
        Self {
            buf: v.into_boxed_slice(),
            mask: len - 1,
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
        }
    }

    #[inline]
    pub fn push_frame(&self, l: f32, r: f32) {
        let w = self.write_pos.load(Ordering::Relaxed);
        let r_pos = self.read_pos.load(Ordering::Acquire);
        let cap = self.mask + 1;
        if w.wrapping_sub(r_pos) >= cap - 2 {
            // Buffer full: drop oldest frame cleanly to prevent runaway latency
            self.read_pos.store(r_pos.wrapping_add(2), Ordering::Release);
        }
        unsafe {
            *self.buf[w & self.mask].get() = l;
            *self.buf[(w + 1) & self.mask].get() = r;
        }
        self.write_pos.store(w.wrapping_add(2), Ordering::Release);
    }

    #[inline]
    pub fn pop_frame(&self) -> (f32, f32) {
        let r_pos = self.read_pos.load(Ordering::Relaxed);
        let w = self.write_pos.load(Ordering::Acquire);
        if w.wrapping_sub(r_pos) < 2 {
            return (0.0, 0.0);
        }
        let (l, r) = unsafe {
            (
                *self.buf[r_pos & self.mask].get(),
                *self.buf[(r_pos + 1) & self.mask].get(),
            )
        };
        self.read_pos.store(r_pos.wrapping_add(2), Ordering::Release);
        (l, r)
    }
}

#[inline]
pub fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.92 {
        x
    } else {
        x.tanh()
    }
}
