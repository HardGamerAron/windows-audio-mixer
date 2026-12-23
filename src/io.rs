//! Audio I/O váz. A valódi eszközkezelés (ASIO/WASAPI) még nincs megvalósítva.
//!
//! Használja a `thiserror`-et hibakezeléshez.
use thiserror::Error;

/// Audio hibák.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("Device not found")]
    DeviceNotFound,
    #[error("Buffer too small")]
    BufferTooSmall,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Audio eszköz kezelő (egyelőre helyőrző).
#[derive(Debug, Default)]
pub struct AudioIOTrait;

impl AudioIOTrait {
    /// Eszköz megnyitása.
    pub fn open_device(_sample_rate: u32, _buffer_size: usize) -> Result<Self, AudioError> { Ok(Self) }
    /// Minták olvasása az eszközről.
    pub fn read(&mut self, _samples: &mut [f32]) -> Result<usize, AudioError> { Ok(0) }
    /// Minták írása az eszközre.
    pub fn write(&mut self, _samples: &[f32]) -> Result<usize, AudioError> { Ok(0) }
}
