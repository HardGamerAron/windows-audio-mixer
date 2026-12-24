//! Per-input microphone FX chain (48 kHz, mono).
use crate::plugins::{compressor::CompressorPlugin, de_esser::DeEsser, gain::GainPlugin,
    limiter::Limiter, noise_suppressor::NoiseSuppressor, transient::Transient};
use crate::AudioPlugin;

pub const NAMES: [&str; 6] = ["Noise suppression", "Gain", "De-esser", "Compressor", "Limiter", "Transient"];
pub const DESCRIPTIONS: [&str; 6] = [
    "Reduces room noise while you are not speaking. Set the threshold just above the noise floor.",
    "Raises or lowers the microphone level. Keep enough headroom to avoid clipping.",
    "Softens sharp S, SH and T sounds in the high frequencies.",
    "Controls loud/quiet differences so speech stays at a more even level.",
    "Catches peaks and prevents the output from exceeding the chosen ceiling.",
    "Shapes speech/consonant attacks and body. Positive attack adds punch; negative attack softens it.",
];
pub const PARAMS: [&[Param]; 6] = [
    &[("Threshold (dB)", -70.0, -10.0, -45.0), ("Strength", 0.0, 5.0, 2.0), ("Attack (ms)", 0.1, 50.0, 2.0), ("Release (ms)", 10.0, 500.0, 120.0)],
    &[("Gain (dB)", -24.0, 24.0, 2.0)],
    &[("Frequency (Hz)", 3000.0, 9000.0, 6500.0), ("Threshold (dB)", -60.0, 0.0, -28.0), ("Attack (ms)", 0.1, 10.0, 1.0), ("Release (ms)", 20.0, 200.0, 60.0), ("Knee (dB)", 0.0, 6.0, 3.0)],
    &[("Threshold (dB)", -60.0, 0.0, -20.0), ("Ratio", 1.0, 20.0, 4.0), ("Attack (ms)", 0.1, 50.0, 5.0), ("Release (ms)", 10.0, 1000.0, 80.0)],
    &[("Ceiling (dB)", -20.0, 0.0, -1.0), ("Release (ms)", 1.0, 100.0, 50.0)],
    &[("Attack (dB)", -20.0, 20.0, 0.0), ("Release (dB)", -20.0, 20.0, 0.0), ("Shape", 0.0, 1.0, 0.5), ("Threshold (dB)", -60.0, 0.0, -40.0)],
];
pub type Param = (&'static str, f32, f32, f32);

#[derive(Clone, PartialEq)]
pub struct Effect { pub on: bool, pub values: Vec<f32> }

pub fn defaults() -> Vec<Effect> {
    PARAMS.iter().map(|p| Effect { on: true, values: p.iter().map(|x| x.3).collect() }).collect()
}
fn build(i: usize, v: &[f32]) -> Box<dyn AudioPlugin> {
    match i {
        0 => Box::new(NoiseSuppressor::new(v[0], v[1], v[2], v[3])),
        1 => Box::new(GainPlugin::new(v[0])),
        2 => Box::new(DeEsser::new(v[0], v[1], v[2], v[3], v[4])),
        3 => Box::new(CompressorPlugin::new(v[0], v[1], v[2], v[3], 6.0)),
        4 => Box::new(Limiter::new(v[0], v[1])),
        _ => Box::new(Transient::new(v[0], v[1], v[2], v[3])),
    }
}
#[derive(Default)]
pub struct Chain { slots: Vec<(Effect, Option<Box<dyn AudioPlugin>>) > }
impl Chain {
    pub fn update(&mut self, settings: &[Effect]) {
        self.slots.resize_with(settings.len(), || (Effect { on: false, values: vec![] }, None));
        for (i, (slot, new)) in self.slots.iter_mut().zip(settings).enumerate() {
            if slot.0 != *new { *slot = (new.clone(), new.on.then(|| build(i, &new.values))); }
        }
    }
    pub fn process(&mut self, mut block: Vec<f32>) -> Vec<f32> {
        for p in self.slots.iter_mut().filter_map(|s| s.1.as_mut()) { block = p.process(&block, block.len()); }
        block
    }
}
