use crate::nodes::{DspNode, NodeKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const VIRTUAL_SILENT_ID: &str = "__virtual_silent__";
pub const TEST_TONE_ID: &str = "__test_signal__";
pub const DEFAULT_DEVICE_ID: &str = "__default__";

pub const HARDWARE_PALETTE: [[u8; 3]; 6] = [
    [0x2e, 0xe6, 0xa6], // Mint
    [0xf5, 0x9e, 0x0b], // Amber
    [0x38, 0xbd, 0xf8], // Sky
    [0xfb, 0x71, 0x85], // Rose
    [0xa3, 0xe6, 0x35], // Lime
    [0xfb, 0x92, 0x3c], // Orange
];

pub const BUS_PALETTE: [[u8; 3]; 6] = [
    [0x22, 0xd3, 0xee], // Cyan
    [0xc0, 0x84, 0xfc], // Violet
    [0xf4, 0x72, 0xb6], // Pink
    [0x60, 0xa5, 0xfa], // Blue
    [0x34, 0xd3, 0x99], // Emerald
    [0xfa, 0xcc, 0x15], // Yellow
];

pub fn hardware_rgb(index: usize) -> [u8; 3] {
    HARDWARE_PALETTE[index % HARDWARE_PALETTE.len()]
}

pub fn bus_rgb(index: usize) -> [u8; 3] {
    BUS_PALETTE[index % BUS_PALETTE.len()]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Skin {
    #[default]
    StudioGlass,
    Obsidian,
    AuroraGlass,
    MidnightViolet,
    DaylightGlass,
}

impl Skin {
    pub const ALL: [Skin; 5] = [
        Skin::StudioGlass,
        Skin::Obsidian,
        Skin::AuroraGlass,
        Skin::MidnightViolet,
        Skin::DaylightGlass,
    ];

    pub fn is_dark(self) -> bool {
        !matches!(self, Skin::DaylightGlass)
    }

    pub fn is_glass(self) -> bool {
        !matches!(self, Skin::Obsidian)
    }

    pub fn preview_swatches(self) -> ([u8; 3], [u8; 3], [u8; 3]) {
        match self {
            Skin::StudioGlass => ([0x08, 0x0b, 0x10], [0x2e, 0xe6, 0xa6], [0x22, 0xd3, 0xee]),
            Skin::Obsidian => ([0x06, 0x08, 0x0a], [0x2e, 0xe6, 0xa6], [0x47, 0x55, 0x69]),
            Skin::AuroraGlass => ([0x07, 0x14, 0x18], [0x34, 0xd3, 0x99], [0x38, 0xbd, 0xf8]),
            Skin::MidnightViolet => ([0x0d, 0x0a, 0x19], [0xc0, 0x84, 0xfc], [0xf4, 0x72, 0xb6]),
            Skin::DaylightGlass => ([0xe4, 0xec, 0xf5], [0x0d, 0x94, 0x88], [0x3b, 0x82, 0xf6]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    English,
    Hungarian,
    German,
    Spanish,
    French,
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::English,
        Language::Hungarian,
        Language::German,
        Language::Spanish,
        Language::French,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Hungarian => "Magyar",
            Language::German => "Deutsch",
            Language::Spanish => "Español",
            Language::French => "Français",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MeterDecay {
    Fast,
    #[default]
    Balanced,
    Smooth,
}

impl MeterDecay {
    pub const ALL: [MeterDecay; 3] = [MeterDecay::Fast, MeterDecay::Balanced, MeterDecay::Smooth];

    pub fn factor(self) -> f32 {
        match self {
            MeterDecay::Fast => 0.78,
            MeterDecay::Balanced => 0.86,
            MeterDecay::Smooth => 0.92,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterKind {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
    Notch,
}

impl FilterKind {
    pub const ALL: [FilterKind; 6] = [
        FilterKind::Peak,
        FilterKind::LowShelf,
        FilterKind::HighShelf,
        FilterKind::LowPass,
        FilterKind::HighPass,
        FilterKind::Notch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilterKind::Peak => "PEAK",
            FilterKind::LowShelf => "LOW SHELF",
            FilterKind::HighShelf => "HIGH SHELF",
            FilterKind::LowPass => "LOW PASS",
            FilterKind::HighPass => "HIGH PASS",
            FilterKind::Notch => "NOTCH",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqBand {
    pub enabled: bool,
    pub kind: FilterKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

pub fn default_eq_bands() -> Vec<EqBand> {
    vec![
        EqBand {
            enabled: true,
            kind: FilterKind::LowShelf,
            freq_hz: 80.0,
            gain_db: 0.0,
            q: 0.7,
        },
        EqBand {
            enabled: true,
            kind: FilterKind::Peak,
            freq_hz: 250.0,
            gain_db: 0.0,
            q: 0.7,
        },
        EqBand {
            enabled: true,
            kind: FilterKind::Peak,
            freq_hz: 1000.0,
            gain_db: 0.0,
            q: 0.7,
        },
        EqBand {
            enabled: true,
            kind: FilterKind::Peak,
            freq_hz: 4000.0,
            gain_db: 0.0,
            q: 0.7,
        },
        EqBand {
            enabled: true,
            kind: FilterKind::HighShelf,
            freq_hz: 10000.0,
            gain_db: 0.0,
            q: 0.7,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputFx {
    pub gate_enabled: bool,
    pub gate_threshold_db: f32,
    pub comp_enabled: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub comp_makeup_db: f32,
    pub eq_enabled: bool,
    pub eq_bands: Vec<EqBand>,
}

impl Default for InputFx {
    fn default() -> Self {
        Self {
            gate_enabled: false,
            gate_threshold_db: -48.0,
            comp_enabled: false,
            comp_threshold_db: -18.0,
            comp_ratio: 3.0,
            comp_makeup_db: 0.0,
            eq_enabled: true,
            eq_bands: default_eq_bands(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InputChannel {
    pub id: String,
    pub label: String,
    pub device_id: String,
    pub gain_db: f32,
    pub mute: bool,
    pub solo: bool,
    pub use_fx: bool,
    pub output_ids: Vec<String>,
    /// Settings from older versions; only read once to build `dsp`.
    pub fx: InputFx,
    #[serde(default)]
    pub dsp: Vec<DspNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputBus {
    pub id: String,
    pub label: String,
    pub is_virtual: bool,
    pub device_id: String,
    pub gain_db: f32,
    pub mute: bool,
    pub eq_enabled: bool,
    pub eq_bands: Vec<EqBand>,
    #[serde(default)]
    pub dsp: Vec<DspNode>,
}

fn default_input_strip_width() -> f32 {
    172.0
}

fn default_out_strip_width() -> f32 {
    114.0
}

fn default_true() -> bool {
    true
}

fn default_meter_fps() -> u32 {
    24
}

fn default_glass_opacity() -> f32 {
    0.78
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub inputs: Vec<InputChannel>,
    pub outputs: Vec<OutputBus>,
    pub dark_mode: bool,
    pub auto_start_engine: bool,
    pub sample_rate: u32,
    pub buffer_size: u32,
    pub next_id: u64,
    #[serde(default = "default_input_strip_width")]
    pub input_strip_width: f32,
    #[serde(default = "default_out_strip_width")]
    pub out_strip_width: f32,
    #[serde(default)]
    pub inputs_section_width: Option<f32>,
    #[serde(default)]
    pub hardware_section_width: Option<f32>,
    #[serde(default)]
    pub strip_widths: BTreeMap<String, f32>,
    #[serde(default)]
    pub language: Language,
    #[serde(default = "default_true")]
    pub smart_idle: bool,
    #[serde(default = "default_meter_fps")]
    pub meter_fps: u32,
    #[serde(default)]
    pub low_gpu_mode: bool,
    #[serde(default = "default_true")]
    pub limiter_enabled: bool,
    #[serde(default)]
    pub meter_decay: MeterDecay,
    #[serde(default = "default_true")]
    pub show_peak_readout: bool,
    #[serde(default = "default_true")]
    pub show_source_badges: bool,
    #[serde(default = "default_true")]
    pub show_active_glow: bool,
    #[serde(default)]
    pub confirm_delete: bool,
    #[serde(default)]
    pub skin: Skin,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f32,
    #[serde(default = "default_true")]
    pub ambient_backdrop: bool,
    /// Skin the theme button returns to when switching back to dark.
    #[serde(default)]
    pub last_dark_skin: Skin,
    #[serde(default)]
    pub dsp_migrated: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            inputs: vec![
                InputChannel {
                    id: "in-1".to_string(),
                    label: "MICROPHONE".to_string(),
                    device_id: DEFAULT_DEVICE_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    solo: false,
                    use_fx: true,
                    output_ids: vec!["hw-1".to_string(), "bus-1".to_string()],
                    fx: InputFx::default(),
                    dsp: Vec::new(),
                },
                InputChannel {
                    id: "in-2".to_string(),
                    label: "GAME".to_string(),
                    device_id: VIRTUAL_SILENT_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    solo: false,
                    use_fx: true,
                    output_ids: vec![
                        "hw-1".to_string(),
                        "hw-2".to_string(),
                        "bus-2".to_string(),
                    ],
                    fx: InputFx::default(),
                    dsp: Vec::new(),
                },
                InputChannel {
                    id: "in-3".to_string(),
                    label: "MUSIC".to_string(),
                    device_id: VIRTUAL_SILENT_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    solo: false,
                    use_fx: true,
                    output_ids: vec![
                        "hw-1".to_string(),
                        "hw-2".to_string(),
                        "bus-4".to_string(),
                    ],
                    fx: InputFx::default(),
                    dsp: Vec::new(),
                },
            ],
            outputs: vec![
                OutputBus {
                    id: "hw-1".to_string(),
                    label: "SPEAKERS".to_string(),
                    is_virtual: false,
                    device_id: DEFAULT_DEVICE_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    eq_enabled: false,
                    eq_bands: default_eq_bands(),
                    dsp: Vec::new(),
                },
                OutputBus {
                    id: "hw-2".to_string(),
                    label: "HEADPHONES".to_string(),
                    is_virtual: false,
                    device_id: DEFAULT_DEVICE_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    eq_enabled: false,
                    eq_bands: default_eq_bands(),
                    dsp: Vec::new(),
                },
                OutputBus {
                    id: "bus-1".to_string(),
                    label: "MIC".to_string(),
                    is_virtual: true,
                    device_id: VIRTUAL_SILENT_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    eq_enabled: true,
                    eq_bands: default_eq_bands(),
                    dsp: Vec::new(),
                },
                OutputBus {
                    id: "bus-2".to_string(),
                    label: "GAME".to_string(),
                    is_virtual: true,
                    device_id: VIRTUAL_SILENT_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    eq_enabled: true,
                    eq_bands: default_eq_bands(),
                    dsp: Vec::new(),
                },
                OutputBus {
                    id: "bus-3".to_string(),
                    label: "CALL".to_string(),
                    is_virtual: true,
                    device_id: VIRTUAL_SILENT_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    eq_enabled: true,
                    eq_bands: default_eq_bands(),
                    dsp: Vec::new(),
                },
                OutputBus {
                    id: "bus-4".to_string(),
                    label: "MUSIC".to_string(),
                    is_virtual: true,
                    device_id: VIRTUAL_SILENT_ID.to_string(),
                    gain_db: 0.0,
                    mute: false,
                    eq_enabled: true,
                    eq_bands: default_eq_bands(),
                    dsp: Vec::new(),
                },
            ],
            dark_mode: true,
            auto_start_engine: true,
            sample_rate: 48_000,
            buffer_size: 256,
            next_id: 10,
            input_strip_width: default_input_strip_width(),
            out_strip_width: default_out_strip_width(),
            inputs_section_width: None,
            hardware_section_width: None,
            strip_widths: BTreeMap::new(),
            language: Language::English,
            smart_idle: true,
            meter_fps: default_meter_fps(),
            low_gpu_mode: false,
            limiter_enabled: true,
            meter_decay: MeterDecay::Balanced,
            show_peak_readout: true,
            show_source_badges: true,
            show_active_glow: true,
            confirm_delete: false,
            skin: Skin::StudioGlass,
            glass_opacity: default_glass_opacity(),
            ambient_backdrop: true,
            last_dark_skin: Skin::StudioGlass,
            dsp_migrated: true,
        }
    }
}

impl AppConfig {
    pub fn alloc_id(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        format!("{prefix}-{id}")
    }

    /// Turns the old fixed Gate / Compressor / EQ settings into nodes, keeping the sound the same.
    pub fn migrate_dsp(&mut self) {
        if self.dsp_migrated {
            return;
        }
        self.dsp_migrated = true;
        let audible = |bands: &[EqBand]| {
            bands.iter().any(|b| {
                b.enabled
                    && (b.gain_db.abs() > 0.05
                        || matches!(b.kind, FilterKind::LowPass | FilterKind::HighPass | FilterKind::Notch))
            })
        };
        let mut next = self.next_id;
        let mut node = |kind, params: Option<Vec<f32>>, bands: Option<Vec<EqBand>>| {
            let mut n = DspNode::new(next, kind);
            next += 1;
            if let Some(p) = params {
                n.params = p;
            }
            if let Some(b) = bands {
                n.eq_bands = b;
            }
            n
        };
        for ch in &mut self.inputs {
            let fx = &ch.fx;
            if fx.gate_enabled {
                ch.dsp.push(node(NodeKind::Gate, Some(vec![fx.gate_threshold_db, 120.0]), None));
            }
            if fx.comp_enabled {
                let p = vec![fx.comp_threshold_db, fx.comp_ratio, fx.comp_makeup_db];
                ch.dsp.push(node(NodeKind::Compressor, Some(p), None));
            }
            if fx.eq_enabled && audible(&fx.eq_bands) {
                ch.dsp.push(node(NodeKind::Eq, None, Some(fx.eq_bands.clone())));
            }
        }
        for bus in &mut self.outputs {
            if bus.eq_enabled && audible(&bus.eq_bands) {
                bus.dsp.push(node(NodeKind::Eq, None, Some(bus.eq_bands.clone())));
            }
        }
        self.next_id = next;
    }

    pub fn hardware_indices(&self) -> Vec<usize> {
        self.outputs
            .iter()
            .enumerate()
            .filter(|(_, o)| !o.is_virtual)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn virtual_indices(&self) -> Vec<usize> {
        self.outputs
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_virtual)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn has_any_solo(&self) -> bool {
        self.inputs.iter().any(|ch| ch.solo)
    }

    pub fn is_input_effectively_muted(&self, ch: &InputChannel, any_solo: bool) -> bool {
        ch.mute || (any_solo && !ch.solo)
    }

    pub fn count_sources_for_bus(&self, bus_id: &str) -> usize {
        self.inputs
            .iter()
            .filter(|ch| ch.output_ids.iter().any(|id| id == bus_id))
            .count()
    }

    pub fn toggle_input_output(&mut self, input_id: &str, bus_id: &str) {
        if let Some(ch) = self.inputs.iter_mut().find(|c| c.id == input_id) {
            if let Some(pos) = ch.output_ids.iter().position(|id| id == bus_id) {
                ch.output_ids.remove(pos);
            } else {
                ch.output_ids.push(bus_id.to_string());
            }
        }
    }

    pub fn remove_output_bus(&mut self, bus_id: &str) {
        self.outputs.retain(|o| o.id != bus_id);
        for ch in &mut self.inputs {
            ch.output_ids.retain(|id| id != bus_id);
        }
    }

    pub fn reset_layout(&mut self) {
        self.input_strip_width = default_input_strip_width();
        self.out_strip_width = default_out_strip_width();
        self.inputs_section_width = None;
        self.hardware_section_width = None;
        self.strip_widths.clear();
    }

    pub fn reset_audio_settings(&mut self) {
        self.auto_start_engine = true;
        self.sample_rate = 48_000;
        self.buffer_size = 256;
        self.limiter_enabled = true;
        self.meter_decay = MeterDecay::Balanced;
        self.smart_idle = true;
        self.meter_fps = default_meter_fps();
        self.low_gpu_mode = false;
    }

    pub fn effective_meter_fps(&self) -> u32 {
        if self.low_gpu_mode {
            self.meter_fps.min(15).max(10)
        } else {
            self.meter_fps.clamp(10, 60)
        }
    }
}

#[inline]
pub fn db_to_gain(db: f32) -> f32 {
    if db <= -60.0 {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

#[inline]
pub fn gain_to_db(gain: f32) -> f32 {
    if gain <= 0.0001 {
        -60.0
    } else {
        (20.0 * gain.log10()).clamp(-60.0, 12.0)
    }
}

/// Maps dB [-60..+12] to normalized vertical fader position [0..1]
#[inline]
pub fn db_to_norm(db: f32) -> f32 {
    ((db + 60.0) / 72.0).clamp(0.0, 1.0)
}

#[inline]
pub fn norm_to_db(norm: f32) -> f32 {
    (norm.clamp(0.0, 1.0) * 72.0) - 60.0
}

pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|mut p| {
        p.push("WindowsAudioMixer");
        p.push("native-config.json");
        p
    })
}

pub fn load_config() -> AppConfig {
    let Some(path) = config_path() else {
        return AppConfig::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).ok())
        .map(|mut cfg| {
            cfg.migrate_dsp();
            cfg
        })
        .unwrap_or_default()
}

pub fn save_config(cfg: &AppConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_keeps_its_effects() {
        let mut old = AppConfig::default();
        old.inputs[0].fx.gate_enabled = true;
        old.inputs[0].fx.comp_enabled = true;
        old.inputs[0].fx.eq_bands[2].gain_db = 4.0;
        // Strip everything an older version would not have written.
        let mut json = serde_json::to_value(&old).unwrap();
        let root = json.as_object_mut().unwrap();
        root.remove("dsp_migrated");
        root.remove("last_dark_skin");
        for key in ["inputs", "outputs"] {
            for ch in root[key].as_array_mut().unwrap() {
                ch.as_object_mut().unwrap().remove("dsp");
            }
        }

        let mut cfg: AppConfig = serde_json::from_value(json).unwrap();
        cfg.migrate_dsp();
        let kinds: Vec<_> = cfg.inputs[0].dsp.iter().map(|n| n.kind).collect();
        assert_eq!(kinds, [NodeKind::Gate, NodeKind::Compressor, NodeKind::Eq]);
        assert!(cfg.inputs[1].dsp.is_empty(), "a flat EQ should not become a node");
        cfg.migrate_dsp();
        assert_eq!(cfg.inputs[0].dsp.len(), 3);
    }
}
