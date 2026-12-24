//! Többsávos parametrikus EQ, sztereó.
use crate::dsp::Biquad;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind { Peak, LowShelf, HighShelf, LowPass, HighPass, Notch }

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Peak, Kind::LowShelf, Kind::HighShelf, Kind::LowPass, Kind::HighPass, Kind::Notch];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band { pub kind: Kind, pub freq: f32, pub gain: f32, pub q: f32 }

impl Band {
    pub fn filter(&self, sr: f32) -> Biquad {
        let Band { kind, freq, gain, q } = *self;
        match kind {
            Kind::Peak => Biquad::peaking(freq, gain, q, sr),
            Kind::LowShelf => Biquad::low_shelf(freq, gain, q, sr),
            Kind::HighShelf => Biquad::high_shelf(freq, gain, q, sr),
            Kind::LowPass => Biquad::low_pass(freq, q, sr),
            Kind::HighPass => Biquad::high_pass(freq, q, sr),
            Kind::Notch => Biquad::notch(freq, q, sr),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Eq { pub bypass: bool, pub bands: Vec<Band> }

impl Default for Eq {
    fn default() -> Self {
        let band = |kind, freq| Band { kind, freq, gain: 0.0, q: 0.7 };
        Self { bypass: false, bands: vec![band(Kind::LowShelf, 80.0), band(Kind::Peak, 250.0), band(Kind::Peak, 1000.0),
            band(Kind::Peak, 4000.0), band(Kind::HighShelf, 10000.0)] }
    }
}

#[derive(Default)]
pub struct Processor { current: Option<Eq>, filters: Vec<[Biquad; 2]> }

impl Processor {
    /// Csak változáskor számol újra; a szűrők állapota megmarad.
    pub fn update(&mut self, eq: &Eq, sr: f32) {
        if self.current.as_ref() == Some(eq) { return; }
        let count = if eq.bypass { 0 } else { eq.bands.len() };
        self.filters.truncate(count);
        for (i, band) in eq.bands.iter().take(count).enumerate() {
            let new = band.filter(sr);
            match self.filters.get_mut(i) {
                Some(pair) => *pair = pair.map(|old| new.with_state_of(&old)),
                None => self.filters.push([new; 2]),
            }
        }
        self.current = Some(eq.clone());
    }

    pub fn process(&mut self, frames: &mut [[f32; 2]]) {
        for pair in &mut self.filters {
            for frame in frames.iter_mut() {
                for side in 0..2 { frame[side] = pair[side].process(frame[side]); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_match_their_shape() {
        let db = |kind, at| Band { kind, freq: 1000.0, gain: 6.0, q: 0.707 }.filter(48000.0).response_db(at, 48000.0);
        assert!((db(Kind::Peak, 1000.0) - 6.0).abs() < 0.1);
        assert!((db(Kind::LowShelf, 30.0) - 6.0).abs() < 0.2 && db(Kind::LowShelf, 18000.0).abs() < 0.2);
        assert!((db(Kind::HighShelf, 18000.0) - 6.0).abs() < 0.2 && db(Kind::HighShelf, 30.0).abs() < 0.2);
        assert!(db(Kind::LowPass, 16000.0) < -30.0 && db(Kind::HighPass, 50.0) < -30.0);
        assert!(db(Kind::Notch, 1000.0) < -40.0);
    }
}
