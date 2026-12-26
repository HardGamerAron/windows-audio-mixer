use crate::nodes::{DspNode, NodeKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const VIRTUAL_SILENT_ID: &str = "__virtual_silent__";
pub const VIRTUAL_APP_CAPTURE_ID: &str = "__app_capture__";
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

    pub fn tag(self) -> &'static str {
        match self {
            Skin::StudioGlass => "GLASS · DARK",
            Skin::Obsidian => "FLAT · DARK",
            Skin::AuroraGlass => "GLASS · TEAL",
            Skin::MidnightViolet => "GLASS · VIOLET",
            Skin::DaylightGlass => "GLASS · LIGHT",
        }
    }

    pub fn dot_rgb(self) -> [u8; 3] {
        match self {
            Skin::StudioGlass => [0x64, 0x74, 0x8b],
            Skin::Obsidian => [0x94, 0xa3, 0xb8],
            Skin::AuroraGlass => [0x14, 0xb8, 0xa6],
            Skin::MidnightViolet => [0xa8, 0x55, 0xf7],
            Skin::DaylightGlass => [0x38, 0xbd, 0xf8],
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

    pub fn code(self) -> &'static str {
        match self {
            Language::English => "EN",
            Language::Hungarian => "HU",
            Language::German => "DE",
            Language::Spanish => "ES",
            Language::French => "FR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiPreset {
    StudioGlass,
    MinimalOverlay,
    #[default]
    DeepSlate,
    DaylightFrost,
    CompactStreamer,
    Custom,
}

impl UiPreset {
    pub const SELECTABLE: [UiPreset; 5] = [
        UiPreset::DeepSlate,
        UiPreset::StudioGlass,
        UiPreset::MinimalOverlay,
        UiPreset::DaylightFrost,
        UiPreset::CompactStreamer,
    ];

    pub fn title(self) -> &'static str {
        match self {
            UiPreset::DeepSlate => "Deep Slate",
            UiPreset::StudioGlass => "Slate Glass",
            UiPreset::MinimalOverlay => "Slate Minimal",
            UiPreset::DaylightFrost => "Slate Violet",
            UiPreset::CompactStreamer => "Slate Compact",
            UiPreset::Custom => "Custom",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            UiPreset::DeepSlate => "SLATE · 92%",
            UiPreset::StudioGlass => "GLASS · 86%",
            UiPreset::MinimalOverlay => "CLEAN · 74%",
            UiPreset::DaylightFrost => "VIOLET · 88%",
            UiPreset::CompactStreamer => "COMPACT · 92%",
            UiPreset::Custom => "CUSTOM",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            UiPreset::DeepSlate => "High-contrast cool slate surfaces for crisp readability over busy wallpapers.",
            UiPreset::StudioGlass => "Cool deep-slate palette with subtle frosted glass panels and telemetry.",
            UiPreset::MinimalOverlay => "Streamlined deep slate hiding telemetry and extra chrome for low clutter.",
            UiPreset::DaylightFrost => "Deep-slate surfaces paired with muted violet glass accents and full telemetry.",
            UiPreset::CompactStreamer => "Deep-slate palette with tighter channel strips so more inputs fit side-by-side.",
            UiPreset::Custom => "Customized appearance and layout settings.",
        }
    }

    pub fn dot_rgb(self) -> [u8; 3] {
        match self {
            UiPreset::DeepSlate => [0x64, 0x74, 0x8b],
            UiPreset::StudioGlass => [0x47, 0x55, 0x69],
            UiPreset::MinimalOverlay => [0x94, 0xa3, 0xb8],
            UiPreset::DaylightFrost => [0x8b, 0x5c, 0xf6],
            UiPreset::CompactStreamer => [0x2e, 0xe6, 0xa6],
            UiPreset::Custom => [0xa7, 0x8b, 0xfa],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotkeyAction {
    ToggleEngine,
    MuteMaster,
    MasterVolUp,
    MasterVolDown,
    MuteInput1,
    BypassInput1Fx,
    ToggleTray,
}

impl HotkeyAction {
    pub fn title(self) -> &'static str {
        match self {
            HotkeyAction::ToggleEngine => "Start / Stop Audio Engine",
            HotkeyAction::MuteMaster => "Mute / Unmute Master Output",
            HotkeyAction::MasterVolUp => "Master Volume +5%",
            HotkeyAction::MasterVolDown => "Master Volume -5%",
            HotkeyAction::MuteInput1 => "Mute / Unmute Input 1 (Mic)",
            HotkeyAction::BypassInput1Fx => "Bypass / Enable Input 1 FX Chain",
            HotkeyAction::ToggleTray => "Show / Minimize to Tray",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            HotkeyAction::ToggleEngine => "Toggle live WASAPI audio routing and DSP processing on or off.",
            HotkeyAction::MuteMaster => "Silence or restore the master output stage (compatible with Media Mute key).",
            HotkeyAction::MasterVolUp => "Step master output level upward (compatible with Volume Up media key).",
            HotkeyAction::MasterVolDown => "Step master output level downward (compatible with Volume Down media key).",
            HotkeyAction::MuteInput1 => "Toggle mute on the primary microphone input strip.",
            HotkeyAction::BypassInput1Fx => "Toggle the DSP FX chain bypass on Input 1.",
            HotkeyAction::ToggleTray => "Switch between the full mixer window and the compact system tray dock.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub action: HotkeyAction,
    pub shortcut: String,
    #[serde(default)]
    pub media_key: Option<String>,
}

pub fn default_hotkeys() -> Vec<HotkeyBinding> {
    vec![
        HotkeyBinding {
            action: HotkeyAction::ToggleEngine,
            shortcut: "Ctrl+Shift+E".to_string(),
            media_key: None,
        },
        HotkeyBinding {
            action: HotkeyAction::MuteMaster,
            shortcut: String::new(),
            media_key: Some("Volume Mute".to_string()),
        },
        HotkeyBinding {
            action: HotkeyAction::MasterVolUp,
            shortcut: String::new(),
            media_key: Some("Volume Up".to_string()),
        },
        HotkeyBinding {
            action: HotkeyAction::MasterVolDown,
            shortcut: String::new(),
            media_key: Some("Volume Down".to_string()),
        },
        HotkeyBinding {
            action: HotkeyAction::MuteInput1,
            shortcut: "Ctrl+Shift+M".to_string(),
            media_key: None,
        },
        HotkeyBinding {
            action: HotkeyAction::BypassInput1Fx,
            shortcut: "Ctrl+Shift+F".to_string(),
            media_key: None,
        },
        HotkeyBinding {
            action: HotkeyAction::ToggleTray,
            shortcut: "Ctrl+Shift+H".to_string(),
            media_key: None,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VstFormat {
    Vst3,
    Vst2,
}

impl VstFormat {
    pub fn label(self) -> &'static str {
        match self {
            VstFormat::Vst3 => "VST3",
            VstFormat::Vst2 => "VST2",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VstPluginEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub format: VstFormat,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UpdateSchedule {
    Startup,
    Daily,
    #[default]
    Weekly,
    Monthly,
    Never,
}

impl UpdateSchedule {
    pub const ALL: [UpdateSchedule; 5] = [
        UpdateSchedule::Startup,
        UpdateSchedule::Daily,
        UpdateSchedule::Weekly,
        UpdateSchedule::Monthly,
        UpdateSchedule::Never,
    ];

    pub fn label(self) -> &'static str {
        match self {
            UpdateSchedule::Startup => "Every Startup",
            UpdateSchedule::Daily => "Every Day",
            UpdateSchedule::Weekly => "Every Week",
            UpdateSchedule::Monthly => "Every Month",
            UpdateSchedule::Never => "Never",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            UpdateSchedule::Startup => "Check automatically every time the mixer opens.",
            UpdateSchedule::Daily => "Check at most once every 24 hours.",
            UpdateSchedule::Weekly => "Check once every 7 days (recommended).",
            UpdateSchedule::Monthly => "Check once every 30 days.",
            UpdateSchedule::Never => "Disable automatic background update checks (manual checks still work).",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReleaseChannel {
    #[default]
    Stable,
    PreRelease,
}

pub fn default_vst_paths() -> Vec<String> {
    vec![
        r"C:\Program Files\Common Files\VST3".to_string(),
        r"C:\Program Files\VstPlugins".to_string(),
        r"C:\Program Files (x86)\Steinberg\VstPlugins".to_string(),
    ]
}

fn default_ui_zoom() -> f32 {
    1.0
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
    #[serde(default)]
    pub assigned_apps: Vec<String>,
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
    // ---- Settings UI v2: Startup/Tray, Presets/Zoom, Hotkeys, Metering, VST, Updates, License ----
    #[serde(default)]
    pub launch_on_startup: bool,
    #[serde(default)]
    pub startup_delay_secs: u32,
    #[serde(default = "default_true")]
    pub minimize_to_tray_on_close: bool,
    #[serde(default)]
    pub start_minimized_to_tray: bool,
    #[serde(default)]
    pub ui_preset: UiPreset,
    #[serde(default = "default_ui_zoom")]
    pub ui_zoom: f32,
    #[serde(default = "default_true")]
    pub enable_hotkeys: bool,
    #[serde(default = "default_true")]
    pub hardware_media_session: bool,
    #[serde(default = "default_hotkeys")]
    pub hotkeys: Vec<HotkeyBinding>,
    #[serde(default = "default_true")]
    pub show_top_telemetry_cards: bool,
    #[serde(default = "default_true")]
    pub show_signal_path_hint: bool,
    #[serde(default)]
    pub compact_strips: bool,
    #[serde(default = "default_true")]
    pub peak_hold_marker: bool,
    #[serde(default = "default_true")]
    pub remember_mixer_state: bool,
    #[serde(default = "default_vst_paths")]
    pub vst_search_paths: Vec<String>,
    #[serde(default)]
    pub vst_plugins: Vec<VstPluginEntry>,
    #[serde(default)]
    pub update_schedule: UpdateSchedule,
    #[serde(default)]
    pub release_channel: ReleaseChannel,
    #[serde(default)]
    pub last_update_check: Option<String>,
    #[serde(default)]
    pub latest_found_version: Option<String>,
    #[serde(default)]
    pub last_update_notes: String,
    #[serde(default)]
    pub license_accepted: bool,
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
                    assigned_apps: Vec::new(),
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
                    assigned_apps: Vec::new(),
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
                    assigned_apps: Vec::new(),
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
            skin: Skin::Obsidian,
            glass_opacity: 0.92,
            ambient_backdrop: false,
            last_dark_skin: Skin::Obsidian,
            dsp_migrated: true,
            launch_on_startup: false,
            startup_delay_secs: 0,
            minimize_to_tray_on_close: true,
            start_minimized_to_tray: false,
            ui_preset: UiPreset::DeepSlate,
            ui_zoom: default_ui_zoom(),
            enable_hotkeys: true,
            hardware_media_session: true,
            hotkeys: default_hotkeys(),
            show_top_telemetry_cards: true,
            show_signal_path_hint: true,
            compact_strips: false,
            peak_hold_marker: true,
            remember_mixer_state: true,
            vst_search_paths: default_vst_paths(),
            vst_plugins: Vec::new(),
            update_schedule: UpdateSchedule::Weekly,
            release_channel: ReleaseChannel::Stable,
            last_update_check: None,
            latest_found_version: None,
            last_update_notes: "Click \"Check for Updates Now\" to check GitHub Releases.".to_string(),
            license_accepted: false,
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
                let p = vec![
                    fx.comp_threshold_db,
                    fx.comp_ratio,
                    10.0,
                    80.0,
                    6.0,
                    fx.comp_makeup_db,
                    20.0,
                    20000.0,
                ];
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

    pub fn apply_ui_preset(&mut self, preset: UiPreset) {
        self.ui_preset = preset;
        match preset {
            UiPreset::DeepSlate => {
                self.skin = Skin::Obsidian;
                self.last_dark_skin = Skin::Obsidian;
                self.glass_opacity = 0.92;
                self.ambient_backdrop = false;
                self.compact_strips = false;
                self.show_top_telemetry_cards = true;
                self.show_signal_path_hint = true;
            }
            UiPreset::StudioGlass => {
                self.skin = Skin::StudioGlass;
                self.last_dark_skin = Skin::StudioGlass;
                self.glass_opacity = 0.86;
                self.ambient_backdrop = true;
                self.compact_strips = false;
                self.show_top_telemetry_cards = true;
                self.show_signal_path_hint = true;
            }
            UiPreset::MinimalOverlay => {
                self.skin = Skin::StudioGlass;
                self.last_dark_skin = Skin::StudioGlass;
                self.glass_opacity = 0.74;
                self.ambient_backdrop = false;
                self.compact_strips = true;
                self.show_top_telemetry_cards = false;
                self.show_signal_path_hint = false;
            }
            UiPreset::DaylightFrost => {
                self.skin = Skin::MidnightViolet;
                self.last_dark_skin = Skin::MidnightViolet;
                self.glass_opacity = 0.88;
                self.ambient_backdrop = false;
                self.compact_strips = false;
                self.show_top_telemetry_cards = true;
                self.show_signal_path_hint = true;
            }
            UiPreset::CompactStreamer => {
                self.skin = Skin::Obsidian;
                self.last_dark_skin = Skin::Obsidian;
                self.glass_opacity = 0.92;
                self.ambient_backdrop = false;
                self.compact_strips = true;
                self.show_top_telemetry_cards = true;
                self.show_signal_path_hint = true;
            }
            UiPreset::Custom => {}
        }
        self.dark_mode = self.skin.is_dark();
    }

    pub fn reset_settings_and_theme(&mut self) {
        let def = Self::default();
        self.launch_on_startup = def.launch_on_startup;
        self.startup_delay_secs = def.startup_delay_secs;
        self.minimize_to_tray_on_close = def.minimize_to_tray_on_close;
        self.start_minimized_to_tray = def.start_minimized_to_tray;
        self.ui_zoom = def.ui_zoom;
        self.enable_hotkeys = def.enable_hotkeys;
        self.hardware_media_session = def.hardware_media_session;
        self.hotkeys = default_hotkeys();
        self.show_top_telemetry_cards = def.show_top_telemetry_cards;
        self.show_signal_path_hint = def.show_signal_path_hint;
        self.compact_strips = def.compact_strips;
        self.peak_hold_marker = def.peak_hold_marker;
        self.remember_mixer_state = def.remember_mixer_state;
        self.show_peak_readout = def.show_peak_readout;
        self.show_source_badges = def.show_source_badges;
        self.show_active_glow = def.show_active_glow;
        self.confirm_delete = def.confirm_delete;
        self.reset_audio_settings();
        self.apply_ui_preset(UiPreset::DeepSlate);
    }

    pub fn clear_saved_mixer_routing(&mut self) {
        let def = Self::default();
        self.inputs = def.inputs;
        self.outputs = def.outputs;
        self.reset_layout();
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
    let mut p = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|home| {
                let mut h = PathBuf::from(home);
                h.push("AppData");
                h.push("Roaming");
                h
            })
        })?;
    p.push("WindowsAudioMixer");
    p.push("native-config.json");
    Some(p)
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
            if cfg.hotkeys.is_empty() {
                cfg.hotkeys = default_hotkeys();
            }
            cfg.ui_zoom = cfg.ui_zoom.clamp(0.75, 1.35);
            if !cfg.remember_mixer_state {
                cfg.clear_saved_mixer_routing();
            }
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
