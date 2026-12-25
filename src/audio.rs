use crate::dsp::{soft_limit, Biquad, Dynamics, StereoRingBuffer};
use crate::model::{
    db_to_gain, AppConfig, EqBand, InputFx, DEFAULT_DEVICE_ID, TEST_TONE_ID, VIRTUAL_SILENT_ID,
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct DeviceEntry {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone)]
struct LiveInput {
    device_id: String,
    gain: f32,
    effectively_muted: bool,
    use_fx: bool,
    /// Indices into `LiveParams::buses` resolved once on the UI thread (zero hashing in audio cb)
    target_bus_indices: Vec<usize>,
    fx: InputFx,
}

#[derive(Debug, Clone)]
struct LiveBus {
    is_virtual: bool,
    gain: f32,
    mute: bool,
    eq_enabled: bool,
    eq_bands: Vec<EqBand>,
}

#[derive(Debug, Clone, Default)]
struct LiveParams {
    version: u64,
    inputs: Vec<LiveInput>,
    buses: Vec<LiveBus>,
}

struct InputDspState {
    dynamics: Dynamics,
    eq: Vec<Biquad>,
    ring: Arc<StereoRingBuffer>,
    peak: Arc<AtomicU32>,
    phase: f32,
}

struct BusDspState {
    eq: Vec<Biquad>,
    peak: Arc<AtomicU32>,
}

#[derive(Clone)]
pub struct MeterBank {
    inputs: Arc<Mutex<HashMap<String, Arc<AtomicU32>>>>,
    outputs: Arc<Mutex<HashMap<String, Arc<AtomicU32>>>>,
}

impl MeterBank {
    fn new() -> Self {
        Self {
            inputs: Arc::new(Mutex::new(HashMap::new())),
            outputs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn input_atom(&self, id: &str) -> Arc<AtomicU32> {
        let mut map = self.inputs.lock().unwrap();
        map.entry(id.to_string())
            .or_insert_with(|| Arc::new(AtomicU32::new(0.0_f32.to_bits())))
            .clone()
    }

    fn output_atom(&self, id: &str) -> Arc<AtomicU32> {
        let mut map = self.outputs.lock().unwrap();
        map.entry(id.to_string())
            .or_insert_with(|| Arc::new(AtomicU32::new(0.0_f32.to_bits())))
            .clone()
    }

    pub fn read_input_peak(&self, id: &str) -> f32 {
        let map = self.inputs.lock().unwrap();
        map.get(id)
            .map(|a| f32::from_bits(a.load(Ordering::Relaxed)))
            .unwrap_or(0.0)
    }

    pub fn read_output_peak(&self, id: &str) -> f32 {
        let map = self.outputs.lock().unwrap();
        map.get(id)
            .map(|a| f32::from_bits(a.load(Ordering::Relaxed)))
            .unwrap_or(0.0)
    }

    fn clear_all(&self) {
        for a in self.inputs.lock().unwrap().values() {
            a.store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
        for a in self.outputs.lock().unwrap().values() {
            a.store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
    }
}

pub struct AudioEngine {
    pub input_devices: Vec<DeviceEntry>,
    pub output_devices: Vec<DeviceEntry>,
    pub meters: MeterBank,
    pub running: bool,
    pub active_sample_rate: u32,
    pub last_error: Option<String>,
    live_params: Arc<Mutex<LiveParams>>,
    streams: Vec<Stream>,
    param_version: u64,
}

impl AudioEngine {
    pub fn new() -> Self {
        let mut engine = Self {
            input_devices: Vec::new(),
            output_devices: Vec::new(),
            meters: MeterBank::new(),
            running: false,
            active_sample_rate: 48_000,
            last_error: None,
            live_params: Arc::new(Mutex::new(LiveParams::default())),
            streams: Vec::new(),
            param_version: 1,
        };
        engine.refresh_devices();
        engine
    }

    pub fn refresh_devices(&mut self) {
        let host = cpal::default_host();

        let mut inputs = vec![
            DeviceEntry {
                id: DEFAULT_DEVICE_ID.to_string(),
                label: "Default Microphone".to_string(),
            },
            DeviceEntry {
                id: VIRTUAL_SILENT_ID.to_string(),
                label: "Silent Virtual Input".to_string(),
            },
            DeviceEntry {
                id: TEST_TONE_ID.to_string(),
                label: "Test Signal (220 Hz)".to_string(),
            },
        ];

        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                if let Ok(name) = dev.name() {
                    if !inputs.iter().any(|e| e.id == name) {
                        inputs.push(DeviceEntry {
                            id: name.clone(),
                            label: name,
                        });
                    }
                }
            }
        }

        let mut outputs = vec![DeviceEntry {
            id: DEFAULT_DEVICE_ID.to_string(),
            label: "Default Speaker".to_string(),
        }];

        if let Ok(devs) = host.output_devices() {
            for dev in devs {
                if let Ok(name) = dev.name() {
                    if !outputs.iter().any(|e| e.id == name) {
                        outputs.push(DeviceEntry {
                            id: name.clone(),
                            label: name,
                        });
                    }
                }
            }
        }

        self.input_devices = inputs;
        self.output_devices = outputs;
    }

    pub fn sync_params(&mut self, cfg: &AppConfig) {
        self.param_version = self.param_version.wrapping_add(1);
        let any_solo = cfg.has_any_solo();

        let bus_index_by_id: HashMap<&str, usize> = cfg
            .outputs
            .iter()
            .enumerate()
            .map(|(idx, b)| (b.id.as_str(), idx))
            .collect();

        let inputs = cfg
            .inputs
            .iter()
            .map(|ch| LiveInput {
                device_id: ch.device_id.clone(),
                gain: db_to_gain(ch.gain_db),
                effectively_muted: cfg.is_input_effectively_muted(ch, any_solo),
                use_fx: ch.use_fx,
                target_bus_indices: ch
                    .output_ids
                    .iter()
                    .filter_map(|id| bus_index_by_id.get(id.as_str()).copied())
                    .collect(),
                fx: ch.fx.clone(),
            })
            .collect();

        let buses = cfg
            .outputs
            .iter()
            .map(|b| LiveBus {
                is_virtual: b.is_virtual,
                gain: db_to_gain(b.gain_db),
                mute: b.mute,
                eq_enabled: b.eq_enabled,
                eq_bands: b.eq_bands.clone(),
            })
            .collect();

        if let Ok(mut guard) = self.live_params.lock() {
            guard.version = self.param_version;
            guard.inputs = inputs;
            guard.buses = buses;
        }
    }

    pub fn stop(&mut self) {
        self.streams.clear();
        self.running = false;
        self.meters.clear_all();
    }

    pub fn start(&mut self, cfg: &AppConfig) {
        self.stop();
        self.last_error = None;
        self.sync_params(cfg);

        let host = cpal::default_host();

        let primary_hw = cfg.outputs.iter().find(|o| !o.is_virtual);
        let Some(out_device) = resolve_output_device(
            &host,
            primary_hw
                .map(|b| b.device_id.as_str())
                .unwrap_or(DEFAULT_DEVICE_ID),
        ) else {
            self.last_error = Some("No output audio device found.".to_string());
            return;
        };

        let out_supported = match out_device.default_output_config() {
            Ok(c) => c,
            Err(err) => {
                self.last_error = Some(format!("Output config error: {err}"));
                return;
            }
        };

        let out_format = out_supported.sample_format();
        let default_out_cfg: StreamConfig = out_supported.into();
        let out_sr = default_out_cfg.sample_rate.0 as f32;
        let out_channels = default_out_cfg.channels as usize;
        self.active_sample_rate = default_out_cfg.sample_rate.0;

        // Pre-allocate DSP states aligned by vector index to cached_params (zero hashing in callback)
        let mut input_states: Vec<InputDspState> = Vec::with_capacity(cfg.inputs.len());
        let mut capture_targets: HashMap<String, Vec<Arc<StereoRingBuffer>>> = HashMap::new();

        for ch in &cfg.inputs {
            let ring = Arc::new(StereoRingBuffer::new(4096));
            let peak = self.meters.input_atom(&ch.id);
            let mut eq = Vec::with_capacity(ch.fx.eq_bands.len());
            for band in &ch.fx.eq_bands {
                let mut bq = Biquad::identity();
                bq.set_coeffs(band, out_sr);
                eq.push(bq);
            }
            if ch.device_id != VIRTUAL_SILENT_ID && ch.device_id != TEST_TONE_ID {
                capture_targets
                    .entry(ch.device_id.clone())
                    .or_default()
                    .push(ring.clone());
            }
            input_states.push(InputDspState {
                dynamics: Dynamics::new(),
                eq,
                ring,
                peak,
                phase: 0.0,
            });
        }

        let mut bus_states: Vec<BusDspState> = Vec::with_capacity(cfg.outputs.len());
        for bus in &cfg.outputs {
            let peak = self.meters.output_atom(&bus.id);
            let mut eq = Vec::with_capacity(bus.eq_bands.len());
            for band in &bus.eq_bands {
                let mut bq = Biquad::identity();
                bq.set_coeffs(band, out_sr);
                eq.push(bq);
            }
            bus_states.push(BusDspState { eq, peak });
        }

        // Open one physical input stream per unique active microphone/line-in device
        let mut active_streams: Vec<Stream> = Vec::new();
        for (dev_id, rings) in capture_targets {
            let Some(in_dev) = resolve_input_device(&host, &dev_id) else {
                continue;
            };
            let Ok(in_supported) = in_dev.default_input_config() else {
                continue;
            };
            let in_format = in_supported.sample_format();
            let in_cfg: StreamConfig = in_supported.into();
            let in_channels = in_cfg.channels as usize;

            let err_fn = |err| {
                eprintln!("[native-audio] input stream error: {err}");
            };

            let stream_res = match in_format {
                SampleFormat::F32 => in_dev.build_input_stream(
                    &in_cfg,
                    move |data: &[f32], _: &cpal::InputCallbackInfo| {
                        push_interleaved_f32(data, in_channels, &rings);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::I16 => in_dev.build_input_stream(
                    &in_cfg,
                    move |data: &[i16], _: &cpal::InputCallbackInfo| {
                        push_interleaved_i16(data, in_channels, &rings);
                    },
                    err_fn,
                    None,
                ),
                SampleFormat::U16 => in_dev.build_input_stream(
                    &in_cfg,
                    move |data: &[u16], _: &cpal::InputCallbackInfo| {
                        push_interleaved_u16(data, in_channels, &rings);
                    },
                    err_fn,
                    None,
                ),
                _ => continue,
            };

            if let Ok(stream) = stream_res {
                if stream.play().is_ok() {
                    active_streams.push(stream);
                }
            }
        }

        let live_params = self.live_params.clone();
        let mut cached_params = live_params.lock().unwrap().clone();
        let mut cached_version = cached_params.version;
        let primary_hw_idx = cfg.outputs.iter().position(|b| !b.is_virtual);

        let mut bus_accum: Vec<(f32, f32)> = vec![(0.0, 0.0); bus_states.len()];
        let mut in_peaks: Vec<f32> = vec![0.0; input_states.len()];
        let mut bus_peaks: Vec<f32> = vec![0.0; bus_states.len()];

        let mut mix_block = move |frames: usize, write_sample: &mut dyn FnMut(usize, f32, f32)| {
            // Non-blocking snapshot check — never stalls real-time audio
            if let Ok(guard) = live_params.try_lock() {
                if guard.version != cached_version
                    && guard.inputs.len() == input_states.len()
                    && guard.buses.len() == bus_states.len()
                {
                    cached_version = guard.version;
                    cached_params = guard.clone();

                    for (inp, st) in cached_params.inputs.iter().zip(input_states.iter_mut()) {
                        while st.eq.len() < inp.fx.eq_bands.len() {
                            st.eq.push(Biquad::identity());
                        }
                        for (idx, band) in inp.fx.eq_bands.iter().enumerate() {
                            st.eq[idx].set_coeffs(band, out_sr);
                        }
                    }

                    for (bus, bst) in cached_params.buses.iter().zip(bus_states.iter_mut()) {
                        while bst.eq.len() < bus.eq_bands.len() {
                            bst.eq.push(Biquad::identity());
                        }
                        for (idx, band) in bus.eq_bands.iter().enumerate() {
                            bst.eq[idx].set_coeffs(band, out_sr);
                        }
                    }
                }
            }

            in_peaks.fill(0.0);
            bus_peaks.fill(0.0);

            for frame_idx in 0..frames {
                bus_accum.fill((0.0, 0.0));

                for (i, (inp, st)) in cached_params
                    .inputs
                    .iter()
                    .zip(input_states.iter_mut())
                    .enumerate()
                {
                    let (mut l, mut r) = match inp.device_id.as_str() {
                        VIRTUAL_SILENT_ID => (0.0, 0.0),
                        TEST_TONE_ID => {
                            let s = (st.phase * TAU).sin() * 0.22;
                            st.phase = (st.phase + 220.0 / out_sr) % 1.0;
                            (s, s)
                        }
                        _ => st.ring.pop_frame(),
                    };

                    if inp.use_fx {
                        (l, r) = st.dynamics.process_stereo(
                            l,
                            r,
                            out_sr,
                            inp.fx.gate_enabled,
                            inp.fx.gate_threshold_db,
                            inp.fx.comp_enabled,
                            inp.fx.comp_threshold_db,
                            inp.fx.comp_ratio,
                            inp.fx.comp_makeup_db,
                        );
                        if inp.fx.eq_enabled {
                            for bq in st.eq.iter_mut().take(inp.fx.eq_bands.len()) {
                                (l, r) = bq.process_stereo(l, r);
                            }
                        }
                    }

                    l *= inp.gain;
                    r *= inp.gain;

                    if !inp.effectively_muted {
                        let pk = l.abs().max(r.abs());
                        if pk > in_peaks[i] {
                            in_peaks[i] = pk;
                        }
                        for &b_idx in &inp.target_bus_indices {
                            if let Some(acc) = bus_accum.get_mut(b_idx) {
                                acc.0 += l;
                                acc.1 += r;
                            }
                        }
                    }
                }

                let mut master_l = 0.0_f32;
                let mut master_r = 0.0_f32;

                for (b_idx, (bus, bst)) in cached_params
                    .buses
                    .iter()
                    .zip(bus_states.iter_mut())
                    .enumerate()
                {
                    let (mut bl, mut br) = bus_accum[b_idx];
                    if bus.eq_enabled {
                        for bq in bst.eq.iter_mut().take(bus.eq_bands.len()) {
                            (bl, br) = bq.process_stereo(bl, br);
                        }
                    }
                    bl = soft_limit(bl * bus.gain);
                    br = soft_limit(br * bus.gain);

                    if bus.mute {
                        bl = 0.0;
                        br = 0.0;
                    }

                    let bpk = bl.abs().max(br.abs());
                    if bpk > bus_peaks[b_idx] {
                        bus_peaks[b_idx] = bpk;
                    }

                    if !bus.is_virtual && (primary_hw_idx.is_none() || primary_hw_idx == Some(b_idx))
                    {
                        master_l += bl;
                        master_r += br;
                    }
                }

                write_sample(frame_idx, soft_limit(master_l), soft_limit(master_r));
            }

            // Publish smoothed meter peaks lock-free
            for (st, &pk) in input_states.iter().zip(in_peaks.iter()) {
                let prev = f32::from_bits(st.peak.load(Ordering::Relaxed));
                let next = pk.max(prev * 0.86);
                st.peak.store(next.to_bits(), Ordering::Relaxed);
            }
            for (bst, &pk) in bus_states.iter().zip(bus_peaks.iter()) {
                let prev = f32::from_bits(bst.peak.load(Ordering::Relaxed));
                let next = pk.max(prev * 0.86);
                bst.peak.store(next.to_bits(), Ordering::Relaxed);
            }
        };

        let err_out = |err| {
            eprintln!("[native-audio] output stream error: {err}");
        };

        let out_stream_res = build_output_stream_for_format(
            &out_device,
            &default_out_cfg,
            out_format,
            out_channels,
            mix_block,
            err_out,
        );

        match out_stream_res {
            Ok(out_stream) => {
                if let Err(err) = out_stream.play() {
                    self.last_error = Some(format!("Failed to start output stream: {err}"));
                    return;
                }
                active_streams.push(out_stream);
                self.streams = active_streams;
                self.running = true;
            }
            Err(err) => {
                self.last_error = Some(format!("Failed to build output stream: {err}"));
            }
        }
    }
}

fn build_output_stream_for_format<F, E>(
    device: &Device,
    cfg: &StreamConfig,
    format: SampleFormat,
    channels: usize,
    mut mix_block: F,
    err_fn: E,
) -> Result<Stream, String>
where
    F: FnMut(usize, &mut dyn FnMut(usize, f32, f32)) + Send + 'static,
    E: FnMut(cpal::StreamError) + Send + 'static,
{
    match format {
        SampleFormat::F32 => device
            .build_output_stream(
                cfg,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let frames = data.len() / channels.max(1);
                    mix_block(frames, &mut |idx, l, r| {
                        let base = idx * channels;
                        if channels == 1 {
                            data[base] = (l + r) * 0.5;
                        } else if base + 1 < data.len() {
                            data[base] = l;
                            data[base + 1] = r;
                            for c in 2..channels {
                                data[base + c] = 0.0;
                            }
                        }
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string()),
        SampleFormat::I16 => device
            .build_output_stream(
                cfg,
                move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    let frames = data.len() / channels.max(1);
                    mix_block(frames, &mut |idx, l, r| {
                        let base = idx * channels;
                        if channels == 1 {
                            data[base] =
                                (((l + r) * 0.5).clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        } else if base + 1 < data.len() {
                            data[base] = (l.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                            data[base + 1] = (r.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        }
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string()),
        SampleFormat::U16 => device
            .build_output_stream(
                cfg,
                move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
                    let frames = data.len() / channels.max(1);
                    mix_block(frames, &mut |idx, l, r| {
                        let base = idx * channels;
                        let to_u16 = |s: f32| {
                            ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16
                        };
                        if channels == 1 {
                            data[base] = to_u16((l + r) * 0.5);
                        } else if base + 1 < data.len() {
                            data[base] = to_u16(l);
                            data[base + 1] = to_u16(r);
                        }
                    });
                },
                err_fn,
                None,
            )
            .map_err(|e| e.to_string()),
        other => Err(format!("Unsupported output sample format: {other}")),
    }
}

fn resolve_input_device(host: &cpal::Host, id: &str) -> Option<Device> {
    if id == DEFAULT_DEVICE_ID {
        return host.default_input_device();
    }
    host.input_devices()
        .ok()?
        .find(|d| d.name().ok().as_deref() == Some(id))
        .or_else(|| host.default_input_device())
}

fn resolve_output_device(host: &cpal::Host, id: &str) -> Option<Device> {
    if id == DEFAULT_DEVICE_ID {
        return host.default_output_device();
    }
    host.output_devices()
        .ok()?
        .find(|d| d.name().ok().as_deref() == Some(id))
        .or_else(|| host.default_output_device())
}

#[inline]
fn push_interleaved_f32(data: &[f32], channels: usize, rings: &[Arc<StereoRingBuffer>]) {
    let ch = channels.max(1);
    let frames = data.len() / ch;
    for i in 0..frames {
        let base = i * ch;
        let l = data[base];
        let r = if ch >= 2 { data[base + 1] } else { l };
        for ring in rings {
            ring.push_frame(l, r);
        }
    }
}

#[inline]
fn push_interleaved_i16(data: &[i16], channels: usize, rings: &[Arc<StereoRingBuffer>]) {
    let ch = channels.max(1);
    let frames = data.len() / ch;
    let scale = 1.0 / (i16::MAX as f32);
    for i in 0..frames {
        let base = i * ch;
        let l = data[base] as f32 * scale;
        let r = if ch >= 2 { data[base + 1] as f32 * scale } else { l };
        for ring in rings {
            ring.push_frame(l, r);
        }
    }
}

#[inline]
fn push_interleaved_u16(data: &[u16], channels: usize, rings: &[Arc<StereoRingBuffer>]) {
    let ch = channels.max(1);
    let frames = data.len() / ch;
    for i in 0..frames {
        let base = i * ch;
        let to_f32 = |s: u16| (s as f32 / u16::MAX as f32) * 2.0 - 1.0;
        let l = to_f32(data[base]);
        let r = if ch >= 2 { to_f32(data[base + 1]) } else { l };
        for ring in rings {
            ring.push_frame(l, r);
        }
    }
}
