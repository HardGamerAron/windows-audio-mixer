//! Blokk-ütemező a plugin lánc feldolgozásához.
//!
//! Használja a `crossbeam-channel`-et a minták szinkronizálásához.
/// 
/// A `output_channel` (unused) field is prepared for future VST integration.
use crate::engine::AudioGraph;
use crossbeam_channel::{Receiver, unbounded};

/// Szinkronizált audio lánc feldolgozó.
pub struct AudioScheduler {
    graph: AudioGraph,
    lookahead_samples: usize,
    num_channels: usize,
    /// Kimeneti csatorna a feldolgozott blokkokhoz (későbbre: VST integráció).
    output_channel: Option<Receiver<Vec<f32>>>,
}

impl AudioScheduler {
    /// Új audio scheduler instance initializálása.
    ///
    /// # Parameters
    ///
    /// * `graph` - The plugin chain to execute
    /// * `lookahead_samples` - How many samples to look ahead
    /// * `num_channels` - Number of audio channels
    ///
    /// # Returns
    ///
    /// A new AudioScheduler instance
    pub fn new(graph: AudioGraph, lookahead_samples: usize, num_channels: usize) -> Self {
        let (_, rx) = unbounded();
        Self {
            graph,
            lookahead_samples,
            num_channels,
            output_channel: Some(rx),
        }
    }
    pub fn lookahead_samples(&self) -> usize { self.lookahead_samples }
    pub fn num_channels(&self) -> usize { self.num_channels }
/// Feldolgoz egy blokkot és visszaadja a kimenetet.
pub fn process_block(&self, input: &[f32], num_samples: usize) -> Vec<f32> {
    println!("Processing {} samples through {} plugins", num_samples, self.graph.len());
    self.graph.process(input, num_samples)
}
}
