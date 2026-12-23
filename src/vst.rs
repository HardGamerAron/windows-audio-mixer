//! VST2/3 host (egyelőre váz).

/// VST inicializálás (a `vst` feature mögött).
#[cfg(feature = "vst")]
pub fn init_vst() -> Result<(), Box<dyn std::error::Error>> { Ok(()) }
