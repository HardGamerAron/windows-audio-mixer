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
    pub fx: InputFx,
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
}

fn default_input_strip_width() -> f32 {
    196.0
}

fn default_out_strip_width() -> f32 {
    112.0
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
        }
    }
}

impl AppConfig {
    pub fn alloc_id(&mut self, prefix: &str) -> String {
        let id = self.next_id;
        self.next_id += 1;
        format!("{prefix}-{id}")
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
