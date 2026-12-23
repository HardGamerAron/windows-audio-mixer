//! Plugin lánc (audio gráf).
use crate::AudioPlugin;
use parking_lot::Mutex;
use std::sync::Arc;

/// Megosztott, zárral védett plugin, így a lánc `&self`-ből is feldolgozhat.
pub type SharedPlugin = Arc<Mutex<dyn AudioPlugin>>;

/// Plugin becsomagolása a lánchoz.
pub fn shared<P: AudioPlugin + 'static>(plugin: P) -> SharedPlugin { Arc::new(Mutex::new(plugin)) }

/// Soros plugin lánc.
pub struct AudioGraph {
    plugins: Vec<SharedPlugin>,
    bypass: bool,
}

impl std::fmt::Debug for AudioGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioGraph").field("plugins", &self.plugins.len()).field("bypass", &self.bypass).finish()
    }
}

impl AudioGraph {
    pub fn new() -> Self { Self { plugins: Vec::new(), bypass: false } }
    pub fn add_plugin(&mut self, plugin: &SharedPlugin) { self.plugins.push(plugin.clone()); }
    pub fn set_bypass(&mut self, bypass: bool) { self.bypass = bypass; }
    pub fn len(&self) -> usize { self.plugins.len() }
    pub fn is_empty(&self) -> bool { self.plugins.is_empty() }

    /// Soros feldolgozás: minden plugin az előző kimenetét kapja.
    pub fn process(&self, input: &[f32], num_samples: usize) -> Vec<f32> {
        if self.bypass || self.plugins.is_empty() { return input.to_vec(); }
        let mut out = input.to_vec();
        for p in &self.plugins { out = p.lock().process(&out, num_samples); }
        out
    }

    /// Párhuzamos ágak: minden plugin ugyanazt a bemenetet kapja külön szálon, a kimenet az ágak átlaga.
    #[cfg(feature = "rayon")]
    pub fn process_parallel(&self, input: &[f32], num_samples: usize) -> Vec<f32> {
        use rayon::prelude::*;
        if self.bypass || self.plugins.is_empty() { return input.to_vec(); }
        let branches: Vec<Vec<f32>> = self.plugins.par_iter().map(|p| p.lock().process(input, num_samples)).collect();
        let n = branches.len() as f32;
        let mut out = vec![0.0; input.len()];
        for b in &branches { for (o, s) in out.iter_mut().zip(b) { *o += s / n; } }
        out
    }
}

impl Default for AudioGraph { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HostControl;

    struct Mul(f32);
    impl AudioPlugin for Mul {
        fn process(&mut self, input: &[f32], _n: usize) -> Vec<f32> { input.iter().map(|&x| x * self.0).collect() }
        fn name(&self) -> &str { "Mul" }
        fn parameters(&self) -> Vec<HostControl> { vec![] }
    }

    #[test]
    fn empty_graph_passes_through() {
        let g = AudioGraph::new();
        assert!(g.is_empty());
        assert_eq!(g.process(&[1.0, 2.0], 2), vec![1.0, 2.0]);
    }

    #[test]
    fn bypass_skips_plugins() {
        let mut g = AudioGraph::new();
        g.add_plugin(&shared(Mul(2.0)));
        g.set_bypass(true);
        assert_eq!(g.process(&[1.0, 2.0], 2), vec![1.0, 2.0]);
    }

    #[test]
    fn plugins_run_in_series() {
        let mut g = AudioGraph::new();
        g.add_plugin(&shared(Mul(2.0)));
        g.add_plugin(&shared(Mul(3.0)));
        assert_eq!(g.len(), 2);
        assert_eq!(g.process(&[1.0, 2.0], 2), vec![6.0, 12.0]);
    }

    #[cfg(feature = "rayon")]
    #[test]
    fn parallel_branches_average() {
        let mut g = AudioGraph::new();
        g.add_plugin(&shared(Mul(2.0)));
        g.add_plugin(&shared(Mul(4.0)));
        assert_eq!(g.process_parallel(&[1.0, 2.0], 2), vec![3.0, 6.0]);
    }
}
