//! Windows Audio Mixer: demó. Egy szinuszt futtat át a beépített effektláncon, és kiírja a szinteket.
use windows_audio_mixer::engine::{shared, AudioGraph};
use windows_audio_mixer::plugins::{compressor::CompressorPlugin, eq::EqPlugin, gain::GainPlugin, limiter::Limiter};
use windows_audio_mixer::{DbExt, SAMPLE_RATE};

fn peak_db(x: &[f32]) -> f32 { x.iter().fold(0.0f32, |m, v| m.max(v.abs())).to_db() }

fn main() {
    println!("Windows Audio Mixer v{}", env!("CARGO_PKG_VERSION"));
    println!("{} Hz | 512 mintás blokk | késleltetés blokkonként {:.1} ms", SAMPLE_RATE, 512.0 / SAMPLE_RATE * 1000.0);

    let mut graph = AudioGraph::new();
    graph.add_plugin(&shared(GainPlugin::new(6.0)));
    graph.add_plugin(&shared(EqPlugin::new(3000.0, 3.0, 1.0)));
    graph.add_plugin(&shared(CompressorPlugin::new(-12.0, 4.0, 5.0, 80.0, 6.0)));
    graph.add_plugin(&shared(Limiter::new(-1.0, 50.0)));
    println!("Lánc: Gain -> EQ -> Compressor -> Limiter ({} plugin)", graph.len());

    let input: Vec<f32> = (0..512 * 8).map(|i| 0.5 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / SAMPLE_RATE).sin()).collect();
    let mut out = Vec::new();
    for block in input.chunks(512) { out.extend(graph.process(block, block.len())); }
    println!("Bemenet csúcs: {:.1} dBFS | kimenet csúcs: {:.1} dBFS", peak_db(&input), peak_db(&out));
    println!("A valódi hangeszköz-kezelés (ASIO) az `io` modulban még nincs megvalósítva.");
}
