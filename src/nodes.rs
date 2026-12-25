//! DSP node catalogue: what can be added to a channel, its parameters, and the saved form.
use crate::model::{default_eq_bands, EqBand};
use serde::{Deserialize, Serialize};

pub struct Param {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// Non-empty means the value is an index into these choices.
    pub choices: &'static [&'static str],
}

const fn p(label: &'static str, min: f32, max: f32, default: f32) -> Param {
    Param { label, min, max, default, choices: &[] }
}

const fn c(label: &'static str, choices: &'static [&'static str], default: f32) -> Param {
    Param { label, min: 0.0, max: (choices.len() - 1) as f32, default, choices }
}

const OFF_ON: &[&str] = &["Off", "On"];
const PHASE_MODE: &[&str] = &["Normal", "Inverted"];
const DEESS_MODE: &[&str] = &["Wideband", "Split-band"];

macro_rules! catalogue {
    ($($cat:literal { $($kind:ident, $name:literal, $desc:literal, [$($param:expr),*];)* })*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum NodeKind { $($($kind,)*)* }

        impl NodeKind {
            pub const ALL: &'static [NodeKind] = &[$($(NodeKind::$kind,)*)*];

            pub fn category(self) -> &'static str {
                match self { $($(NodeKind::$kind => $cat,)*)* }
            }
            pub fn name(self) -> &'static str {
                match self { $($(NodeKind::$kind => $name,)*)* }
            }
            pub fn description(self) -> &'static str {
                match self { $($(NodeKind::$kind => $desc,)*)* }
            }
            pub fn params(self) -> &'static [Param] {
                match self { $($(NodeKind::$kind => { const P: &[Param] = &[$($param),*]; P })*)* }
            }
        }
    };
}

catalogue! {
    "UTILITY" {
        Passthrough, "Passthrough", "Leaves the sound unchanged. Use it to compare against a real effect.", [];
        NoiseSuppression, "Noise Suppression", "Removes background noise, like fans, typing and traffic, from your voice.", [p("Mix %", 0.0, 100.0, 86.0)];
        Gain, "Gain", "Turns the sound up or down, moves it left or right, or flips polarity.", [p("Gain dB", -24.0, 24.0, 0.0), p("Pan", -1.0, 1.0, 0.0), c("Phase Invert", PHASE_MODE, 0.0)];
    }
    "DYNAMICS" {
        SidechainCompressor, "Sidechain Compressor", "Turns this channel down while you talk on the channel you pick, then brings it back up.", [p("Threshold dB", -60.0, 0.0, -32.0), p("Reduction dB", 0.0, 36.0, 12.0), p("Release ms", 50.0, 1500.0, 350.0)];
        Gate, "Gate", "Silences your mic between words, so background noise drops out when you stop talking.", [p("Threshold dB", -80.0, -10.0, -48.0), p("Release ms", 20.0, 600.0, 120.0)];
        Compressor, "Compressor", "Evens out your volume. Loud parts come down and quiet parts come up.", [
            p("Threshold dB", -48.0, 0.0, -18.0),
            p("Ratio", 1.0, 12.0, 3.0),
            p("Attack ms", 0.5, 100.0, 10.0),
            p("Release ms", 10.0, 1000.0, 80.0),
            p("Knee dB", 0.0, 24.0, 6.0),
            p("Makeup Gain dB", 0.0, 24.0, 0.0),
            p("Sidechain HP Hz", 20.0, 2000.0, 20.0),
            p("Sidechain LP Hz", 200.0, 20000.0, 20000.0)
        ];
        Limiter, "Limiter", "Keeps your sound under a set level, so loud moments never distort.", [p("Ceiling dB", -24.0, 0.0, -2.5), p("Release ms", 10.0, 500.0, 50.0), p("Attack ms", 0.1, 50.0, 0.5)];
        DownwardExpander, "Downward Expander", "Turns down quiet background sound between words. Gentler than a gate.", [p("Threshold dB", -70.0, -10.0, -42.0), p("Ratio", 1.0, 4.0, 2.0)];
        UpwardExpander, "Upward Expander", "Makes loud moments louder, for more punch.", [p("Threshold dB", -48.0, 0.0, -18.0), p("Ratio", 1.0, 3.0, 1.5)];
        DeEsser, "De-esser", "Softens harsh \"s\" and \"sh\" sounds.", [
            p("Threshold dB", -60.0, 0.0, -28.0),
            p("Range dB", 0.0, 24.0, 9.0),
            p("Frequency Hz", 2000.0, 15000.0, 6500.0),
            p("Bandwidth x", 0.5, 4.0, 1.5),
            c("Mode", DEESS_MODE, 1.0),
            p("Ratio", 1.0, 12.0, 6.0),
            p("Attack ms", 0.1, 20.0, 1.0),
            p("Release ms", 10.0, 300.0, 60.0)
        ];
        Transient, "Transient", "Makes the start of each word sharper or softer, and the sound after it fuller or tighter.", [
            p("Attack %", -100.0, 100.0, 0.0),
            p("Sustain %", -100.0, 100.0, 0.0),
            p("Mix %", 0.0, 100.0, 100.0),
            p("Sensitivity dB", 0.0, 24.0, 6.0)
        ];
    }
    "EQ & FILTER" {
        SidechainEq, "Sidechain EQ", "Makes room for your voice. While you talk on the channel you pick, this channel gets quieter only where it clashes with your voice.", [p("Amount %", 0.0, 100.0, 70.0), p("Sensitivity dB", -60.0, -10.0, -36.0)];
        Eq, "EQ", "Turns parts of your sound up or down, from deep bass to bright treble.", [];
        HighPass, "High-pass", "Removes low rumble, like desk bumps and air conditioning.", [p("Cutoff Hz", 20.0, 1000.0, 90.0)];
        LowPass, "Low-pass", "Removes the highs, for a duller, muffled sound.", [p("Cutoff Hz", 500.0, 18000.0, 6000.0)];
    }
    "PITCH" {
        PitchShifter, "Pitch Shifter", "Makes your voice higher or lower, and can change how big it sounds on its own.", [p("Pitch semitones", -12.0, 12.0, 4.0), p("Size semitones", -12.0, 12.0, 0.0), p("Mix %", 0.0, 100.0, 100.0)];
        Autotune, "Autotune", "Pulls your voice to the notes of a key. Fast sounds robotic, slow sounds natural.", [c("Key", &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"], 0.0), c("Scale", &["Major", "Minor", "Chromatic"], 0.0), p("Speed %", 0.0, 100.0, 80.0)];
        FormantShifter, "Formant Shifter", "Makes your voice sound bigger or smaller without changing its pitch.", [p("Size semitones", -12.0, 12.0, -4.0)];
        Harmonizer, "Harmonizer", "Adds up to three extra voices that sing with you at the intervals you choose. Adds about 25 ms of delay.", [p("Voice 1 semitones", -12.0, 12.0, 4.0), p("Voice 2 semitones", -12.0, 12.0, 7.0), p("Voice 3 semitones", -12.0, 12.0, 0.0), p("Mix %", 0.0, 100.0, 50.0)];
    }
    "MODULATION" {
        Chorus, "Chorus", "Thickens your voice by layering slightly detuned copies of it.", [p("Rate Hz", 0.1, 3.0, 0.8), p("Depth %", 0.0, 100.0, 50.0), p("Mix %", 0.0, 100.0, 50.0)];
        Flanger, "Flanger", "Adds a sweeping \"jet plane\" whoosh to your voice.", [p("Rate Hz", 0.05, 3.0, 0.3), p("Feedback %", 0.0, 90.0, 60.0), p("Mix %", 0.0, 100.0, 50.0)];
        Phaser, "Phaser", "Adds a slow, swirling sweep to your voice.", [p("Rate Hz", 0.05, 3.0, 0.4), p("Feedback %", 0.0, 90.0, 40.0), p("Mix %", 0.0, 100.0, 50.0)];
        RingModulator, "Ring Modulator", "Makes your voice sound metallic, robotic or bell-like.", [p("Frequency Hz", 20.0, 2000.0, 120.0), p("Mix %", 0.0, 100.0, 70.0)];
        Vibrato, "Vibrato", "Makes your pitch wobble, from a singer's smooth vibrato to a shaky, unsteady warble.", [p("Rate Hz", 1.0, 12.0, 5.5), p("Depth %", 0.0, 100.0, 35.0)];
    }
    "SPACE & REVERB" {
        Reverb, "Reverb", "Puts your voice in a space, from a small room to a huge hall. Freeze holds the sound in place.", [p("Size %", 0.0, 100.0, 55.0), p("Damping %", 0.0, 100.0, 40.0), p("Mix %", 0.0, 100.0, 25.0), c("Freeze", OFF_ON, 0.0)];
        Delay, "Delay", "Adds echoes, from one quick slap to long, fading repeats.", [p("Time ms", 20.0, 1500.0, 280.0), p("Feedback %", 0.0, 90.0, 35.0), p("Mix %", 0.0, 100.0, 30.0)];
    }
    "CHARACTER & DISTORTION" {
        Saturator, "Saturator", "Adds warmth and grit, like an old tape or amp.", [p("Drive dB", 0.0, 30.0, 9.0), p("Mix %", 0.0, 100.0, 100.0)];
        SubBass, "Sub Bass", "Adds a deep tone an octave or two below your voice, for a heavier, rumbling sound.", [c("Octaves down", &["1", "2"], 0.0), p("Level %", 0.0, 100.0, 40.0)];
        Monster, "Monster", "Turns your voice into a growling monster. Set how deep, gritty and rattling with Sub, Grit and Growl.", [p("Sub %", 0.0, 100.0, 60.0), p("Grit %", 0.0, 100.0, 50.0), p("Growl %", 0.0, 100.0, 40.0)];
    }
    "LO-FI & COMMS" {
        Comms, "Comms", "Makes your voice sound like it's coming through a phone, radio, megaphone or intercom, or from underwater.", [c("Type", &["Phone", "Radio", "Megaphone", "Intercom", "Underwater"], 0.0)];
        Bitcrush, "Bitcrush", "Makes your voice crunchy and lo-fi, like an old video game or a broken radio.", [p("Bits", 3.0, 16.0, 8.0), p("Downsample", 1.0, 24.0, 4.0), p("Mix %", 0.0, 100.0, 100.0)];
        Comb, "Comb", "Adds a metallic ring at a pitch you set, like a robot or a voice inside a metal hull.", [p("Pitch Hz", 50.0, 1000.0, 180.0), p("Ring %", 0.0, 95.0, 70.0), p("Mix %", 0.0, 100.0, 60.0)];
        Squelch, "Squelch", "Adds radio static that follows your voice: hiss between words with a burst when you start, or a steady hiss while you talk.", [c("Mode", &["Between words", "While talking"], 0.0), p("Level %", 0.0, 100.0, 30.0), p("Threshold dB", -60.0, -10.0, -38.0)];
    }
    "VOCAL" {
        Whisper, "Whisper", "Turns your voice into a whisper. Your words stay clear.", [p("Mix %", 0.0, 100.0, 100.0)];
        Intimacy, "Intimacy", "Adds soft, breathy air to your voice, like you're right up to the mic.", [p("Amount %", 0.0, 100.0, 45.0)];
        DeBreath, "De-Breath", "Turns down breaths between words and leaves your speech alone.", [p("Reduction dB", 0.0, 30.0, 14.0), p("Threshold dB", -60.0, -10.0, -28.0)];
    }
    "SYNTHESIS" {
        Vocoder, "Vocoder", "Turns your voice into a robotic talking synth.", [p("Pitch Hz", 50.0, 400.0, 110.0), p("Mix %", 0.0, 100.0, 100.0)];
        Talkbox, "Talkbox", "Shapes your voice through the vowels A, E, I, O and U. Talk follows your words; Sweep moves through them on its own.", [c("Mode", &["Talk", "Sweep"], 0.0), p("Rate Hz", 0.1, 4.0, 1.0), p("Mix %", 0.0, 100.0, 80.0)];
        Ambient, "Ambient", "Plays a background sound under your voice: rumble, wind, hum, drone, static or air.", [c("Sound", &["Rumble", "Wind", "Hum", "Drone", "Static", "Air"], 0.0), p("Level %", 0.0, 100.0, 25.0)];
    }
}

impl NodeKind {
    pub fn needs_sidechain(self) -> bool {
        matches!(self, NodeKind::SidechainCompressor | NodeKind::SidechainEq)
    }

    /// Case-insensitive search over name, description and category.
    pub fn matches(self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || self.name().to_lowercase().contains(&q)
            || self.description().to_lowercase().contains(&q)
            || self.category().to_lowercase().contains(&q)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DspNode {
    pub id: u64,
    pub kind: NodeKind,
    pub enabled: bool,
    pub params: Vec<f32>,
    #[serde(default)]
    pub eq_bands: Vec<EqBand>,
    /// Input channel id that drives the sidechain nodes.
    #[serde(default)]
    pub sidechain: Option<String>,
}

impl DspNode {
    pub fn new(id: u64, kind: NodeKind) -> Self {
        Self {
            id,
            kind,
            enabled: true,
            params: kind.params().iter().map(|p| p.default).collect(),
            eq_bands: if kind == NodeKind::Eq { default_eq_bands() } else { Vec::new() },
            sidechain: None,
        }
    }

    pub fn ensure_params(&mut self) {
        let specs = self.kind.params();
        if self.params.len() < specs.len() {
            for spec in &specs[self.params.len()..] {
                self.params.push(spec.default);
            }
        }
        for (v, spec) in self.params.iter_mut().zip(specs.iter()) {
            *v = v.clamp(spec.min, spec.max);
        }
    }

    pub fn param(&self, i: usize) -> f32 {
        let spec = &self.kind.params()[i];
        self.params.get(i).copied().unwrap_or(spec.default).clamp(spec.min, spec.max)
    }
}
