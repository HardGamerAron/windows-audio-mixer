use crate::apps::{find_pids_for_exes, AppLoopbackHandle};
use crate::dsp::{soft_limit, StereoRingBuffer};
use crate::fx::{NodeMeter, NodeMeterSnap, NodeProc};
use crate::model::{
    db_to_gain, AppConfig, DEFAULT_DEVICE_ID, TEST_TONE_ID, VIRTUAL_APP_CAPTURE_ID,
    VIRTUAL_SILENT_ID,
};
use crate::nodes::DspNode;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, SampleRate, Stream, StreamConfig, SupportedBufferSize};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct DeviceEntry {
    pub id: String,
    pub label: String,
}

#[derive(Clone)]
struct LiveInput {
    device_id: String,
    gain: f32,
    effectively_muted: bool,
    /// Indices into `LiveParams::buses` resolved once on the UI thread (zero hashing in audio cb)
    target_bus_indices: Vec<usize>,
    chain: Vec<LiveNode>,
}

/// One enabled DSP node. The processor keeps its memory across parameter changes.
#[derive(Clone)]
struct LiveNode {
    node: DspNode,
    sidechain_idx: Option<usize>,
    proc: Arc<Mutex<NodeProc>>,
}

fn run_chain(chain: &[LiveNode], mut l: f32, mut r: f32, dry: &[(f32, f32)]) -> (f32, f32) {
    for n in chain {
        let sc = n.sidechain_idx.and_then(|i| dry.get(i).copied()).unwrap_or((0.0, 0.0));
        // Only the audio callback locks this during playback, so it does not contend.
        if let Ok(mut proc) = n.proc.try_lock() {
            (l, r) = proc.process(l, r, sc);
        }
    }
    (l, r)
}

#[derive(Clone)]
struct LiveBus {
    is_virtual: bool,
    gain: f32,
    mute: bool,
    chain: Vec<LiveNode>,
}

#[derive(Clone)]
struct LiveParams {
    version: u64,
    limiter_enabled: bool,
    meter_decay: f32,
    inputs: Vec<LiveInput>,
    buses: Vec<LiveBus>,
}

impl Default for LiveParams {
    fn default() -> Self {
        Self {
            version: 0,
            limiter_enabled: true,
            meter_decay: 0.86,
            inputs: Vec::new(),
            buses: Vec::new(),
        }
    }
}

struct InputDspState {
    ring: Arc<StereoRingBuffer>,
    app_rings: Vec<Arc<StereoRingBuffer>>,
    peak: Arc<AtomicU32>,
    phase: f32,
}

struct BusDspState {
    peak: Arc<AtomicU32>,
}

#[derive(Clone)]
pub struct MeterBank {
    inputs: Arc<Mutex<HashMap<String, Arc<AtomicU32>>>>,
    outputs: Arc<Mutex<HashMap<String, Arc<AtomicU32>>>>,
    /// Lock-free global maximum peak across all inputs & buses for 0%-GPU idle sleep detection
    pub global_max_peak: Arc<AtomicU32>,
}

impl MeterBank {
    fn new() -> Self {
        Self {
            inputs: Arc::new(Mutex::new(HashMap::new())),
            outputs: Arc::new(Mutex::new(HashMap::new())),
            global_max_peak: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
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

    #[inline]
    pub fn max_peak(&self) -> f32 {
        f32::from_bits(self.global_max_peak.load(Ordering::Relaxed))
    }

    fn clear_all(&self) {
        self.global_max_peak
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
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
    pub running_flag: Arc<AtomicBool>,
    pub active_sample_rate: u32,
    pub active_buffer_size: u32,
    /// Measured EMA audio callback period in ms (stored as f32 bits, lock-free)
    pub callback_period_ms: Arc<AtomicU32>,
    /// Measured EMA DSP execution duration per callback in ms (stored as f32 bits, lock-free)
    pub dsp_ms: Arc<AtomicU32>,
    pub last_error: Option<String>,
    live_params: Arc<Mutex<LiveParams>>,
    procs: HashMap<u64, Arc<Mutex<NodeProc>>>,
    node_meters: HashMap<u64, Arc<NodeMeter>>,
    streams: Vec<Stream>,
    app_captures: Vec<AppLoopbackHandle>,
    param_version: u64,
}

impl AudioEngine {
    pub fn new() -> Self {
        let mut engine = Self {
            input_devices: Vec::new(),
            output_devices: Vec::new(),
            meters: MeterBank::new(),
            running: false,
            running_flag: Arc::new(AtomicBool::new(false)),
            active_sample_rate: 48_000,
            active_buffer_size: 256,
            callback_period_ms: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
            dsp_ms: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
            last_error: None,
            live_params: Arc::new(Mutex::new(LiveParams::default())),
            procs: HashMap::new(),
            node_meters: HashMap::new(),
            streams: Vec::new(),
            app_captures: Vec::new(),
            param_version: 1,
        };
        engine.refresh_devices();
        engine
    }

    pub fn node_meter(&self, id: u64) -> Option<NodeMeterSnap> {
        if !self.running {
            return None;
        }
        self.node_meters.get(&id).map(|m| m.snapshot())
    }

    pub fn set_node_audition(&self, id: u64, mode: u8) {
        if let Some(m) = self.node_meters.get(&id) {
            m.audition.store(mode, Ordering::Relaxed);
        }
    }

    pub fn clear_all_auditions(&self) {
        for m in self.node_meters.values() {
            m.audition.store(0, Ordering::Relaxed);
        }
    }

    pub fn nominal_buffer_ms(&self) -> f32 {
        if self.active_sample_rate > 0 {
            (self.active_buffer_size as f32 / self.active_sample_rate as f32) * 1000.0
        } else {
            0.0
        }
    }

    pub fn measured_engine_ms(&self) -> f32 {
        let period = f32::from_bits(self.callback_period_ms.load(Ordering::Relaxed));
        if period > 0.05 {
            period
        } else {
            self.nominal_buffer_ms()
        }
    }

    pub fn measured_dsp_ms(&self) -> f32 {
        f32::from_bits(self.dsp_ms.load(Ordering::Relaxed))
    }

    pub fn refresh_devices(&mut self) {
        let host = cpal::default_host();

        let mut inputs = vec![
            DeviceEntry {
                id: DEFAULT_DEVICE_ID.to_string(),
                label: "Default Microphone".to_string(),
            },
            DeviceEntry {
                id: VIRTUAL_APP_CAPTURE_ID.to_string(),
                label: "App Capture (No Cable)".to_string(),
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

        let mut outputs = vec![
            DeviceEntry {
                id: VIRTUAL_SILENT_ID.to_string(),
                label: "No Cable (Meter Only)".to_string(),
            },
            DeviceEntry {
                id: DEFAULT_DEVICE_ID.to_string(),
                label: "Default Speaker".to_string(),
            },
        ];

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

        let input_index: HashMap<&str, usize> = cfg
            .inputs
            .iter()
            .enumerate()
            .map(|(idx, c)| (c.id.as_str(), idx))
            .collect();
        let sr = self.active_sample_rate as f32;
        let mut old = std::mem::take(&mut self.procs);
        let mut old_meters = std::mem::take(&mut self.node_meters);
        let procs = &mut self.procs;
        let node_meters = &mut self.node_meters;
        let mut chain = |nodes: &[DspNode]| -> Vec<LiveNode> {
            nodes
                .iter()
                .map(|n| {
                    let proc = old
                        .remove(&n.id)
                        .unwrap_or_else(|| Arc::new(Mutex::new(NodeProc::new(n, sr))));
                    if let Some(m) = old_meters.remove(&n.id) {
                        node_meters.insert(n.id, m);
                    } else if let Ok(p) = proc.lock() {
                        node_meters.insert(n.id, p.meter.clone());
                    }
                    procs.insert(n.id, proc.clone());
                    (n, proc)
                })
                .filter(|(n, _)| n.enabled)
                .map(|(n, proc)| {
                    LiveNode {
                        node: n.clone(),
                        sidechain_idx: n.sidechain.as_deref().and_then(|id| input_index.get(id).copied()),
                        proc,
                    }
                })
                .collect()
        };

        let inputs = cfg
            .inputs
            .iter()
            .map(|ch| LiveInput {
                device_id: ch.device_id.clone(),
                gain: db_to_gain(ch.gain_db),
                effectively_muted: cfg.is_input_effectively_muted(ch, any_solo),
                target_bus_indices: ch
                    .output_ids
                    .iter()
                    .filter_map(|id| bus_index_by_id.get(id.as_str()).copied())
                    .collect(),
                chain: {
                    // Build even when bypassed so effect memory survives the FX toggle.
                    let built = chain(&ch.dsp);
                    if ch.use_fx { built } else { Vec::new() }
                },
            })
            .collect();

        let buses = cfg
            .outputs
            .iter()
            .map(|b| LiveBus {
                is_virtual: b.is_virtual,
                gain: db_to_gain(b.gain_db),
                mute: b.mute,
                chain: chain(&b.dsp),
            })
            .collect();

        if let Ok(mut guard) = self.live_params.lock() {
            guard.version = self.param_version;
            guard.limiter_enabled = cfg.limiter_enabled;
            guard.meter_decay = cfg.meter_decay.factor();
            guard.inputs = inputs;
            guard.buses = buses;
        }
    }

    pub fn stop(&mut self) {
        self.app_captures.clear();
        self.streams.clear();
        self.running = false;
        self.running_flag.store(false, Ordering::Relaxed);
        self.callback_period_ms
            .store(0.0_f32.to_bits(), Ordering::Relaxed);
        self.dsp_ms.store(0.0_f32.to_bits(), Ordering::Relaxed);
        self.meters.clear_all();
    }

    pub fn start(&mut self, cfg: &AppConfig) {
        self.stop();
        self.last_error = None;
        // Processors depend on the sample rate, so they are built once it is known.
        self.procs.clear();
        self.node_meters.clear();

        let host = cpal::default_host();

        // Resolve and group every active output (hardware outputs AND virtual buses)
        // by actual Windows endpoint name so multiple buses sharing one device sum cleanly,
        // while distinct hardware outputs & virtual cables each get their own live stream.
        struct OutputGroup {
            name: String,
            device: Device,
            has_hw: bool,
            bus_indices: Vec<usize>,
        }
        let mut out_groups: Vec<OutputGroup> = Vec::new();
        for (b_idx, bus) in cfg.outputs.iter().enumerate() {
            if bus.device_id == VIRTUAL_SILENT_ID {
                continue;
            }
            let Some(dev) = resolve_output_device_strict(&host, &bus.device_id) else {
                continue;
            };
            let dev_name = dev.name().unwrap_or_else(|_| bus.device_id.clone());
            if let Some(g) = out_groups.iter_mut().find(|g| g.name == dev_name) {
                g.bus_indices.push(b_idx);
                if !bus.is_virtual {
                    g.has_hw = true;
                }
            } else {
                out_groups.push(OutputGroup {
                    name: dev_name,
                    device: dev,
                    has_hw: !bus.is_virtual,
                    bus_indices: vec![b_idx],
                });
            }
        }

        // Fallback to default output only when at least one hardware output is present
        // and none could be strictly resolved.
        if out_groups.is_empty() && cfg.outputs.iter().any(|o| !o.is_virtual) {
            if let Some(dev) = host.default_output_device() {
                let dev_name = dev.name().unwrap_or_else(|_| DEFAULT_DEVICE_ID.to_string());
                let hw_idxs: Vec<usize> = cfg
                    .outputs
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| !o.is_virtual)
                    .map(|(i, _)| i)
                    .collect();
                out_groups.push(OutputGroup {
                    name: dev_name,
                    device: dev,
                    has_hw: true,
                    bus_indices: hw_idxs,
                });
            }
        }

        if out_groups.is_empty() {
            self.last_error = Some(
                "No output audio device or virtual cable is assigned. Assign a Playback device to an OUT or BUS strip."
                    .to_string(),
            );
            return;
        }

        // Pick a hardware output group as master clock when available; otherwise first assigned bus group.
        let master_group_pos = out_groups
            .iter()
            .position(|g| g.has_hw)
            .unwrap_or(0);
        let master_group = out_groups.remove(master_group_pos);
        let out_device = master_group.device;

        let out_supported = match out_device.default_output_config() {
            Ok(c) => c,
            Err(err) => {
                self.last_error = Some(format!("Output config error: {err}"));
                return;
            }
        };

        let out_format = out_supported.sample_format();
        let active_out_cfg =
            select_output_config(&out_device, out_supported, cfg.sample_rate, cfg.buffer_size);

        let out_sr = active_out_cfg.sample_rate.0 as f32;
        let out_channels = active_out_cfg.channels as usize;
        self.active_sample_rate = active_out_cfg.sample_rate.0;
        self.active_buffer_size = match active_out_cfg.buffer_size {
            BufferSize::Fixed(n) => n,
            BufferSize::Default => cfg.buffer_size,
        };
        self.sync_params(cfg);

        // Pre-allocate DSP states aligned by vector index to cached_params (zero hashing in callback)
        let mut input_states: Vec<InputDspState> = Vec::with_capacity(cfg.inputs.len());
        let mut capture_targets: HashMap<String, Vec<Arc<StereoRingBuffer>>> = HashMap::new();
        let mut active_app_captures: Vec<AppLoopbackHandle> = Vec::new();

        for ch in &cfg.inputs {
            let ring = Arc::new(StereoRingBuffer::new(4096));
            let peak = self.meters.input_atom(&ch.id);
            let mut app_rings: Vec<Arc<StereoRingBuffer>> = Vec::new();
            let use_app_capture = ch.device_id == VIRTUAL_APP_CAPTURE_ID
                || (ch.device_id == VIRTUAL_SILENT_ID && !ch.assigned_apps.is_empty());
            if use_app_capture {
                for (_exe, pid) in find_pids_for_exes(&ch.assigned_apps) {
                    let ar = Arc::new(StereoRingBuffer::new(4096));
                    let handle = AppLoopbackHandle::spawn(pid, self.active_sample_rate, ar.clone());
                    app_rings.push(ar);
                    active_app_captures.push(handle);
                }
            } else if ch.device_id != VIRTUAL_SILENT_ID && ch.device_id != TEST_TONE_ID {
                capture_targets
                    .entry(ch.device_id.clone())
                    .or_default()
                    .push(ring.clone());
            }
            input_states.push(InputDspState {
                ring,
                app_rings,
                peak,
                phase: 0.0,
            });
        }

        let mut bus_states: Vec<BusDspState> = Vec::with_capacity(cfg.outputs.len());
        for bus in &cfg.outputs {
            let peak = self.meters.output_atom(&bus.id);
            bus_states.push(BusDspState { peak });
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

        // Build per-bus routing masks for master output and lock-free SPSC rings for every
        // secondary hardware output / virtual playback cable.
        let mut master_bus_mask: Vec<bool> = vec![false; bus_states.len()];
        for &b_idx in &master_group.bus_indices {
            if let Some(slot) = master_bus_mask.get_mut(b_idx) {
                *slot = true;
            }
        }

        let mut bus_ring_sinks: Vec<Option<Arc<StereoRingBuffer>>> =
            vec![None; bus_states.len()];
        let use_lim_sec = cfg.limiter_enabled;
        for group in out_groups {
            let Ok(sec_supported) = group.device.default_output_config() else {
                continue;
            };
            let sec_format = sec_supported.sample_format();
            let sec_cfg =
                select_output_config(&group.device, sec_supported, cfg.sample_rate, cfg.buffer_size);
            let sec_channels = sec_cfg.channels as usize;

            let mut sec_rings: Vec<Arc<StereoRingBuffer>> =
                Vec::with_capacity(group.bus_indices.len());
            for &b_idx in &group.bus_indices {
                if b_idx < bus_ring_sinks.len() {
                    let ring = Arc::new(StereoRingBuffer::new(4096));
                    bus_ring_sinks[b_idx] = Some(ring.clone());
                    sec_rings.push(ring);
                }
            }
            if sec_rings.is_empty() {
                continue;
            }

            let err_sec = |err| {
                eprintln!("[native-audio] secondary output stream error: {err}");
            };
            let sec_block = move |frames: usize, write_sample: &mut dyn FnMut(usize, f32, f32)| {
                for frame_idx in 0..frames {
                    let mut sl = 0.0_f32;
                    let mut sr = 0.0_f32;
                    for ring in &sec_rings {
                        let (l, r) = ring.pop_frame();
                        sl += l;
                        sr += r;
                    }
                    if use_lim_sec {
                        sl = soft_limit(sl);
                        sr = soft_limit(sr);
                    } else {
                        sl = sl.clamp(-1.0, 1.0);
                        sr = sr.clamp(-1.0, 1.0);
                    }
                    write_sample(frame_idx, sl, sr);
                }
            };

            if let Ok(sec_stream) = build_output_stream_for_format(
                &group.device,
                &sec_cfg,
                sec_format,
                sec_channels,
                sec_block,
                err_sec,
            ) {
                if sec_stream.play().is_ok() {
                    active_streams.push(sec_stream);
                }
            }
        }

        let live_params = self.live_params.clone();
        let global_max_peak = self.meters.global_max_peak.clone();
        let cb_period_atom = self.callback_period_ms.clone();
        let dsp_ms_atom = self.dsp_ms.clone();
        let mut last_cb_start: Option<Instant> = None;
        let mut cached_params = live_params.lock().unwrap().clone();
        let mut cached_version = cached_params.version;

        let mut bus_accum: Vec<(f32, f32)> = vec![(0.0, 0.0); bus_states.len()];
        let mut dry: Vec<(f32, f32)> = vec![(0.0, 0.0); input_states.len()];
        let mut in_peaks: Vec<f32> = vec![0.0; input_states.len()];
        let mut bus_peaks: Vec<f32> = vec![0.0; bus_states.len()];

        let mix_block = move |frames: usize, write_sample: &mut dyn FnMut(usize, f32, f32)| {
            let cb_now = Instant::now();
            if let Some(prev_t) = last_cb_start {
                let dt_ms = (cb_now.duration_since(prev_t).as_secs_f32() * 1000.0).clamp(0.1, 500.0);
                let prev_ms = f32::from_bits(cb_period_atom.load(Ordering::Relaxed));
                let next_ms = if prev_ms > 0.05 {
                    prev_ms * 0.85 + dt_ms * 0.15
                } else {
                    dt_ms
                };
                cb_period_atom.store(next_ms.to_bits(), Ordering::Relaxed);
            }
            last_cb_start = Some(cb_now);

            // Non-blocking snapshot check — never stalls real-time audio
            if let Ok(guard) = live_params.try_lock() {
                if guard.version != cached_version
                    && guard.inputs.len() == input_states.len()
                    && guard.buses.len() == bus_states.len()
                {
                    cached_version = guard.version;
                    cached_params = guard.clone();
                    let chains = cached_params
                        .inputs
                        .iter()
                        .map(|i| &i.chain)
                        .chain(cached_params.buses.iter().map(|b| &b.chain));
                    for n in chains.flatten() {
                        if let Ok(mut proc) = n.proc.try_lock() {
                            proc.update(&n.node);
                        }
                    }
                }
            }

            let use_limiter = cached_params.limiter_enabled;
            let decay = cached_params.meter_decay;

            in_peaks.fill(0.0);
            bus_peaks.fill(0.0);

            for frame_idx in 0..frames {
                bus_accum.fill((0.0, 0.0));

                // Read every source first so sidechain nodes can listen to any channel.
                for ((inp, st), slot) in cached_params
                    .inputs
                    .iter()
                    .zip(input_states.iter_mut())
                    .zip(dry.iter_mut())
                {
                    *slot = match inp.device_id.as_str() {
                        VIRTUAL_APP_CAPTURE_ID => {
                            let mut l = 0.0_f32;
                            let mut r = 0.0_f32;
                            for ar in &st.app_rings {
                                let (al, ar_s) = ar.pop_frame();
                                l += al;
                                r += ar_s;
                            }
                            (l, r)
                        }
                        VIRTUAL_SILENT_ID => {
                            if st.app_rings.is_empty() {
                                (0.0, 0.0)
                            } else {
                                let mut l = 0.0_f32;
                                let mut r = 0.0_f32;
                                for ar in &st.app_rings {
                                    let (al, ar_s) = ar.pop_frame();
                                    l += al;
                                    r += ar_s;
                                }
                                (l, r)
                            }
                        }
                        TEST_TONE_ID => {
                            let s = (st.phase * TAU).sin() * 0.22;
                            st.phase = (st.phase + 220.0 / out_sr) % 1.0;
                            (s, s)
                        }
                        _ => st.ring.pop_frame(),
                    };
                }

                for (i, inp) in cached_params.inputs.iter().enumerate() {
                    let (l0, r0) = dry.get(i).copied().unwrap_or((0.0, 0.0));
                    let (mut l, mut r) = run_chain(&inp.chain, l0, r0, &dry);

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

                for (b_idx, bus) in cached_params.buses.iter().enumerate().take(bus_peaks.len()) {
                    let (mut bl, mut br) = bus_accum[b_idx];
                    (bl, br) = run_chain(&bus.chain, bl, br, &dry);
                    bl *= bus.gain;
                    br *= bus.gain;
                    if use_limiter {
                        bl = soft_limit(bl);
                        br = soft_limit(br);
                    } else {
                        bl = bl.clamp(-1.0, 1.0);
                        br = br.clamp(-1.0, 1.0);
                    }

                    if bus.mute {
                        bl = 0.0;
                        br = 0.0;
                    }

                    let bpk = bl.abs().max(br.abs());
                    if bpk > bus_peaks[b_idx] {
                        bus_peaks[b_idx] = bpk;
                    }

                    if master_bus_mask.get(b_idx).copied().unwrap_or(false) {
                        master_l += bl;
                        master_r += br;
                    }
                    if let Some(Some(ring)) = bus_ring_sinks.get(b_idx) {
                        ring.push_frame(bl, br);
                    }
                }

                let (out_l, out_r) = if use_limiter {
                    (soft_limit(master_l), soft_limit(master_r))
                } else {
                    (master_l.clamp(-1.0, 1.0), master_r.clamp(-1.0, 1.0))
                };
                write_sample(frame_idx, out_l, out_r);
            }

            // Publish smoothed meter peaks lock-free and track global max for 0%-GPU idle sleep
            let mut global_max = 0.0_f32;
            for (st, &pk) in input_states.iter().zip(in_peaks.iter()) {
                let prev = f32::from_bits(st.peak.load(Ordering::Relaxed));
                let next = pk.max(prev * decay);
                let snapped = if next < 0.0002 { 0.0 } else { next };
                st.peak.store(snapped.to_bits(), Ordering::Relaxed);
                if snapped > global_max {
                    global_max = snapped;
                }
            }
            for (bst, &pk) in bus_states.iter().zip(bus_peaks.iter()) {
                let prev = f32::from_bits(bst.peak.load(Ordering::Relaxed));
                let next = pk.max(prev * decay);
                let snapped = if next < 0.0002 { 0.0 } else { next };
                bst.peak.store(snapped.to_bits(), Ordering::Relaxed);
                if snapped > global_max {
                    global_max = snapped;
                }
            }
            global_max_peak.store(global_max.to_bits(), Ordering::Relaxed);

            let elapsed_ms = (cb_now.elapsed().as_secs_f32() * 1000.0).clamp(0.0, 200.0);
            let prev_dsp = f32::from_bits(dsp_ms_atom.load(Ordering::Relaxed));
            let next_dsp = if prev_dsp > 0.001 {
                prev_dsp * 0.80 + elapsed_ms * 0.20
            } else {
                elapsed_ms
            };
            dsp_ms_atom.store(next_dsp.to_bits(), Ordering::Relaxed);
        };

        let err_out = |err| {
            eprintln!("[native-audio] output stream error: {err}");
        };

        let out_stream_res = build_output_stream_for_format(
            &out_device,
            &active_out_cfg,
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
                self.app_captures = active_app_captures;
                self.running = true;
                self.running_flag.store(true, Ordering::Relaxed);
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

fn select_output_config(
    device: &Device,
    supported: cpal::SupportedStreamConfig,
    req_sr: u32,
    req_buf: u32,
) -> StreamConfig {
    let out_format = supported.sample_format();
    let mut active_cfg: StreamConfig = supported.into();
    if let Ok(ranges) = device.supported_output_configs() {
        let target_ch = active_cfg.channels;
        for range in ranges {
            if range.sample_format() == out_format && range.channels() == target_ch {
                if req_sr > 0
                    && req_sr >= range.min_sample_rate().0
                    && req_sr <= range.max_sample_rate().0
                {
                    active_cfg.sample_rate = SampleRate(req_sr);
                }
                if req_buf > 0 {
                    if let SupportedBufferSize::Range { min, max } = *range.buffer_size() {
                        if req_buf >= min && req_buf <= max {
                            active_cfg.buffer_size = BufferSize::Fixed(req_buf);
                        }
                    }
                }
                break;
            }
        }
    }
    active_cfg
}

fn resolve_input_device(host: &cpal::Host, id: &str) -> Option<Device> {
    if id == DEFAULT_DEVICE_ID {
        return host.default_input_device();
    }
    host.input_devices()
        .ok()?
        .find(|d| d.name().ok().as_deref() == Some(id))
}

fn resolve_output_device_strict(host: &cpal::Host, id: &str) -> Option<Device> {
    if id == VIRTUAL_SILENT_ID {
        return None;
    }
    if id == DEFAULT_DEVICE_ID {
        return host.default_output_device();
    }
    host.output_devices()
        .ok()?
        .find(|d| d.name().ok().as_deref() == Some(id))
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
