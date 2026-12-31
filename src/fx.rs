//! Real-time processors for every DSP node. All memory is allocated in `NodeProc::new`
//! (on the UI thread); `update` and `process` never allocate.
use crate::dsp::Biquad;
use crate::model::{db_to_gain, EqBand, FilterKind};
use crate::nodes::{DspNode, NodeKind};
use nnnoiseless::DenoiseState;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

const FRAME: usize = DenoiseState::FRAME_SIZE;
const FFT: usize = 1024;
const HOP: usize = 256;

#[inline]
fn to_db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

/// Peak envelope follower with separate attack and release.
#[derive(Clone, Copy, Default)]
struct Env {
    v: f32,
    a: f32,
    r: f32,
}

impl Env {
    fn new(att_ms: f32, rel_ms: f32, sr: f32) -> Self {
        let k = |ms: f32| (-1.0 / (ms.max(0.05) * 0.001 * sr)).exp();
        Self { v: 0.0, a: k(att_ms), r: k(rel_ms) }
    }
    fn set(&mut self, att_ms: f32, rel_ms: f32, sr: f32) {
        let v = self.v;
        *self = Self::new(att_ms, rel_ms, sr);
        self.v = v;
    }
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let x = x.abs();
        let k = if x > self.v { self.a } else { self.r };
        self.v = k * self.v + (1.0 - k) * x;
        self.v
    }
}

/// Topology-preserving state variable filter (low / band / high from one tick).
#[derive(Clone, Copy, Default)]
struct Svf {
    g: f32,
    k: f32,
    s1: f32,
    s2: f32,
}

impl Svf {
    fn set(&mut self, hz: f32, q: f32, sr: f32) {
        self.g = (PI * hz.clamp(20.0, sr * 0.45) / sr).tan();
        self.k = 1.0 / q.max(0.1);
    }
    /// Returns (low, band normalised to unity peak, high).
    #[inline]
    fn run(&mut self, x: f32) -> (f32, f32, f32) {
        let a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        let v3 = x - self.s2;
        let v1 = a1 * self.s1 + a1 * self.g * v3;
        let v2 = self.s2 + self.g * v1;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        (v2, v1 * self.k, x - self.k * v1 - v2)
    }
}

/// Circular delay line with fractional read.
struct Line {
    buf: Vec<f32>,
    w: usize,
}

impl Line {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(4)], w: 0 }
    }
    #[inline]
    fn push(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w = (self.w + 1) % self.buf.len();
    }
    /// `delay` = 1.0 is the most recently pushed sample.
    #[inline]
    fn tap(&self, delay: f32) -> f32 {
        let n = self.buf.len();
        let d = delay.clamp(1.0, (n - 2) as f32);
        let i = d as usize;
        let f = d - i as f32;
        let a = self.buf[(self.w + n - i) % n];
        let b = self.buf[(self.w + n - i - 1) % n];
        a + (b - a) * f
    }
}

/// Delay-line pitch shifter: two crossfaded taps sweeping through a short window.
struct Shifter {
    line: Line,
    phase: f32,
    window: f32,
}

impl Shifter {
    fn new(sr: f32) -> Self {
        let window = sr * 0.045;
        Self { line: Line::new(window as usize + 8), phase: 0.0, window }
    }
    #[inline]
    fn run(&mut self, x: f32, ratio: f32) -> f32 {
        self.line.push(x);
        self.phase = (self.phase + (1.0 - ratio) / self.window).rem_euclid(1.0);
        let p2 = (self.phase + 0.5).fract();
        let g1 = (PI * self.phase).sin().powi(2);
        self.line.tap(1.0 + self.phase * self.window) * g1
            + self.line.tap(1.0 + p2 * self.window) * (1.0 - g1)
    }
}

struct Noise(u32);

impl Noise {
    #[inline]
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn fft(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = if inverse { TAU } else { -TAU } / len as f32;
        let (ws, wc) = ang.sin_cos();
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0_f32, 0.0_f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wc - ci * ws, cr * ws + ci * wc);
            }
        }
        len <<= 1;
    }
}

/// Short-time spectral processor used by the formant and whisper effects (mono).
struct Spectral {
    input: Vec<f32>,
    output: Vec<f32>,
    pos: usize,
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    mag: Vec<f32>,
    env: Vec<f32>,
}

impl Spectral {
    fn new() -> Self {
        Self {
            input: vec![0.0; FFT],
            output: vec![0.0; FFT],
            pos: 0,
            window: (0..FFT).map(|i| 0.5 - 0.5 * (TAU * i as f32 / FFT as f32).cos()).collect(),
            re: vec![0.0; FFT],
            im: vec![0.0; FFT],
            mag: vec![0.0; FFT / 2 + 1],
            env: vec![0.0; FFT / 2 + 1],
        }
    }

    /// `ratio` moves the spectral envelope; `whisper` randomises phase.
    fn run(&mut self, x: f32, ratio: f32, whisper: bool, rng: &mut Noise) -> f32 {
        self.input[FFT - HOP + self.pos] = x;
        let out = self.output[self.pos];
        self.pos += 1;
        if self.pos < HOP {
            return out;
        }
        self.pos = 0;
        self.output.copy_within(HOP.., 0);
        self.output[FFT - HOP..].fill(0.0);
        for i in 0..FFT {
            self.re[i] = self.input[i] * self.window[i];
            self.im[i] = 0.0;
        }
        self.input.copy_within(HOP.., 0);
        fft(&mut self.re, &mut self.im, false);

        let half = FFT / 2;
        for k in 0..=half {
            self.mag[k] = self.re[k].hypot(self.im[k]);
        }
        // Spectral envelope: moving average of the magnitude.
        let radius = 6;
        for k in 0..=half {
            let lo = k.saturating_sub(radius);
            let hi = (k + radius).min(half);
            self.env[k] = self.mag[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
        }
        for k in 0..=half {
            if whisper {
                let (s, c) = (rng.next() * PI).sin_cos();
                let tilt = (k as f32 / 40.0).min(1.0); // thin out the voiced low end
                self.re[k] = self.env[k] * tilt * c;
                self.im[k] = self.env[k] * tilt * s;
            } else {
                let src = (k as f32 / ratio).min(half as f32);
                let i = src as usize;
                let f = src - i as f32;
                let moved = self.env[i] + (self.env[(i + 1).min(half)] - self.env[i]) * f;
                let g = (moved / (self.env[k] + 1e-6)).min(8.0);
                self.re[k] *= g;
                self.im[k] *= g;
            }
        }
        self.im[0] = 0.0;
        self.im[half] = 0.0;
        for k in 1..half {
            self.re[FFT - k] = self.re[k];
            self.im[FFT - k] = -self.im[k];
        }
        fft(&mut self.re, &mut self.im, true);
        // Hann analysis + synthesis at 75% overlap sums to 1.5.
        let norm = 1.0 / (FFT as f32 * 1.5);
        for i in 0..FFT {
            self.output[i] += self.re[i] * self.window[i] * norm;
        }
        out
    }
}

struct Comb {
    line: Line,
    len: f32,
    store: f32,
}

/// Freeverb-style tank for one channel.
struct Tank {
    combs: Vec<Comb>,
    allpass: Vec<(Line, f32)>,
}

impl Tank {
    fn new(sr: f32, spread: f32) -> Self {
        let scale = sr / 44_100.0;
        let comb_len = [1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0];
        let ap_len = [556.0, 441.0, 341.0, 225.0];
        Self {
            combs: comb_len
                .iter()
                .map(|l| {
                    let len = (l + spread) * scale;
                    Comb { line: Line::new(len as usize + 4), len, store: 0.0 }
                })
                .collect(),
            allpass: ap_len
                .iter()
                .map(|l| {
                    let len = (l + spread) * scale;
                    (Line::new(len as usize + 4), len)
                })
                .collect(),
        }
    }
    fn run(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let mut out = 0.0;
        for c in &mut self.combs {
            let y = c.line.tap(c.len);
            c.store = y * (1.0 - damp) + c.store * damp;
            c.line.push(x + c.store * feedback);
            out += y;
        }
        for (line, len) in &mut self.allpass {
            let d = line.tap(*len);
            line.push(out + d * 0.5);
            out = d - out;
        }
        out
    }
}

struct Denoise {
    state: [Box<DenoiseState<'static>>; 2],
    input: [[f32; FRAME]; 2],
    output: [[f32; FRAME]; 2],
    pos: usize,
}

pub struct NodeMeter {
    pub l_db: AtomicU32,
    pub r_db: AtomicU32,
    pub gr_db: AtomicU32,
    pub aux_a: AtomicU32,
    pub aux_b: AtomicU32,
    pub audition: AtomicU8,
}

#[derive(Clone, Copy, Debug)]
pub struct NodeMeterSnap {
    pub l_db: f32,
    pub r_db: f32,
    pub gr_db: f32,
    pub aux_a: f32,
    pub aux_b: f32,
}

impl Default for NodeMeterSnap {
    fn default() -> Self {
        Self { l_db: -60.0, r_db: -60.0, gr_db: 0.0, aux_a: 0.0, aux_b: 0.0 }
    }
}

impl NodeMeter {
    pub fn new() -> Self {
        Self {
            l_db: AtomicU32::new((-60.0_f32).to_bits()),
            r_db: AtomicU32::new((-60.0_f32).to_bits()),
            gr_db: AtomicU32::new(0.0_f32.to_bits()),
            aux_a: AtomicU32::new(0.0_f32.to_bits()),
            aux_b: AtomicU32::new(0.0_f32.to_bits()),
            audition: AtomicU8::new(0),
        }
    }

    pub fn snapshot(&self) -> NodeMeterSnap {
        NodeMeterSnap {
            l_db: f32::from_bits(self.l_db.load(Ordering::Relaxed)),
            r_db: f32::from_bits(self.r_db.load(Ordering::Relaxed)),
            gr_db: f32::from_bits(self.gr_db.load(Ordering::Relaxed)),
            aux_a: f32::from_bits(self.aux_a.load(Ordering::Relaxed)),
            aux_b: f32::from_bits(self.aux_b.load(Ordering::Relaxed)),
        }
    }
}

pub struct NodeProc {
    pub kind: NodeKind,
    pub meter: Arc<NodeMeter>,
    sr: f32,
    p: [f32; 8],
    env: [Env; 8],
    svf: [Svf; 32],
    bq: Vec<Biquad>,
    lines: Vec<Line>,
    shifters: Vec<Shifter>,
    tanks: Vec<Tank>,
    spectral: Option<Box<Spectral>>,
    denoise: Option<Box<Denoise>>,
    pitch_buf: Vec<f32>,
    rng: Noise,
    phase: f32,
    lfo: f32,
    gain: f32,
    ratio: f32,
    target: f32,
    hold: [f32; 2],
    count: u32,
    flip: f32,
    prev: f32,
    mtr_l: f32,
    mtr_r: f32,
    mtr_gr: f32,
    mtr_a: f32,
    mtr_b: f32,
    mtr_tick: u32,
}

impl NodeProc {
    pub fn new(node: &DspNode, sr: f32) -> Self {
        let kind = node.kind;
        let mut s = Self {
            kind,
            meter: Arc::new(NodeMeter::new()),
            sr,
            p: [0.0; 8],
            env: [Env::default(); 8],
            svf: [Svf::default(); 32],
            bq: Vec::new(),
            lines: Vec::new(),
            shifters: Vec::new(),
            tanks: Vec::new(),
            spectral: None,
            denoise: None,
            pitch_buf: Vec::new(),
            rng: Noise(0x9e37_79b9 ^ node.id as u32 | 1),
            phase: 0.0,
            lfo: 0.0,
            gain: 1.0,
            ratio: 1.0,
            target: 1.0,
            hold: [0.0; 2],
            count: 0,
            flip: 1.0,
            prev: 0.0,
            mtr_l: 0.0,
            mtr_r: 0.0,
            mtr_gr: 0.0,
            mtr_a: 0.0,
            mtr_b: 0.0,
            mtr_tick: 0,
        };
        use NodeKind::*;
        match kind {
            Eq => s.bq = vec![Biquad::identity(); 16],
            HighPass | LowPass => s.bq = vec![Biquad::identity(); 2],
            Chorus | Flanger | Vibrato => s.lines = (0..2).map(|_| Line::new((sr * 0.05) as usize)).collect(),
            Delay => s.lines = (0..2).map(|_| Line::new((sr * 1.6) as usize)).collect(),
            Comb => s.lines = (0..2).map(|_| Line::new((sr / 40.0) as usize)).collect(),
            PitchShifter => {
                s.shifters = vec![Shifter::new(sr)];
                s.spectral = Some(Box::new(Spectral::new()));
            }
            Autotune => {
                s.shifters = vec![Shifter::new(sr)];
                s.pitch_buf = vec![0.0; 768];
            }
            Harmonizer => s.shifters = (0..3).map(|_| Shifter::new(sr)).collect(),
            Monster => s.shifters = vec![Shifter::new(sr)],
            FormantShifter | Whisper => s.spectral = Some(Box::new(Spectral::new())),
            Reverb => s.tanks = vec![Tank::new(sr, 0.0), Tank::new(sr, 23.0)],
            NoiseSuppression => {
                s.denoise = Some(Box::new(Denoise {
                    state: [DenoiseState::new(), DenoiseState::new()],
                    input: [[0.0; FRAME]; 2],
                    output: [[0.0; FRAME]; 2],
                    pos: 0,
                }))
            }
            _ => {}
        }
        // Envelope timings that never change.
        for e in &mut s.env {
            *e = Env::new(5.0, 90.0, sr);
        }
        match kind {
            Transient => {
                s.env[0] = Env::new(1.0, 80.0, sr);
                s.env[1] = Env::new(25.0, 80.0, sr);
                s.env[2] = Env::new(1.0, 300.0, sr);
            }
            DeEsser => s.env[0] = Env::new(1.0, 50.0, sr),
            Vocoder => {
                for e in &mut s.env {
                    *e = Env::new(3.0, 25.0, sr);
                }
            }
            _ => {}
        }
        s.update(node);
        s
    }

    fn band(&self, kind: FilterKind, hz: f32) -> EqBand {
        EqBand { enabled: true, kind, freq_hz: hz, gain_db: 0.0, q: 0.707 }
    }

    /// Applies new parameter values without clearing filter or delay memory.
    pub fn update(&mut self, node: &DspNode) {
        let n = node.kind.params().len().min(8);
        for (i, dst) in self.p.iter_mut().enumerate().take(n) {
            *dst = node.param(i);
        }
        let (sr, p) = (self.sr, self.p);
        use NodeKind::*;
        match self.kind {
            Eq => {
                for (i, bq) in self.bq.iter_mut().enumerate() {
                    match node.eq_bands.get(i) {
                        Some(b) => bq.set_coeffs(b, sr),
                        None => *bq = Biquad::identity(),
                    }
                }
            }
            HighPass | LowPass => {
                let kind = if self.kind == HighPass { FilterKind::HighPass } else { FilterKind::LowPass };
                let band = self.band(kind, p[0]);
                for bq in &mut self.bq {
                    bq.set_coeffs(&band, sr);
                }
            }
            Gate => self.env[0].set(2.0, p[1], sr),
            Compressor => {
                self.env[0].set(p[2], p[3], sr);
                self.svf[0].set(p[6], 0.707, sr);
                self.svf[1].set(p[7], 0.707, sr);
            }
            Limiter => self.env[0].set(p[2], p[1], sr),
            SidechainCompressor => self.env[0].set(8.0, p[2], sr),
            DeEsser => {
                self.env[0].set(p[6], p[7], sr);
                let q = (1.5 / p[3].max(0.25)).clamp(0.3, 6.0);
                self.svf[0].set(p[2], q, sr);
                self.svf[1].set(p[2], q, sr);
                self.svf[2].set(p[2], q, sr);
            }
            SidechainEq => {
                for (i, hz) in [250.0, 700.0, 1600.0, 3500.0].iter().enumerate() {
                    self.svf[i].set(*hz, 1.0, sr); // key
                    self.svf[4 + i].set(*hz, 1.0, sr); // main left
                    self.svf[8 + i].set(*hz, 1.0, sr); // main right
                    self.env[i].set(10.0, 180.0, sr);
                }
            }
            SubBass => {
                self.svf[0].set(320.0, 0.7, sr);
                self.svf[1].set(160.0, 0.7, sr);
            }
            Monster => {
                self.svf[0].set(250.0, 0.7, sr);
                self.svf[1].set(140.0, 0.7, sr);
            }
            Comms => {
                let (lo, hi) = match p[0] as u8 {
                    0 => (350.0, 3200.0),
                    1 => (500.0, 4200.0),
                    2 => (650.0, 3800.0),
                    3 => (250.0, 5000.0),
                    _ => (60.0, 600.0),
                };
                for i in 0..2 {
                    self.svf[i].set(lo, 0.8, sr);
                    self.svf[2 + i].set(hi, 0.8, sr);
                }
            }
            Squelch => {
                self.svf[0].set(700.0, 0.7, sr);
                self.svf[1].set(5000.0, 0.7, sr);
            }
            Intimacy => self.svf[0].set(4500.0, 0.7, sr),
            DeBreath => self.svf[0].set(2000.0, 0.7, sr),
            Vocoder => {
                for i in 0..8 {
                    let hz = 180.0 * (6500.0_f32 / 180.0).powf(i as f32 / 7.0);
                    self.svf[i].set(hz, 4.0, sr); // voice analysis
                    self.svf[8 + i].set(hz, 4.0, sr); // carrier
                }
            }
            Ambient => {
                let hz = match p[0] as u8 {
                    0 => 110.0,
                    1 => 500.0,
                    4 => 2500.0,
                    _ => 6000.0,
                };
                self.svf[0].set(hz, 0.8, sr);
            }
            _ => {}
        }
    }

    #[inline]
    fn advance(&mut self, hz: f32) -> f32 {
        self.phase = (self.phase + hz / self.sr).fract();
        self.phase
    }

    /// Autocorrelation pitch detector on a 4x-decimated window.
    fn detect_pitch(&self) -> Option<f32> {
        let rate = self.sr / 4.0;
        let b = &self.pitch_buf;
        let n = b.len() / 2;
        let lo = (rate / 500.0) as usize;
        let hi = ((rate / 70.0) as usize).min(n - 1);
        let corr = |lag: usize| {
            let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
            for i in 0..n {
                let (x, y) = (b[i], b[i + lag]);
                xy += x * y;
                xx += x * x;
                yy += y * y;
            }
            if xx < 1e-3 { 0.0 } else { xy / (xx * yy).sqrt().max(1e-9) }
        };
        let mut best = (0.0_f32, 0usize);
        let mut prev = corr(lo.saturating_sub(1).max(1));
        let mut rising = false;
        for lag in lo..hi {
            let v = corr(lag);
            if v < prev && rising && prev > best.0 + 0.04 {
                best = (prev, lag - 1);
            }
            rising = v > prev;
            prev = v;
        }
        (best.0 > 0.6 && best.1 > 0).then(|| rate / best.1 as f32)
    }

    /// `sc` is the dry signal of the chosen sidechain channel (silence when none).
    pub fn process(&mut self, l: f32, r: f32, sc: (f32, f32)) -> (f32, f32) {
        use NodeKind::*;
        let (sr, p) = (self.sr, self.p);
        let mono = (l + r) * 0.5;
        let peak = l.abs().max(r.abs());
        let mix = |dry: f32, wet: f32, pct: f32| dry + (wet - dry) * (pct * 0.01);
        let scaled = |g: f32| (l * g, r * g);
        let audition = self.meter.audition.load(Ordering::Relaxed);

        self.mtr_tick = self.mtr_tick.wrapping_add(1);
        let flush_meter = self.mtr_tick & 63 == 0;

        let out = match self.kind {
            Passthrough => (l, r),
            NoiseSuppression => {
                let Some(d) = self.denoise.as_mut() else { return (l, r) };
                let i = d.pos;
                let out = (d.output[0][i] / 32768.0, d.output[1][i] / 32768.0);
                let dry = (d.input[0][i] / 32768.0, d.input[1][i] / 32768.0);
                d.input[0][i] = l * 32768.0;
                d.input[1][i] = r * 32768.0;
                d.pos += 1;
                let result = (mix(dry.0, out.0, p[0]), mix(dry.1, out.1, p[0]));
                let diff = (dry.0 - result.0).abs().max((dry.1 - result.1).abs());
                self.mtr_b = self.mtr_b * 0.995 + diff * 0.005;
                if d.pos == FRAME {
                    d.pos = 0;
                    let mut vad_sum = 0.0_f32;
                    for ch in 0..2 {
                        vad_sum += d.state[ch].process_frame(&mut d.output[ch], &d.input[ch]);
                    }
                    self.mtr_a = (vad_sum * 0.5).clamp(0.0, 1.0);
                }
                result
            }
            Gain => {
                let inv = if p[2] >= 0.5 { -1.0 } else { 1.0 };
                let g = db_to_gain(p[0]) * inv;
                let (ol, or) = (l * g * (1.0 - p[1]).min(1.0), r * g * (1.0 + p[1]).min(1.0));
                self.mtr_l = ol.abs().max(self.mtr_l * 0.9985);
                self.mtr_r = or.abs().max(self.mtr_r * 0.9985);
                (ol, or)
            }
            SidechainCompressor => {
                let key = self.env[0].run(sc.0.abs().max(sc.1.abs()));
                // Fully ducked once the key is 6 dB above the threshold.
                let amount = ((to_db(key) - p[0]) / 6.0).clamp(0.0, 1.0);
                scaled(db_to_gain(-p[1] * amount))
            }
            Gate => {
                let open = to_db(self.env[0].run(peak)) >= p[0];
                let k = if open { 0.01 } else { 0.001 };
                self.gain += (if open { 1.0 } else { 0.0 } - self.gain) * k;
                self.mtr_l = peak.max(self.mtr_l * 0.9985);
                self.mtr_a = if open { 1.0 } else { 0.0 };
                scaled(self.gain)
            }
            Compressor => {
                let mut key = mono;
                if p[6] > 21.0 {
                    key = self.svf[0].run(key).2;
                }
                if p[7] < 19900.0 {
                    key = self.svf[1].run(key).0;
                }
                let lvl_db = to_db(self.env[0].run(key));
                let thr = p[0];
                let ratio = p[1].max(1.0);
                let knee = p[4].max(0.0);
                let diff = lvl_db - thr;
                let over = if knee <= 0.01 {
                    diff.max(0.0)
                } else if 2.0 * diff <= -knee {
                    0.0
                } else if 2.0 * diff >= knee {
                    diff
                } else {
                    let x = diff + knee * 0.5;
                    (x * x) / (2.0 * knee)
                };
                let gr_db = over * (1.0 - 1.0 / ratio);
                self.mtr_l = l.abs().max(self.mtr_l * 0.9985);
                self.mtr_r = r.abs().max(self.mtr_r * 0.9985);
                self.mtr_gr = gr_db.max(self.mtr_gr * 0.998);
                if audition == 1 {
                    (key, key)
                } else {
                    scaled(db_to_gain(p[5] - gr_db))
                }
            }
            Limiter => {
                let ceil = db_to_gain(p[0]);
                let e = self.env[0].run(peak).max(peak);
                let g = if e > ceil { ceil / e } else { 1.0 };
                let gr_db = (-to_db(g)).max(0.0);
                self.mtr_l = l.abs().max(self.mtr_l * 0.9985);
                self.mtr_r = r.abs().max(self.mtr_r * 0.9985);
                self.mtr_gr = gr_db.max(self.mtr_gr * 0.998);
                scaled(g)
            }
            DownwardExpander => {
                let under = (p[0] - to_db(self.env[0].run(peak))).max(0.0);
                scaled(10.0_f32.powf(-(under * (p[1] - 1.0)).min(60.0) / 20.0))
            }
            UpwardExpander => {
                let over = (to_db(self.env[0].run(peak)) - p[0]).max(0.0);
                scaled(10.0_f32.powf((over * (p[1] - 1.0)).min(12.0) / 20.0))
            }
            DeEsser => {
                let det = self.svf[0].run(mono).1;
                let sib_l = self.svf[1].run(l).1;
                let sib_r = self.svf[2].run(r).1;
                let det_env = self.env[0].run(det);
                let det_db = to_db(det_env);
                let over = (det_db - p[0]).max(0.0);
                let ratio = p[5].max(1.0);
                let gr_db = (over * (1.0 - 1.0 / ratio)).min(p[1]);
                let atten = db_to_gain(-gr_db);
                let wet = if p[4] >= 0.5 {
                    (l - sib_l * (1.0 - atten), r - sib_r * (1.0 - atten))
                } else {
                    (l * atten, r * atten)
                };
                self.mtr_a = det_env.max(self.mtr_a * 0.9985);
                self.mtr_gr = gr_db.max(self.mtr_gr * 0.998);
                match audition {
                    1 => (det, det),
                    2 => (l - wet.0, r - wet.1),
                    _ => wet,
                }
            }
            Transient => {
                let fast = self.env[0].run(peak);
                let slow = self.env[1].run(peak);
                let tail = self.env[2].run(peak);
                let sens = 0.5 + (p[3] / 24.0) * 2.5;
                let attack = (((fast - slow) / (fast + 1e-5)) * sens).clamp(0.0, 1.0);
                let sustain = ((tail - fast) / (tail + 1e-5)).clamp(0.0, 1.0);
                let db = attack * p[0] * 0.12 + sustain * p[1] * 0.12;
                let wet_g = 10.0_f32.powf(db / 20.0);
                (mix(l, l * wet_g, p[2]), mix(r, r * wet_g, p[2]))
            }
            SidechainEq => {
                let key = (sc.0 + sc.1) * 0.5;
                let (mut a, mut b) = (l, r);
                for i in 0..4 {
                    let band = self.svf[i].run(key).1;
                    let level = to_db(self.env[i].run(band));
                    let amount = ((level - p[1]) / 12.0).clamp(0.0, 1.0) * p[0] * 0.01 * 0.85;
                    a -= self.svf[4 + i].run(l).1 * amount;
                    b -= self.svf[8 + i].run(r).1 * amount;
                }
                (a, b)
            }
            Eq | HighPass | LowPass => self.bq.iter_mut().fold((l, r), |(a, b), q| q.process_stereo(a, b)),
            PitchShifter => {
                let ratio = 2.0_f32.powf(p[0] / 12.0);
                let mut wet = self.shifters[0].run(mono, ratio);
                // Size moves the formants; the shifter already moved them by `ratio`.
                if p[1].abs() > 0.05 {
                    if let Some(s) = self.spectral.as_mut() {
                        wet = s.run(wet, 2.0_f32.powf(-p[1] / 12.0), false, &mut self.rng);
                    }
                }
                (mix(l, wet, p[2]), mix(r, wet, p[2]))
            }
            FormantShifter | Whisper => {
                let Some(s) = self.spectral.as_mut() else { return (l, r) };
                if self.kind == Whisper {
                    let wet = s.run(mono, 1.0, true, &mut self.rng);
                    (mix(l, wet, p[0]), mix(r, wet, p[0]))
                } else {
                    let wet = s.run(mono, 2.0_f32.powf(-p[0] / 12.0), false, &mut self.rng);
                    (wet, wet)
                }
            }
            Autotune => {
                self.hold[0] += mono * 0.25;
                self.count += 1;
                if self.count.is_multiple_of(4) {
                    let len = self.pitch_buf.len();
                    // Slide the window by 256 decimated samples (about 21 ms) per estimate.
                let at = len - 256 + (self.count / 4 - 1) as usize % 256;
                    self.pitch_buf[at] = self.hold[0];
                    self.hold[0] = 0.0;
                    if at == len - 1 {
                        self.target = self.detect_pitch().map_or(1.0, |hz| {
                            let midi = 69.0 + 12.0 * (hz / 440.0).log2();
                            let allowed: &[i32] = match p[1] as u8 {
                                0 => &[0, 2, 4, 5, 7, 9, 11],
                                1 => &[0, 2, 3, 5, 7, 8, 10],
                                _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
                            };
                            let base = midi.round() as i32;
                            let note = (base - 3..=base + 3)
                                .filter(|n| allowed.contains(&(n - p[0] as i32).rem_euclid(12)))
                                .min_by(|a, b| (*a as f32 - midi).abs().total_cmp(&(*b as f32 - midi).abs()))
                                .unwrap_or(base);
                            2.0_f32.powf((note as f32 - midi) / 12.0)
                        });
                        self.pitch_buf.copy_within(256.., 0);
                    }
                }
                let tau = 0.001 + (1.0 - p[2] * 0.01) * 0.25;
                self.ratio += (self.target - self.ratio) * (1.0 / (tau * sr)).min(1.0);
                let wet = self.shifters[0].run(mono, self.ratio);
                (wet, wet)
            }
            Harmonizer => {
                let mut wet = 0.0;
                for (i, sh) in self.shifters.iter_mut().enumerate() {
                    let y = sh.run(mono, 2.0_f32.powf(p[i] / 12.0));
                    if p[i].abs() > 0.05 {
                        wet += y * 0.6;
                    }
                }
                let w = wet * p[3] * 0.01;
                (l + w, r + w)
            }
            Chorus | Flanger | Vibrato => {
                let ph = self.advance(p[0]);
                let mut out = [0.0; 2];
                for (ch, x) in [l, r].into_iter().enumerate() {
                    let s = (TAU * (ph + ch as f32 * 0.25)).sin();
                    let line = &mut self.lines[ch];
                    out[ch] = match self.kind {
                        Chorus => {
                            let d = (0.018 + 0.007 * p[1] * 0.01 * s) * sr;
                            line.push(x);
                            mix(x, (line.tap(d) + line.tap(d * 1.31)) * 0.7, p[2])
                        }
                        Flanger => {
                            let wet = line.tap((0.0032 + 0.003 * s) * sr);
                            line.push(x + wet * p[1] * 0.01);
                            mix(x, (x + wet) * 0.7, p[2])
                        }
                        _ => {
                            line.push(x);
                            // Depth 100% is roughly a two-semitone swing.
                            let swing = (0.12 * p[1] * 0.01) / (TAU * p[0]);
                            line.tap((0.001 + swing.min(0.02) * (1.0 + s)) * sr)
                        }
                    };
                }
                (out[0], out[1])
            }
            Phaser => {
                let s = (TAU * self.advance(p[0])).sin();
                let hz = 250.0 * 12.0_f32.powf(s * 0.5 + 0.5);
                let t = (PI * hz / sr).tan();
                let a = (t - 1.0) / (t + 1.0);
                let mut y = mono + self.prev * p[1] * 0.01;
                for stage in &mut self.svf[..6] {
                    let out = a * y + stage.s1;
                    stage.s1 = y - a * out;
                    y = out;
                }
                self.prev = y;
                (mix(l, (l + y) * 0.6, p[2]), mix(r, (r + y) * 0.6, p[2]))
            }
            RingModulator => {
                let c = (TAU * self.advance(p[0])).sin();
                (mix(l, l * c, p[1]), mix(r, r * c, p[1]))
            }
            Reverb => {
                let frozen = p[3] >= 0.5;
                let (input, fb, damp) = if frozen {
                    (0.0, 1.0, 0.0)
                } else {
                    (mono * 0.015, 0.70 + p[0] * 0.0028, p[1] * 0.004)
                };
                let wl = self.tanks[0].run(input, fb, damp);
                let wr = self.tanks[1].run(input, fb, damp);
                (l + wl * p[2] * 0.02, r + wr * p[2] * 0.02)
            }
            Delay => {
                let d = p[0] * 0.001 * sr;
                let mut out = [0.0; 2];
                for (ch, x) in [l, r].into_iter().enumerate() {
                    let echo = self.lines[ch].tap(d);
                    self.lines[ch].push(x + echo * p[1] * 0.01);
                    out[ch] = x + echo * p[2] * 0.01;
                }
                (out[0], out[1])
            }
            Saturator => {
                let drive = db_to_gain(p[0]);
                let norm = 1.0 / drive.sqrt();
                (mix(l, (l * drive).tanh() * norm, p[1]), mix(r, (r * drive).tanh() * norm, p[1]))
            }
            SubBass | Monster => {
                let low = self.svf[0].run(mono).0;
                if self.prev <= 0.0 && low > 0.0 {
                    self.count = self.count.wrapping_add(1);
                    let every = if self.kind == SubBass && p[0] >= 0.5 { 2 } else { 1 };
                    if self.count.is_multiple_of(every) {
                        self.flip = -self.flip;
                    }
                }
                self.prev = low;
                let level = self.env[0].run(low);
                let sub = self.svf[1].run(self.flip * level).0;
                if self.kind == SubBass {
                    let s = sub * p[1] * 0.012;
                    (l + s, r + s)
                } else {
                    let deep = self.shifters[0].run(mono, 0.7);
                    let drive = 1.0 + p[1] * 0.12;
                    let grit = ((deep + sub * p[0] * 0.012) * drive).tanh() / drive.sqrt();
                    let wobble = (TAU * self.advance(38.0)).sin() * 0.5 + 0.5;
                    let y = grit * (1.0 - p[2] * 0.01 * wobble * 0.85) * 1.2;
                    (y, y)
                }
            }
            Comms => {
                let kind = p[0] as u8;
                let mut y = mono;
                for i in 0..2 {
                    y = self.svf[i].run(y).2;
                    y = self.svf[2 + i].run(y).0;
                }
                let drive = [2.0, 4.0, 9.0, 2.5, 1.0][kind.min(4) as usize];
                y = (y * drive).tanh() / drive.sqrt();
                match kind {
                    1 => y += self.rng.next() * 0.004 * (self.env[0].run(mono) * 30.0).min(1.0),
                    4 => y *= 1.0 + 0.35 * (TAU * self.advance(3.3)).sin(),
                    _ => {}
                }
                (y, y)
            }
            Bitcrush => {
                if self.count.is_multiple_of((p[1].round() as u32).max(1)) {
                    let steps = 2.0_f32.powf(p[0].round() - 1.0);
                    self.hold = [(l * steps).round() / steps, (r * steps).round() / steps];
                }
                self.count = self.count.wrapping_add(1);
                (mix(l, self.hold[0], p[2]), mix(r, self.hold[1], p[2]))
            }
            Comb => {
                let d = sr / p[0];
                let mut out = [0.0; 2];
                for (ch, x) in [l, r].into_iter().enumerate() {
                    let back = self.lines[ch].tap(d);
                    let y = x + back * p[1] * 0.01;
                    self.lines[ch].push(y);
                    out[ch] = mix(x, y * (1.0 - p[1] * 0.006), p[2]);
                }
                (out[0], out[1])
            }
            Squelch => {
                let talking = to_db(self.env[0].run(mono)) >= p[2];
                // `hold` keeps the word "open" across short pauses; `gain` is the start burst.
                if talking {
                    if self.hold[0] <= 0.0 {
                        self.gain = 1.0;
                    }
                    self.hold[0] = sr * 0.35;
                } else {
                    self.hold[0] = (self.hold[0] - 1.0).max(0.0);
                }
                self.gain *= 1.0 - 1.0 / (0.05 * sr);
                let open = self.hold[0] > 0.0;
                let amount = if p[0] < 0.5 {
                    (if open { 0.0 } else { 1.0 }) + self.gain * 3.0
                } else if open {
                    1.0
                } else {
                    0.0
                };
                let n = self.svf[0].run(self.rng.next()).2;
                let hiss = self.svf[1].run(n).0 * p[1] * 0.0008 * amount;
                (l + hiss, r + hiss)
            }
            Intimacy => {
                let a = p[0] * 0.01;
                let air = self.svf[0].run(mono).2;
                let breath_noise = self.rng.next();
                let level = self.env[0].run(mono);
                let y = air * a * 0.9 + breath_noise * level * a * 0.12;
                let g = 1.0 + a * 0.5 * (1.0 - (level * 4.0).min(1.0));
                (l * g + y, r * g + y)
            }
            DeBreath => {
                // Breaths are quiet and dominated by high frequencies; speech is not.
                let (low, _, high) = self.svf[0].run(mono);
                let all = self.env[0].run(mono);
                let hi = self.env[1].run(high);
                let lo = self.env[2].run(low);
                let breath = to_db(all) < p[1] && hi > lo * 0.6 && all > 0.001;
                let goal = if breath { db_to_gain(-p[0]) } else { 1.0 };
                let k = if goal > self.gain { 0.008 } else { 0.0015 };
                self.gain += (goal - self.gain) * k;
                scaled(self.gain)
            }
            Vocoder => {
                let ph = self.advance(p[0]);
                self.lfo = (self.lfo + p[0] * 1.007 / sr).fract();
                let noise = self.rng.next();
                let carrier = (ph * 2.0 - 1.0) * 0.6 + (self.lfo * 2.0 - 1.0) * 0.4;
                let mut y = 0.0;
                for i in 0..8 {
                    let amp = {
                        let a = self.svf[i].run(mono).1;
                        self.env[i].run(a)
                    };
                    let src = if i >= 6 { noise } else { carrier };
                    y += self.svf[8 + i].run(src).1 * amp;
                }
                y *= 2.5;
                (mix(l, y, p[1]), mix(r, y, p[1]))
            }
            Talkbox => {
                const VOWELS: [[f32; 3]; 5] = [
                    [800.0, 1150.0, 2900.0],
                    [400.0, 1700.0, 2600.0],
                    [300.0, 2250.0, 3000.0],
                    [450.0, 800.0, 2830.0],
                    [325.0, 700.0, 2700.0],
                ];
                let level = self.env[0].run(mono);
                let drift = self.advance(p[1]);
                let pos = if p[0] < 0.5 {
                    (level * 5.0).sqrt().min(1.0) * 3.99
                } else {
                    (1.0 - (2.0 * drift - 1.0).abs()) * 3.99
                };
                if self.count.is_multiple_of(32) {
                    let i = pos as usize;
                    let f = pos - i as f32;
                    for k in 0..3 {
                        let hz = VOWELS[i][k] + (VOWELS[i + 1][k] - VOWELS[i][k]) * f;
                        self.svf[k].set(hz, 8.0, sr);
                    }
                }
                self.count = self.count.wrapping_add(1);
                let rich = (mono * 3.0).tanh();
                let y = (self.svf[0].run(rich).1 + self.svf[1].run(rich).1 * 0.7 + self.svf[2].run(rich).1 * 0.4) * 0.9;
                (mix(l, y, p[2]), mix(r, y, p[2]))
            }
            Ambient => {
                let n = self.rng.next();
                let t = self.advance(55.0);
                let y = match p[0] as u8 {
                    0 => self.svf[0].run(n).0 * 1.6,
                    1 => {
                        self.lfo = (self.lfo + 0.13 / sr).fract();
                        self.svf[0].run(n).1 * (0.55 + 0.45 * (TAU * self.lfo).sin())
                    }
                    2 => (TAU * t).sin() * 0.5 + (TAU * t * 2.0).sin() * 0.25 + (TAU * t * 3.0).sin() * 0.12,
                    3 => {
                        self.lfo = (self.lfo + 82.6 / sr).fract();
                        ((TAU * t).sin() + (TAU * self.lfo).sin()) * 0.35
                    }
                    4 => {
                        let crackle = if n > 0.9985 { n * 3.0 } else { 0.0 };
                        self.svf[0].run(n).1 * 0.4 + crackle
                    }
                    _ => self.svf[0].run(n).2 * 0.3,
                } * p[1] * 0.004;
                (l + y, r + y)
            }
        };

        if flush_meter {
            let m = &self.meter;
            m.l_db.store(to_db(self.mtr_l).clamp(-60.0, 0.0).to_bits(), Ordering::Relaxed);
            m.r_db.store(to_db(self.mtr_r).clamp(-60.0, 0.0).to_bits(), Ordering::Relaxed);
            m.gr_db.store(self.mtr_gr.clamp(0.0, 48.0).to_bits(), Ordering::Relaxed);
            let aux_a = match self.kind {
                NoiseSuppression => (self.mtr_a * 100.0).clamp(0.0, 100.0),
                DeEsser => to_db(self.mtr_a).clamp(-60.0, 0.0),
                _ => self.mtr_a,
            };
            let aux_b = match self.kind {
                NoiseSuppression => to_db(self.mtr_b.max(1e-6)).clamp(-60.0, 0.0),
                _ => self.mtr_b,
            };
            m.aux_a.store(aux_a.to_bits(), Ordering::Relaxed);
            m.aux_b.store(aux_b.to_bits(), Ordering::Relaxed);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(node: &DspNode) -> (f32, f32) {
        let sr = 48_000.0;
        let mut proc = NodeProc::new(node, sr);
        let (mut max, mut energy) = (0.0_f32, 0.0_f32);
        for i in 0..96_000 {
            let t = i as f32 / sr;
            let x = (TAU * 220.0 * t).sin() * 0.3 + (TAU * 1300.0 * t).sin() * 0.1;
            let (l, r) = proc.process(x, x, (x, x));
            assert!(l.is_finite() && r.is_finite(), "{:?} produced NaN", node.kind);
            max = max.max(l.abs()).max(r.abs());
            energy += l * l;
        }
        (max, energy)
    }

    #[test]
    fn every_node_is_stable_at_default_and_extreme_settings() {
        for (i, &kind) in NodeKind::ALL.iter().enumerate() {
            let mut node = DspNode::new(i as u64, kind);
            let (max, energy) = run(&node);
            assert!(max < 4.0, "{kind:?} peak {max}");
            assert!(energy > 0.0, "{kind:?} is silent at defaults");
            for pick_max in [false, true] {
                node.params = kind.params().iter().map(|p| if pick_max { p.max } else { p.min }).collect();
                let (max, _) = run(&node);
                assert!(max < 40.0, "{kind:?} peak {max} at extreme");
            }
        }
    }

    #[test]
    fn choice_values_all_run() {
        for &kind in NodeKind::ALL {
            for (i, spec) in kind.params().iter().enumerate() {
                for v in 0..spec.choices.len() {
                    let mut node = DspNode::new(1, kind);
                    node.params[i] = v as f32;
                    run(&node);
                }
            }
        }
    }
}
