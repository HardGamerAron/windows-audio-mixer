//! Blokk-ütemező a plugin lánc feldolgozásához.
use crate::engine::AudioGraph;

/// Szinkronizált audio lánc feldolgozó.
pub struct AudioScheduler {
    graph: AudioGraph,
    lookahead_samples: usize,
    num_channels: usize,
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
        Self {
            graph,
            lookahead_samples,
            num_channels,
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
