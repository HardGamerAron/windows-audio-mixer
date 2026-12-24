//! Hangútvonalak: bemenet -> FX -> EQ -> fader -> (keverés) -> kimeneti EQ -> eszköz (WASAPI, cpal).
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use std::{collections::HashMap, sync::Arc};
use windows_audio_mixer::{core::Buffer, eq, fx, SAMPLE_RATE};

/// Egy bemeneti csatorna beállításai.
#[derive(Clone)]
pub struct Route {
    pub input: String,
    pub output: String,
    pub gain_db: f32,
    pub mute: bool,
    pub use_fx: bool,
    pub eq: eq::Eq,
    pub fx: Vec<fx::Effect>,
}

#[derive(Clone, Default)]
pub struct Bus {
    pub gain_db: f32,
    pub eq: eq::Eq,
}

pub struct Setup {
    pub routes: Vec<Route>,
    pub buses: HashMap<String, Bus>,
}

#[derive(Default)]
pub struct Status {
    pub inputs: HashMap<usize, f32>,
    pub outputs: HashMap<String, f32>,
    pub error: Option<String>,
}

pub struct Engine {
    _streams: Vec<cpal::Stream>,
}

type Queue = Arc<Mutex<Buffer<[f32; 2]>>>;

pub fn device_names(input: bool) -> Vec<String> {
    let host = cpal::default_host();
    let list = if input { host.input_devices() } else { host.output_devices() };
    list.map(|l| l.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

fn open(input: bool, name: &str) -> Result<(cpal::Device, cpal::StreamConfig), String> {
    let host = cpal::default_host();
    let mut list = if input { host.input_devices() } else { host.output_devices() }.map_err(|e| e.to_string())?;
    let device = list.find(|d| d.name().is_ok_and(|n| n == name)).ok_or(format!("Nincs ilyen eszköz: {name}"))?;
    let config = if input { device.default_input_config() } else { device.default_output_config() }.map_err(|e| e.to_string())?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("{name}: csak 32 bites float formátum támogatott."));
    }
    Ok((device, config.into()))
}

/// Egyszerű lineáris átmintavételező.
struct Resampler { step: f32, pos: f32, last: [f32; 2] }

impl Resampler {
    fn new(from: f32, to: f32) -> Self {
        Self { step: from / to, pos: 0.0, last: [0.0; 2] }
    }
    fn run(&mut self, input: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let mut out = Vec::new();
        for &x in input {
            while self.pos < 1.0 {
                out.push([0, 1].map(|s| self.last[s] + (x[s] - self.last[s]) * self.pos));
                self.pos += self.step;
            }
            self.pos -= 1.0;
            self.last = x;
        }
        out
    }
}

fn gain(db: f32) -> f32 {
    if db <= -60.0 { 0.0 } else { 10f32.powf(db / 20.0) }
}

fn peak(x: &[[f32; 2]]) -> f32 {
    x.iter().fold(0.0, |m, f| m.max(f[0].abs()).max(f[1].abs()))
}

impl Engine {
    pub fn start(setup: Arc<Mutex<Setup>>, status: Arc<Mutex<Status>>) -> Result<Self, String> {
        let routes = setup.lock().routes.clone();
        let mut streams = Vec::new();
        let mut outputs: Vec<String> = routes.iter().map(|r| r.output.clone()).collect();
        outputs.sort();
        outputs.dedup();

        for name in outputs {
            let (odev, ocfg) = open(false, &name)?;
            let (rate, channels) = (ocfg.sample_rate.0, ocfg.channels as usize);
            let mut queues: Vec<Queue> = Vec::new();

            for (index, route) in routes.iter().enumerate().filter(|(_, r)| r.output == name) {
                let (idev, icfg) = open(true, &route.input)?;
                let ich = icfg.channels as usize;
                let queue: Queue = Arc::new(Mutex::new(Buffer::new(rate as usize / 2)));
                queues.push(queue.clone());
                let mut to_fx = Resampler::new(icfg.sample_rate.0 as f32, SAMPLE_RATE);
                let mut from_fx = Resampler::new(SAMPLE_RATE, rate as f32);
                let mut chains = [fx::Chain::default(), fx::Chain::default()];
                let mut equalizer = eq::Processor::default();
                let mut current = route.clone();
                let (shared, st, err) = (setup.clone(), status.clone(), status.clone());
                let stream = idev.build_input_stream(&icfg, move |data: &[f32], _: &_| {
                    if let Some(s) = shared.try_lock() {
                        if let Some(r) = s.routes.get(index) {
                            (current.gain_db, current.mute, current.use_fx) = (r.gain_db, r.mute, r.use_fx);
                            equalizer.update(&r.eq, SAMPLE_RATE);
                            chains.iter_mut().for_each(|c| c.update(&r.fx));\n                            chains.iter_mut().for_each(|c| c.update(&r.fx));
                        }
                    }
                    let stereo: Vec<[f32; 2]> = data.chunks(ich).map(|f| [f[0], f[1.min(ich - 1)]]).collect();
                    let mut frames = to_fx.run(&stereo);
                    if current.use_fx {
                        for (side, chain) in chains.iter_mut().enumerate() {
                            let out = chain.process(frames.iter().map(|f| f[side]).collect());
                            for (f, x) in frames.iter_mut().zip(out) { f[side] = x; }
                        }
                    }
                    equalizer.process(&mut frames);
                    let g = if current.mute { 0.0 } else { gain(current.gain_db) };
                    for f in &mut frames { *f = f.map(|x| x * g); }
                    st.lock().inputs.insert(index, peak(&frames));
                    let mut q = queue.lock();
                    // 100 ms-nál több felgyűlt hangot eldobunk, hogy ne nőjön a késleltetés.
                    let extra = q.available().saturating_sub(rate as usize / 10);
                    q.read_nonblocking(extra);
                    q.write_nonblocking(&from_fx.run(&frames));
                }, move |e| err.lock().error = Some(e.to_string()), None).map_err(|e| e.to_string())?;
                streams.push(stream);
            }

            let mut equalizer = eq::Processor::default();
            let mut bus_gain = 1.0;
            let (shared, st, err, bus) = (setup.clone(), status.clone(), status.clone(), name.clone());
            let stream = odev.build_output_stream(&ocfg, move |data: &mut [f32], _: &_| {
                if let Some(s) = shared.try_lock() {
                    if let Some(b) = s.buses.get(&bus) {
                        bus_gain = gain(b.gain_db);
                        equalizer.update(&b.eq, rate as f32);
                    }
                }
                let mut mix = vec![[0.0f32; 2]; data.len() / channels];
                for queue in &queues {
                    for (m, x) in mix.iter_mut().zip(queue.lock().read_nonblocking(data.len() / channels)) {
                        *m = [m[0] + x[0], m[1] + x[1]];
                    }
                }
                equalizer.process(&mut mix);
                for f in &mut mix { *f = f.map(|x| (x * bus_gain).clamp(-1.0, 1.0)); }
                st.lock().outputs.insert(bus.clone(), peak(&mix));
                for (out, f) in data.chunks_mut(channels).zip(&mix) {
                    out.fill(0.0);
                    if channels == 1 { out[0] = (f[0] + f[1]) / 2.0; } else { out[..2].copy_from_slice(f); }
                }
            }, move |e| err.lock().error = Some(e.to_string()), None).map_err(|e| e.to_string())?;
            streams.push(stream);
        }
        for s in &streams { s.play().map_err(|e| e.to_string())?; }
        Ok(Self { _streams: streams })
    }
}
