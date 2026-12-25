use crate::audio::AudioEngine;
use crate::i18n::Strings;
use crate::model::{
    config_path, default_hotkeys, gain_to_db, load_config, save_config, AppConfig, HotkeyAction,
    Language, MeterDecay, ReleaseChannel, Skin, UiPreset, UpdateSchedule, VstFormat, VstPluginEntry,
};
use crate::ui_widgets::{
    blend, ios_toggle_switch, paint_glass_sheen, pill_action_button, purple_tab_pill, rgb,
    status_badge_pill, ThemeTokens,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2,
};
use std::path::Path;
use std::sync::mpsc;
use std::time::{SystemTime, UNIX_EPOCH};

const REPO_SLUG: &str = "HardGamerAron/windows-audio-mixer";
const REPO_RELEASES_URL: &str = "https://github.com/HardGamerAron/windows-audio-mixer/releases";
const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

const MIT_LICENSE_TEXT: &str = "\
MIT License

Copyright (c) 2026 Windows Audio Mixer Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.";

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSubTab {
    #[default]
    General,
    VstImport,
    UpdateChecker,
    License,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VstFilter {
    All,
    Vst3,
    Vst2,
}

pub struct UpdateCheckResult {
    pub latest_tag: Option<String>,
    pub notes: String,
    pub checked_at: String,
    pub update_available: bool,
    pub status_label: String,
}

#[derive(Default)]
pub struct SettingsOutcome {
    pub audio_dirty: bool,
    pub layout_dirty: bool,
    pub restart_needed: bool,
    pub apply_visuals: bool,
    pub minimize_to_tray_now: bool,
    pub copy_text: Option<String>,
}

pub struct SettingsUiState {
    pub sub_tab: SettingsSubTab,
    pub recording_hotkey: Option<HotkeyAction>,
    new_vst_path: String,
    vst_filter: VstFilter,
    vst_query: String,
    vst_scan_status: Option<String>,
    vst_pick_rx: Option<mpsc::Receiver<Vec<String>>>,
    update_rx: Option<mpsc::Receiver<UpdateCheckResult>>,
    pub checking_updates: bool,
    update_status_badge: String,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            sub_tab: SettingsSubTab::General,
            recording_hotkey: None,
            new_vst_path: r"C:\Program Files\Common Files\VST3".to_string(),
            vst_filter: VstFilter::All,
            vst_query: String::new(),
            vst_scan_status: None,
            vst_pick_rx: None,
            update_rx: None,
            checking_updates: false,
            update_status_badge: "Up to Date".to_string(),
        }
    }
}

impl SettingsUiState {
    pub fn poll_background_jobs(&mut self, cfg: &mut AppConfig, out: &mut SettingsOutcome) {
        if let Some(rx) = &self.vst_pick_rx {
            if let Ok(paths) = rx.try_recv() {
                let added = import_plugin_paths(cfg, &paths);
                self.vst_scan_status = Some(if added > 0 {
                    format!("Imported {added} plugin(s).")
                } else {
                    "No new plugins selected.".to_string()
                });
                self.vst_pick_rx = None;
                if added > 0 {
                    out.layout_dirty = true;
                }
            }
        }

        if let Some(rx) = &self.update_rx {
            if let Ok(res) = rx.try_recv() {
                cfg.last_update_check = Some(res.checked_at);
                if let Some(tag) = res.latest_tag {
                    cfg.latest_found_version = Some(tag);
                }
                cfg.last_update_notes = res.notes;
                self.update_status_badge = if res.update_available {
                    "Update Available".to_string()
                } else {
                    res.status_label
                };
                self.checking_updates = false;
                self.update_rx = None;
                out.layout_dirty = true;
            }
        }
    }

    pub fn trigger_update_check(&mut self, cfg: &AppConfig) {
        if self.checking_updates {
            return;
        }
        self.checking_updates = true;
        self.update_status_badge = "Checking...".to_string();
        let include_pre = cfg.release_channel == ReleaseChannel::PreRelease;
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let res = fetch_github_release(include_pre);
            let _ = tx.send(res);
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_settings_view(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    engine: &mut AudioEngine,
    dsp_ms: f32,
    total_hw_ms: f32,
    open_config_dir_fn: fn(),
    tr: &Strings,
    tokens: ThemeTokens,
) -> SettingsOutcome {
    let mut out = SettingsOutcome::default();
    state.poll_background_jobs(cfg, &mut out);

    // Handle dropped .vst3 / .dll files anywhere on the Settings view
    let dropped_paths: Vec<String> = ctx.input(|i| {
        i.raw.dropped_files
            .iter()
            .filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
            .collect()
    });
    if !dropped_paths.is_empty() {
        let added = import_plugin_paths(cfg, &dropped_paths);
        if added > 0 {
            state.vst_scan_status = Some(format!("Imported {added} dropped plugin(s)."));
            state.sub_tab = SettingsSubTab::VstImport;
            out.layout_dirty = true;
        }
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = (ui.available_width() - 10.0).max(320.0);

            // ---- Top 6-card telemetry strip ----
            if cfg.show_top_telemetry_cards {
                draw_telemetry_cards(ui, avail_w, cfg, engine, dsp_ms, total_hw_ms, tokens);
                ui.add_space(10.0);
            }

            // ---- 4 Settings sub-tab pills ----
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for (tab, label) in [
                    (SettingsSubTab::General, "General, UI/UX & Hotkeys"),
                    (SettingsSubTab::VstImport, "VST 2 / 3 Import"),
                    (SettingsSubTab::UpdateChecker, "Update Checker"),
                    (SettingsSubTab::License, "License Agreement"),
                ] {
                    if purple_tab_pill(ui, label, state.sub_tab == tab, 26.0, tokens).clicked() {
                        state.sub_tab = tab;
                    }
                }
            });
            ui.add_space(10.0);

            match state.sub_tab {
                SettingsSubTab::General => {
                    draw_general_subtab(
                        ui,
                        avail_w,
                        state,
                        cfg,
                        engine,
                        open_config_dir_fn,
                        tr,
                        tokens,
                        &mut out,
                    );
                }
                SettingsSubTab::VstImport => {
                    draw_vst_subtab(ui, avail_w, state, cfg, tokens, &mut out);
                }
                SettingsSubTab::UpdateChecker => {
                    draw_update_subtab(ui, avail_w, state, cfg, tokens, &mut out);
                }
                SettingsSubTab::License => {
                    draw_license_subtab(ui, avail_w, cfg, tokens, &mut out);
                }
            }
        });

    out
}

fn draw_telemetry_cards(
    ui: &mut egui::Ui,
    avail_w: f32,
    cfg: &AppConfig,
    engine: &mut AudioEngine,
    dsp_ms: f32,
    total_hw_ms: f32,
    tokens: ThemeTokens,
) {
    let gap = 8.0_f32;
    let cols = if avail_w >= 960.0 {
        6
    } else if avail_w >= 620.0 {
        3
    } else {
        2
    };
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor().max(130.0);

    let active_fx: usize = cfg
        .inputs
        .iter()
        .map(|ch| {
            if ch.use_fx {
                ch.dsp.iter().filter(|n| n.enabled).count()
            } else {
                0
            }
        })
        .sum::<usize>()
        + cfg
            .outputs
            .iter()
            .map(|b| b.dsp.iter().filter(|n| n.enabled).count())
            .sum::<usize>();
    let total_fx: usize = cfg.inputs.iter().map(|ch| ch.dsp.len()).sum::<usize>()
        + cfg.outputs.iter().map(|b| b.dsp.len()).sum::<usize>();

    let sr_khz = engine.active_sample_rate as f32 / 1000.0;
    let blk_ms = engine.nominal_buffer_ms();
    let peak = engine.meters.max_peak();
    let peak_txt = if peak > 0.0004 {
        format!("{:.1} dB", gain_to_db(peak))
    } else {
        "-∞ dB".to_string()
    };

    let mut draw_tile = |ui: &mut egui::Ui,
                         title: &str,
                         val: &str,
                         sub: Option<&str>,
                         dot: Option<Color32>,
                         clickable: bool|
     -> bool {
        let mut clicked = false;
        let frame_resp = egui::Frame::new()
            .fill(tokens.bg_card)
            .stroke(Stroke::new(
                1.0_f32,
                if dot.is_some() {
                    tokens.accent_purple.linear_multiply(0.55)
                } else {
                    tokens.border
                },
            ))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                let inner_w = (card_w - 24.0).max(96.0);
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.label(
                    RichText::new(title)
                        .size(9.0)
                        .strong()
                        .color(tokens.text_weak),
                );
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if let Some(d) = dot {
                        let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), egui::Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.2, d);
                    }
                    ui.label(
                        RichText::new(val)
                            .monospace()
                            .size(11.5)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    if let Some(s) = sub {
                        ui.label(
                            RichText::new(s)
                                .monospace()
                                .size(9.5)
                                .color(tokens.text_weak),
                        );
                    }
                });
            });
        paint_glass_sheen(ui.painter(), frame_resp.response.rect, 9, tokens);
        if clickable && frame_resp.response.interact(egui::Sense::click()).clicked() {
            clicked = true;
        }
        clicked
    };

    let items = [
        (
            "AUDIO ENGINE",
            if engine.running { "Running" } else { "Stopped" }.to_string(),
            None,
            Some(if engine.running {
                tokens.accent_purple
            } else {
                tokens.text_weak
            }),
            true,
        ),
        (
            "SAMPLE RATE / BLOCK",
            format!("{sr_khz:.1} kHz · {} smp", engine.active_buffer_size),
            None,
            None,
            false,
        ),
        (
            "ACTIVE I/O & FX",
            format!("{} in · {} out · {active_fx}/{total_fx} FX", cfg.inputs.len(), cfg.outputs.len()),
            None,
            None,
            false,
        ),
        ("FX DSP DELAY", format!("+{dsp_ms:.1} ms"), None, None, false),
        (
            "EST. TOTAL LATENCY",
            if engine.running {
                format!("{total_hw_ms:.1} ms")
            } else {
                "— ms".to_string()
            },
            Some(format!("({blk_ms:.1}ms blk)")),
            None,
            false,
        ),
        ("MASTER PEAK", peak_txt, None, None, false),
    ];

    for chunk in items.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (title, val, sub, dot, clickable) in chunk {
                if draw_tile(ui, title, val, sub.as_deref(), *dot, *clickable) {
                    if engine.running {
                        engine.stop();
                    } else {
                        engine.start(cfg);
                    }
                }
            }
        });
        if cols < 6 {
            ui.add_space(6.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_general_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    engine: &mut AudioEngine,
    open_config_dir_fn: fn(),
    tr: &Strings,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    let gap = 12.0_f32;
    let three_col = avail_w >= 960.0;
    let top_col_w = if three_col {
        ((avail_w - gap * 2.0) / 3.0).floor().max(260.0)
    } else {
        avail_w.min(720.0)
    };

    // ---- Row 1: Language | Startup & System Tray | UI / UX Presets & Zoom ----
    let draw_language_card = |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
        studio_card(
            ui,
            w,
            tr.language,
            "Choose the display language for the entire mixer, FX rack, and settings",
            Some(cfg.language.label()),
            tokens,
            |ui| {
                for lang in Language::ALL {
                    let active = cfg.language == lang;
                    let bg = if active {
                        blend(tokens.bg_inset, tokens.accent_purple, 0.22)
                    } else {
                        tokens.bg_inset
                    };
                    let border = if active {
                        tokens.accent_purple
                    } else {
                        tokens.border
                    };
                    let resp = egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(1.0_f32, border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            let rw = ui.available_width();
                            ui.set_width(rw);
                            ui.horizontal(|ui| {
                                // 2-letter code badge
                                let code_bg = if active {
                                    tokens.accent_purple
                                } else {
                                    blend(tokens.bg_card, tokens.text_weak, 0.14)
                                };
                                let (cr, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::hover());
                                ui.painter().rect_filled(cr, CornerRadius::same(6), code_bg);
                                ui.painter().text(
                                    cr.center(),
                                    egui::Align2::CENTER_CENTER,
                                    lang.code(),
                                    FontId::monospace(10.0),
                                    if active { Color32::WHITE } else { tokens.text_mid },
                                );
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        RichText::new(lang.label())
                                            .size(11.5)
                                            .strong()
                                            .color(tokens.text_strong),
                                    );
                                    let desc = match lang {
                                        Language::English => "Default English interface and DSP labels.",
                                        Language::French => "Interface complète en français et descriptions.",
                                        Language::Spanish => "Interfaz completa en español y ajustes DSP.",
                                        Language::Hungarian => "Teljes magyar nyelvű felület és effekt leírások.",
                                        Language::German => "Vollständige deutsche Oberfläche und Effekte.",
                                    };
                                    ui.label(RichText::new(desc).size(9.5).color(tokens.text_weak));
                                });
                                if active {
                                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                        status_badge_pill(ui, "Active", tokens.accent_purple, true, tokens);
                                    });
                                }
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        cfg.language = lang;
                        out.layout_dirty = true;
                    }
                    ui.add_space(5.0);
                }
            },
        );
    };

    let draw_startup_tray_card =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                "Startup & System Tray",
                "Launch behavior, startup delay, and corner × action",
                None,
                tokens,
                |ui| {
                    if switch_row(
                        ui,
                        "Launch on OS Startup",
                        "Automatically start when signing into Windows desktop.",
                        &mut cfg.launch_on_startup,
                        tokens,
                    ) {
                        sync_os_startup(cfg.launch_on_startup);
                        out.layout_dirty = true;
                    }
                    ui.add_space(8.0);

                    if switch_row(
                        ui,
                        "Auto-Start Audio Engine on Open",
                        "Automatically initialize audio capture and DSP routing when opening.",
                        &mut cfg.auto_start_engine,
                        tokens,
                    ) {
                        out.audio_dirty = true;
                    }
                    ui.add_space(8.0);

                    // Startup delay inset card
                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let iw = ui.available_width();
                            ui.set_width(iw);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Startup Delay")
                                        .size(11.0)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    let lbl = if cfg.startup_delay_secs == 0 {
                                        "0 s (Instant)".to_string()
                                    } else {
                                        format!("{} s", cfg.startup_delay_secs)
                                    };
                                    status_badge_pill(ui, &lbl, tokens.text_mid, false, tokens);
                                });
                            });
                            ui.add_space(4.0);
                            if ui
                                .add(
                                    egui::Slider::new(&mut cfg.startup_delay_secs, 0..=15)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                out.layout_dirty = true;
                            }
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new("Wait before auto-starting the audio engine so USB mics and audio interfaces finish initializing.")
                                    .size(9.5)
                                    .color(tokens.text_weak),
                            );
                        });
                    ui.add_space(8.0);

                    if switch_row(
                        ui,
                        "Minimize to Tray on Corner ×",
                        "Keep the mixer running in the compact tray dock when clicking × instead of quitting.",
                        &mut cfg.minimize_to_tray_on_close,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(8.0);

                    if switch_row(
                        ui,
                        "Start Minimized to Tray",
                        "Open directly into the compact tray dock on startup.",
                        &mut cfg.start_minimized_to_tray,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(10.0);

                    if ui.button("Minimize to Tray Now").clicked() {
                        out.minimize_to_tray_now = true;
                    }
                },
            );
        };

    let draw_presets_zoom_card =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                "UI / UX Presets & Zoom",
                "One-click visual profiles plus overall interface zoom (window scale)",
                Some(cfg.ui_preset.title()),
                tokens,
                |ui| {
                    for preset in UiPreset::SELECTABLE {
                        let active = cfg.ui_preset == preset;
                        let bg = if active {
                            blend(tokens.bg_inset, tokens.accent_purple, 0.22)
                        } else {
                            tokens.bg_inset
                        };
                        let border = if active {
                            tokens.accent_purple
                        } else {
                            tokens.border
                        };
                        let resp = egui::Frame::new()
                            .fill(bg)
                            .stroke(Stroke::new(1.0_f32, border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                let pw = ui.available_width();
                                ui.set_width(pw);
                                ui.horizontal(|ui| {
                                    let (dr, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), egui::Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.6, rgb(preset.dot_rgb()));
                                    ui.label(
                                        RichText::new(preset.title())
                                            .size(11.0)
                                            .strong()
                                            .color(tokens.text_strong),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(preset.tag())
                                                .monospace()
                                                .size(9.0)
                                                .color(tokens.text_weak),
                                        );
                                    });
                                });
                                ui.label(
                                    RichText::new(preset.desc())
                                        .size(9.5)
                                        .color(tokens.text_weak),
                                );
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            cfg.apply_ui_preset(preset);
                            out.apply_visuals = true;
                            out.layout_dirty = true;
                        }
                        ui.add_space(4.0);
                    }

                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let zw = ui.available_width();
                            ui.set_width(zw);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Zoom (Window Size)")
                                        .size(11.0)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("100%").clicked() {
                                        cfg.ui_zoom = 1.0;
                                        out.layout_dirty = true;
                                    }
                                    status_badge_pill(
                                        ui,
                                        &format!("{:.0}%", cfg.ui_zoom * 100.0),
                                        tokens.text_mid,
                                        false,
                                        tokens,
                                    );
                                });
                            });
                            ui.add_space(4.0);
                            let sl = ui.add(
                                egui::Slider::new(&mut cfg.ui_zoom, 0.75..=1.35)
                                    .step_by(0.05)
                                    .show_value(false),
                            );
                            if sl.double_clicked() {
                                cfg.ui_zoom = 1.0;
                                out.layout_dirty = true;
                            } else if sl.changed() {
                                out.layout_dirty = true;
                            }
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new("Scale controls, faders, text, and floating windows from 75% to 135%. Double-click slider to reset.")
                                    .size(9.5)
                                    .color(tokens.text_weak),
                            );
                        });
                },
            );
        };

    if three_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(top_col_w);
                ui.set_max_width(top_col_w);
                draw_language_card(ui, top_col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(top_col_w);
                ui.set_max_width(top_col_w);
                draw_startup_tray_card(ui, top_col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(top_col_w);
                ui.set_max_width(top_col_w);
                draw_presets_zoom_card(ui, top_col_w, cfg, out);
            });
        });
    } else {
        draw_language_card(ui, top_col_w, cfg, out);
        ui.add_space(10.0);
        draw_startup_tray_card(ui, top_col_w, cfg, out);
        ui.add_space(10.0);
        draw_presets_zoom_card(ui, top_col_w, cfg, out);
    }

    ui.add_space(12.0);

    // ---- Row 2: Full-width Hotkeys & Media Keys card ----
    draw_hotkeys_card(ui, avail_w, state, cfg, tokens, out);

    ui.add_space(12.0);

    // ---- Row 3: Bottom Grid (Interface & Metering | Controls & Maintenance | Audio Engine & GPU) ----
    let bot_w = if three_col {
        ((avail_w - gap * 2.0) / 3.0).floor().max(260.0)
    } else {
        avail_w.min(720.0)
    };

    let draw_interface_metering =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                "Interface & Metering",
                "Fine-tune layout elements and peak indicators",
                None,
                tokens,
                |ui| {
                    if switch_row(
                        ui,
                        "Show Top Telemetry Cards",
                        "Display sample rate, active FX count, DSP delay, latency, and master peak cards.",
                        &mut cfg.show_top_telemetry_cards,
                        tokens,
                    ) {
                        cfg.ui_preset = UiPreset::Custom;
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        "Show Signal Path Hint",
                        "Show the live routing summary in the top bar.",
                        &mut cfg.show_signal_path_hint,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        "Compact Channel Strips",
                        "Narrow input and output cards so more sources fit side-by-side without scrolling.",
                        &mut cfg.compact_strips,
                        tokens,
                    ) {
                        cfg.ui_preset = UiPreset::Custom;
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        "Meter Peak-Hold Marker",
                        "Draw a decaying high-water mark line on dB meter bars.",
                        &mut cfg.peak_hold_marker,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        "Remember Mixer Routing & FX",
                        "Save inputs, fader levels, DSP chains, and output buses across reloads.",
                        &mut cfg.remember_mixer_state,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(8.0);
                    if ui
                        .checkbox(&mut cfg.show_peak_readout, tr.show_peak_readout)
                        .changed()
                    {
                        out.layout_dirty = true;
                    }
                    if ui
                        .checkbox(&mut cfg.show_source_badges, tr.show_source_badges)
                        .changed()
                    {
                        out.layout_dirty = true;
                    }
                    if ui
                        .checkbox(&mut cfg.show_active_glow, tr.show_active_glow)
                        .changed()
                    {
                        out.layout_dirty = true;
                    }
                    if ui
                        .checkbox(&mut cfg.confirm_delete, tr.confirm_delete)
                        .changed()
                    {
                        out.layout_dirty = true;
                    }
                },
            );
        };

    let draw_controls_maint =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                "Controls & Maintenance",
                "Quick interactions and saved state management",
                None,
                tokens,
                |ui| {
                    for (k, v) in [
                        ("Scroll Wheel", "Adjust any slider, fader, or EQ band Q vertically"),
                        ("Double-Click", "Reset any slider, fader, or EQ gain back to 0 dB / default"),
                        ("Copy / Paste", "Duplicate or reorder DSP FX chains inside the FX rack"),
                        ("Window Edges", "Drag any side or corner of the mixer window to resize"),
                    ] {
                        egui::Frame::new()
                            .fill(tokens.bg_inset)
                            .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(9, 6))
                            .show(ui, |ui| {
                                let rw = ui.available_width();
                                ui.set_width(rw);
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(102.0, 18.0),
                                        egui::Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(k)
                                                    .monospace()
                                                    .size(9.8)
                                                    .strong()
                                                    .color(tokens.text_mid),
                                            );
                                        },
                                    );
                                    ui.label(
                                        RichText::new(v).size(9.8).color(tokens.text_weak),
                                    );
                                });
                            });
                        ui.add_space(4.0);
                    }

                    ui.add_space(4.0);
                    if let Some(p) = config_path() {
                        ui.label(
                            RichText::new(format!("{}: {}", tr.config_file, p.display()))
                                .monospace()
                                .size(9.3)
                                .color(tokens.text_weak),
                        );
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        if ui.button("Reset Settings & Theme").clicked() {
                            cfg.reset_settings_and_theme();
                            out.apply_visuals = true;
                            out.restart_needed = true;
                        }
                        if ui.button("Clear Saved Mixer Setup").clicked() {
                            cfg.clear_saved_mixer_routing();
                            out.restart_needed = true;
                        }
                        if ui.button(tr.reset_columns).clicked() {
                            cfg.reset_layout();
                            out.layout_dirty = true;
                        }
                        if ui.button(tr.save_now).clicked() {
                            save_config(cfg);
                        }
                        if ui.button(tr.reload_disk).clicked() {
                            *cfg = load_config();
                            cfg.dark_mode = cfg.skin.is_dark();
                            out.apply_visuals = true;
                            out.restart_needed = true;
                        }
                        if ui.button(tr.open_config_dir).clicked() {
                            open_config_dir_fn();
                        }
                    });
                },
            );
        };

    let draw_engine_gpu = |ui: &mut egui::Ui,
                           w: f32,
                           cfg: &mut AppConfig,
                           engine: &mut AudioEngine,
                           out: &mut SettingsOutcome| {
        let peak_now = engine.meters.max_peak();
        let is_sleeping = cfg.smart_idle && peak_now <= 0.0004;
        let badge_txt = if is_sleeping {
            tr.gpu_sleeping.to_string()
        } else {
            format!("{} · {} FPS", tr.gpu_live, cfg.effective_meter_fps())
        };
        studio_card(
            ui,
            w,
            tr.card_audio,
            "Sample rate, buffer size, skin glass & GPU idle tuning",
            Some(&badge_txt),
            tokens,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr.sample_rate).color(tokens.text_mid));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let cur_sr = match cfg.sample_rate {
                            0 => tr.sys_default.to_string(),
                            r => format!("{:.1} kHz", r as f32 / 1000.0),
                        };
                        egui::ComboBox::from_id_salt("cfg_sample_rate")
                            .width(136.0)
                            .selected_text(cur_sr)
                            .show_ui(ui, |ui| {
                                for (val, lbl) in [
                                    (0u32, tr.sys_default),
                                    (44_100, "44.1 kHz"),
                                    (48_000, "48.0 kHz"),
                                    (96_000, "96.0 kHz"),
                                ] {
                                    if ui.selectable_value(&mut cfg.sample_rate, val, lbl).changed() {
                                        out.restart_needed = true;
                                    }
                                }
                            });
                    });
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr.buffer_size).color(tokens.text_mid));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let cur_buf = match cfg.buffer_size {
                            0 => tr.sys_default.to_string(),
                            b => format!("{b} smp"),
                        };
                        egui::ComboBox::from_id_salt("cfg_buffer_size")
                            .width(136.0)
                            .selected_text(cur_buf)
                            .show_ui(ui, |ui| {
                                for (val, lbl) in [
                                    (0u32, tr.sys_default),
                                    (128, "128 samples"),
                                    (256, "256 samples"),
                                    (512, "512 samples"),
                                    (1024, "1024 samples"),
                                ] {
                                    if ui.selectable_value(&mut cfg.buffer_size, val, lbl).changed() {
                                        out.restart_needed = true;
                                    }
                                }
                            });
                    });
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr.meter_decay).color(tokens.text_mid));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_meter_decay")
                            .width(136.0)
                            .selected_text(tr.decay_label(cfg.meter_decay))
                            .show_ui(ui, |ui| {
                                for d in MeterDecay::ALL {
                                    if ui
                                        .selectable_value(&mut cfg.meter_decay, d, tr.decay_label(d))
                                        .changed()
                                    {
                                        out.audio_dirty = true;
                                    }
                                }
                            });
                    });
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr.meter_fps).color(tokens.text_mid));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_meter_fps")
                            .width(136.0)
                            .selected_text(format!("{} fps", cfg.meter_fps))
                            .show_ui(ui, |ui| {
                                for fps in [15u32, 20, 24, 30, 60] {
                                    if ui
                                        .selectable_value(&mut cfg.meter_fps, fps, format!("{fps} fps"))
                                        .changed()
                                    {
                                        out.layout_dirty = true;
                                    }
                                }
                            });
                    });
                });
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr.skin).color(tokens.text_mid));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_skin")
                            .width(136.0)
                            .selected_text(tr.skin_label(cfg.skin))
                            .show_ui(ui, |ui| {
                                for s in Skin::ALL {
                                    if ui.selectable_value(&mut cfg.skin, s, tr.skin_label(s)).changed() {
                                        if s.is_dark() {
                                            cfg.last_dark_skin = s;
                                        }
                                        cfg.dark_mode = s.is_dark();
                                        cfg.ui_preset = UiPreset::Custom;
                                        out.apply_visuals = true;
                                        out.layout_dirty = true;
                                    }
                                }
                            });
                    });
                });

                ui.add_space(6.0);
                if ui.checkbox(&mut cfg.limiter_enabled, tr.limiter_enabled).changed() {
                    out.audio_dirty = true;
                }
                if ui.checkbox(&mut cfg.smart_idle, tr.smart_idle).changed() {
                    out.layout_dirty = true;
                }
                if ui.checkbox(&mut cfg.low_gpu_mode, tr.low_gpu_mode).changed() {
                    out.layout_dirty = true;
                }
                if cfg.skin.is_glass() {
                    if ui.checkbox(&mut cfg.ambient_backdrop, tr.ambient_backdrop).changed() {
                        cfg.ui_preset = UiPreset::Custom;
                        out.layout_dirty = true;
                    }
                    if ui
                        .add(
                            egui::Slider::new(&mut cfg.glass_opacity, 0.55..=1.0)
                                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                                .text(tr.glass_opacity),
                        )
                        .changed()
                    {
                        cfg.ui_preset = UiPreset::Custom;
                        out.apply_visuals = true;
                        out.layout_dirty = true;
                    }
                }
                ui.add_space(4.0);
                if ui
                    .add(
                        egui::Slider::new(&mut cfg.input_strip_width, 142.0..=280.0)
                            .max_decimals(0)
                            .text(tr.default_in_width),
                    )
                    .changed()
                {
                    out.layout_dirty = true;
                }
                if ui
                    .add(
                        egui::Slider::new(&mut cfg.out_strip_width, 96.0..=180.0)
                            .max_decimals(0)
                            .text(tr.default_out_width),
                    )
                    .changed()
                {
                    out.layout_dirty = true;
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr.refresh_devices).clicked() {
                        engine.refresh_devices();
                    }
                    if ui.button(tr.restart_engine).clicked() {
                        engine.start(cfg);
                    }
                });
            },
        );
    };

    if three_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(bot_w);
                ui.set_max_width(bot_w);
                draw_interface_metering(ui, bot_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(bot_w);
                ui.set_max_width(bot_w);
                draw_controls_maint(ui, bot_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(bot_w);
                ui.set_max_width(bot_w);
                draw_engine_gpu(ui, bot_w, cfg, engine, out);
            });
        });
    } else {
        draw_interface_metering(ui, bot_w, cfg, out);
        ui.add_space(10.0);
        draw_controls_maint(ui, bot_w, cfg, out);
        ui.add_space(10.0);
        draw_engine_gpu(ui, bot_w, cfg, engine, out);
    }
}

fn draw_hotkeys_card(
    ui: &mut egui::Ui,
    avail_w: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    // Capture recorded shortcut key combination if currently recording
    if let Some(target_action) = state.recording_hotkey {
        let captured: Option<Option<String>> = ui.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                return Some(None);
            }
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    let mut parts: Vec<String> = Vec::new();
                    if modifiers.ctrl || modifiers.command {
                        parts.push("Ctrl".to_string());
                    }
                    if modifiers.alt {
                        parts.push("Alt".to_string());
                    }
                    if modifiers.shift {
                        parts.push("Shift".to_string());
                    }
                    parts.push(format!("{key:?}"));
                    return Some(Some(parts.join("+")));
                }
            }
            None
        });
        if let Some(maybe_combo) = captured {
            if let Some(combo) = maybe_combo {
                if let Some(b) = cfg.hotkeys.iter_mut().find(|b| b.action == target_action) {
                    b.shortcut = combo;
                    b.media_key = None;
                }
                out.layout_dirty = true;
            }
            state.recording_hotkey = None;
        }
    }

    studio_card(
        ui,
        avail_w,
        "Hotkeys & Media Keys",
        "Bind keyboard shortcuts or hardware media keys (Play/Pause, Stop, Volume Mute/Up/Down)",
        None,
        tokens,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                let half_w = ((avail_w - 48.0) * 0.5).max(240.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(half_w, 36.0),
                    egui::Layout::left_to_right(Align::Center),
                    |ui| {
                        if switch_row(
                            ui,
                            "Enable Hotkeys",
                            "Listen for keyboard shortcuts and media keys across tabs and tray mode.",
                            &mut cfg.enable_hotkeys,
                            tokens,
                        ) {
                            out.layout_dirty = true;
                        }
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(half_w, 36.0),
                    egui::Layout::left_to_right(Align::Center),
                    |ui| {
                        if switch_row(
                            ui,
                            "Hardware Media Session API",
                            "Sync Play/Pause/Stop transport keys when audio engine is running.",
                            &mut cfg.hardware_media_session,
                            tokens,
                        ) {
                            out.layout_dirty = true;
                        }
                    },
                );
            });

            ui.add_space(8.0);
            for b in &mut cfg.hotkeys {
                let is_rec = state.recording_hotkey == Some(b.action);
                egui::Frame::new()
                    .fill(tokens.bg_inset)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_rec {
                            tokens.accent_purple
                        } else {
                            tokens.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        let rw = ui.available_width();
                        ui.set_width(rw);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    RichText::new(b.action.title())
                                        .size(11.0)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.label(
                                    RichText::new(b.action.subtitle())
                                        .size(9.5)
                                        .color(tokens.text_weak),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if ui.small_button("×").clicked() {
                                    b.shortcut.clear();
                                    b.media_key = None;
                                    out.layout_dirty = true;
                                }

                                let media_cur = b
                                    .media_key
                                    .as_deref()
                                    .unwrap_or("Media Key...")
                                    .to_string();
                                egui::ComboBox::from_id_salt(("hk_media", b.action as u8))
                                    .width(106.0)
                                    .selected_text(media_cur)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(b.media_key.is_none(), "None")
                                            .clicked()
                                        {
                                            b.media_key = None;
                                            out.layout_dirty = true;
                                        }
                                        for mk in [
                                            "Volume Mute",
                                            "Volume Up",
                                            "Volume Down",
                                            "Play / Pause",
                                            "Stop",
                                        ] {
                                            let selected =
                                                b.media_key.as_deref() == Some(mk);
                                            if ui.selectable_label(selected, mk).clicked() {
                                                b.media_key = Some(mk.to_string());
                                                b.shortcut.clear();
                                                out.layout_dirty = true;
                                            }
                                        }
                                    });

                                let rec_lbl = if is_rec { "Cancel" } else { "Record" };
                                if ui.button(rec_lbl).clicked() {
                                    state.recording_hotkey = if is_rec {
                                        None
                                    } else {
                                        Some(b.action)
                                    };
                                }

                                let badge_txt = if is_rec {
                                    "Press keys... (Esc)".to_string()
                                } else if let Some(mk) = &b.media_key {
                                    format!("MEDIA  {mk}")
                                } else if !b.shortcut.is_empty() {
                                    b.shortcut.clone()
                                } else {
                                    "Unbound".to_string()
                                };
                                status_badge_pill(
                                    ui,
                                    &badge_txt,
                                    if is_rec || b.media_key.is_some() {
                                        tokens.accent_purple
                                    } else {
                                        tokens.text_mid
                                    },
                                    is_rec,
                                    tokens,
                                );
                            });
                        });
                    });
                ui.add_space(5.0);
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Tip: Click Record and press any key combo (Esc cancels), or pick a media key directly.")
                        .size(9.5)
                        .color(tokens.text_weak),
                );
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Reset Default Hotkeys").clicked() {
                        cfg.hotkeys = default_hotkeys();
                        state.recording_hotkey = None;
                        out.layout_dirty = true;
                    }
                });
            });
        },
    );
}

fn draw_vst_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    // Info banner
    egui::Frame::new()
        .fill(tokens.bg_card)
        .stroke(Stroke::new(1.0_f32, tokens.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            let bw = (avail_w - 24.0).max(260.0);
            ui.set_width(bw);
            ui.set_max_width(bw);
            ui.label(
                RichText::new("Import VST2 (.dll) and VST3 (.vst3) plugins into your library, or scan local Windows plugin directories automatically.")
                    .size(10.5)
                    .color(tokens.text_mid),
            );
        });
    ui.add_space(10.0);

    let two_col = avail_w >= 860.0;
    let col_w = if two_col {
        ((avail_w - 12.0) * 0.5).floor().max(320.0)
    } else {
        avail_w.min(720.0)
    };

    let draw_import_left =
        |ui: &mut egui::Ui, w: f32, state: &mut SettingsUiState, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                "Import VST2 / VST3 Plugins",
                "Pick plugin files, scan your configured VST directories, or drag-and-drop below",
                None,
                tokens,
                |ui| {
                    // Dropzone box
                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(14, 18))
                        .show(ui, |ui| {
                            let dw = ui.available_width();
                            ui.set_width(dw);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Drop .vst3 or .dll files here")
                                        .size(11.5)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new("Supports VST3 bundles/files and VST2 DLLs")
                                        .size(9.5)
                                        .color(tokens.text_weak),
                                );
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    let avail = ui.available_width();
                                    ui.add_space(((avail - 246.0) * 0.5).max(0.0));
                                    if pill_action_button(
                                        ui,
                                        "Import Plugin File(s)",
                                        124.0,
                                        25.0,
                                        true,
                                        tokens.accent_purple,
                                        Color32::WHITE,
                                        tokens,
                                    )
                                    .clicked()
                                        && state.vst_pick_rx.is_none()
                                    {
                                        let (tx, rx) = mpsc::channel();
                                        state.vst_pick_rx = Some(rx);
                                        std::thread::spawn(move || {
                                            let picked = pick_vst_files_native();
                                            let _ = tx.send(picked);
                                        });
                                    }
                                    if ui.button("Scan Local Folder...").clicked() {
                                        let added = scan_configured_vst_paths(cfg);
                                        state.vst_scan_status = Some(if added > 0 {
                                            format!("Found and added {added} plugin(s).")
                                        } else {
                                            "Scan complete: no new .vst3/.dll plugins found in configured folders.".to_string()
                                        });
                                        if added > 0 {
                                            out.layout_dirty = true;
                                        }
                                    }
                                });
                                if let Some(msg) = &state.vst_scan_status {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(msg)
                                            .size(9.5)
                                            .color(tokens.accent_mint),
                                    );
                                }
                            });
                        });

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Configured VST2 / VST3 Search Paths")
                            .size(11.0)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    ui.label(
                        RichText::new("Standard Windows plugin directories stored with your profile")
                            .size(9.5)
                            .color(tokens.text_weak),
                    );
                    ui.add_space(6.0);

                    let mut remove_path_idx: Option<usize> = None;
                    for (idx, p) in cfg.vst_search_paths.iter().enumerate() {
                        egui::Frame::new()
                            .fill(tokens.bg_inset)
                            .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                let pw = ui.available_width();
                                ui.set_width(pw);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(p)
                                            .monospace()
                                            .size(10.0)
                                            .color(tokens.text_mid),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("×").clicked() {
                                            remove_path_idx = Some(idx);
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                    if let Some(idx) = remove_path_idx {
                        cfg.vst_search_paths.remove(idx);
                        out.layout_dirty = true;
                    }

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let edit_w = (ui.available_width() - 78.0).max(120.0);
                        ui.add_sized(
                            [edit_w, 24.0],
                            egui::TextEdit::singleline(&mut state.new_vst_path)
                                .hint_text(r"C:\Program Files\Common Files\VST3"),
                        );
                        if ui.button("Add Path").clicked() {
                            let clean = state.new_vst_path.trim().to_string();
                            if !clean.is_empty() && !cfg.vst_search_paths.iter().any(|x| x == &clean) {
                                cfg.vst_search_paths.push(clean);
                                out.layout_dirty = true;
                            }
                        }
                    });
                },
            );
        };

    let draw_library_right =
        |ui: &mut egui::Ui, w: f32, state: &mut SettingsUiState, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            let vst3_cnt = cfg
                .vst_plugins
                .iter()
                .filter(|p| p.format == VstFormat::Vst3)
                .count();
            let vst2_cnt = cfg
                .vst_plugins
                .iter()
                .filter(|p| p.format == VstFormat::Vst2)
                .count();
            let header_title = format!("Plugin Library ({})", cfg.vst_plugins.len());
            let badge_txt = format!("VST3: {vst3_cnt}  ·  VST2: {vst2_cnt}");

            studio_card(
                ui,
                w,
                &header_title,
                "Enable, filter, or manage imported VST2 and VST3 plugins",
                Some(&badge_txt),
                tokens,
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (f, lbl) in [
                            (VstFilter::All, "ALL"),
                            (VstFilter::Vst3, "VST3"),
                            (VstFilter::Vst2, "VST2"),
                        ] {
                            if purple_tab_pill(ui, lbl, state.vst_filter == f, 23.0, tokens)
                                .clicked()
                            {
                                state.vst_filter = f;
                            }
                        }
                        let search_w = ui.available_width().max(100.0);
                        ui.add_sized(
                            [search_w, 23.0],
                            egui::TextEdit::singleline(&mut state.vst_query)
                                .hint_text("Filter imported plugins..."),
                        );
                    });

                    ui.add_space(8.0);
                    let q = state.vst_query.trim().to_lowercase();
                    let matches: Vec<usize> = cfg
                        .vst_plugins
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| {
                            let fmt_ok = match state.vst_filter {
                                VstFilter::All => true,
                                VstFilter::Vst3 => p.format == VstFormat::Vst3,
                                VstFilter::Vst2 => p.format == VstFormat::Vst2,
                            };
                            let q_ok = q.is_empty()
                                || p.name.to_lowercase().contains(&q)
                                || p.path.to_lowercase().contains(&q);
                            fmt_ok && q_ok
                        })
                        .map(|(i, _)| i)
                        .collect();

                    if matches.is_empty() {
                        egui::Frame::new()
                            .fill(tokens.bg_inset)
                            .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(12, 20))
                            .show(ui, |ui| {
                                let ew = ui.available_width();
                                ui.set_width(ew);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("No plugins imported yet. Use \"Import Plugin File(s)\" or \"Scan Local Folder...\" on the left.")
                                            .size(10.0)
                                            .color(tokens.text_weak),
                                    );
                                });
                            });
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        egui::ScrollArea::vertical()
                            .max_height(310.0)
                            .show(ui, |ui| {
                                for idx in matches {
                                    let p = &mut cfg.vst_plugins[idx];
                                    let row_id = p.id.clone();
                                    ui.push_id(row_id, |ui| {
                                        egui::Frame::new()
                                            .fill(tokens.bg_inset)
                                            .stroke(Stroke::new(1.0_f32, tokens.border))
                                            .corner_radius(CornerRadius::same(7))
                                            .inner_margin(Margin::symmetric(10, 7))
                                            .show(ui, |ui| {
                                                let rw = ui.available_width();
                                                ui.set_width(rw);
                                                ui.horizontal(|ui| {
                                                    status_badge_pill(
                                                        ui,
                                                        p.format.label(),
                                                        tokens.accent_purple,
                                                        true,
                                                        tokens,
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 1.0;
                                                        ui.label(
                                                            RichText::new(&p.name)
                                                                .size(10.8)
                                                                .strong()
                                                                .color(tokens.text_strong),
                                                        );
                                                        ui.label(
                                                            RichText::new(&p.path)
                                                                .monospace()
                                                                .size(8.8)
                                                                .color(tokens.text_weak),
                                                        );
                                                    });
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            if ui.small_button("×").clicked() {
                                                                remove_idx = Some(idx);
                                                            }
                                                            if ios_toggle_switch(ui, &mut p.enabled, tokens)
                                                                .changed()
                                                            {
                                                                out.layout_dirty = true;
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                    });
                                    ui.add_space(4.0);
                                }
                            });
                        if let Some(idx) = remove_idx {
                            cfg.vst_plugins.remove(idx);
                            out.layout_dirty = true;
                        }
                    }
                },
            );
        };

    if two_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_import_left(ui, col_w, state, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_library_right(ui, col_w, state, cfg, out);
            });
        });
    } else {
        draw_import_left(ui, col_w, state, cfg, out);
        ui.add_space(10.0);
        draw_library_right(ui, col_w, state, cfg, out);
    }
}

fn draw_update_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    let two_col = avail_w >= 860.0;
    let col_w = if two_col {
        ((avail_w - 12.0) * 0.5).floor().max(320.0)
    } else {
        avail_w.min(720.0)
    };

    let draw_schedule_left =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                "Automatic Update Schedule",
                "Choose how often Windows Audio Mixer checks for new releases",
                None,
                tokens,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        let tile_w = ((w - 28.0 - 12.0) / 3.0).clamp(118.0, 180.0);
                        for sched in UpdateSchedule::ALL {
                            let active = cfg.update_schedule == sched;
                            let bg = if active {
                                blend(tokens.bg_inset, tokens.accent_purple, 0.22)
                            } else {
                                tokens.bg_inset
                            };
                            let border = if active {
                                tokens.accent_purple
                            } else {
                                tokens.border
                            };
                            let resp = egui::Frame::new()
                                .fill(bg)
                                .stroke(Stroke::new(1.0_f32, border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(9))
                                .show(ui, |ui| {
                                    ui.set_width(tile_w - 18.0);
                                    ui.set_min_height(62.0);
                                    ui.horizontal(|ui| {
                                        let (rr, _) = ui.allocate_exact_size(
                                            Vec2::new(10.0, 14.0),
                                            egui::Sense::hover(),
                                        );
                                        if active {
                                            ui.painter().circle_filled(
                                                rr.center(),
                                                3.6,
                                                tokens.accent_purple,
                                            );
                                        } else {
                                            ui.painter().circle_stroke(
                                                rr.center(),
                                                3.6,
                                                Stroke::new(1.0_f32, tokens.text_weak),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(sched.label())
                                                .size(10.5)
                                                .strong()
                                                .color(tokens.text_strong),
                                        );
                                    });
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(sched.desc())
                                            .size(9.0)
                                            .color(tokens.text_weak),
                                    );
                                })
                                .response
                                .interact(egui::Sense::click());
                            if resp.clicked() {
                                cfg.update_schedule = sched;
                                out.layout_dirty = true;
                            }
                        }
                    });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new("Release Channel")
                                    .size(11.0)
                                    .strong()
                                    .color(tokens.text_strong),
                            );
                            ui.label(
                                RichText::new("Choose stable releases or include pre-release test builds.")
                                    .size(9.5)
                                    .color(tokens.text_weak),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if purple_tab_pill(
                                ui,
                                "PRE-RELEASE",
                                cfg.release_channel == ReleaseChannel::PreRelease,
                                23.0,
                                tokens,
                            )
                            .clicked()
                            {
                                cfg.release_channel = ReleaseChannel::PreRelease;
                                out.layout_dirty = true;
                            }
                            if purple_tab_pill(
                                ui,
                                "STABLE",
                                cfg.release_channel == ReleaseChannel::Stable,
                                23.0,
                                tokens,
                            )
                            .clicked()
                            {
                                cfg.release_channel = ReleaseChannel::Stable;
                                out.layout_dirty = true;
                            }
                        });
                    });
                },
            );
        };

    let draw_checker_right = |ui: &mut egui::Ui,
                              w: f32,
                              state: &mut SettingsUiState,
                              cfg: &mut AppConfig,
                              out: &mut SettingsOutcome| {
        let status_badge = state.update_status_badge.clone();
        studio_card(
            ui,
            w,
            "Update Checker",
            &format!("Repository: {REPO_SLUG}"),
            Some(status_badge.as_str()),
            tokens,
            |ui| {
                let tile_w = ((w - 28.0 - 8.0) * 0.5).max(120.0);
                let latest = cfg
                    .latest_found_version
                    .as_deref()
                    .unwrap_or(APP_VERSION);
                let last_chk = cfg.last_update_check.as_deref().unwrap_or("Never");
                let next_sched = match cfg.update_schedule {
                    UpdateSchedule::Startup => "Next Launch",
                    UpdateSchedule::Daily => "In 24 hours",
                    UpdateSchedule::Weekly => "In 7 days",
                    UpdateSchedule::Monthly => "In 30 days",
                    UpdateSchedule::Never => "Manual only",
                };

                let metric_tile = |ui: &mut egui::Ui, lbl: &str, val: &str| {
                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(tile_w - 20.0);
                            ui.label(
                                RichText::new(lbl)
                                    .size(9.0)
                                    .strong()
                                    .color(tokens.text_weak),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(val)
                                    .monospace()
                                    .size(10.5)
                                    .strong()
                                    .color(tokens.text_strong),
                            );
                        });
                };

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    metric_tile(ui, "INSTALLED VERSION", APP_VERSION);
                    metric_tile(ui, "LATEST FOUND", latest);
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    metric_tile(ui, "LAST CHECKED", last_chk);
                    metric_tile(ui, "NEXT SCHEDULED", next_sched);
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    let btn_lbl = if state.checking_updates {
                        "Checking..."
                    } else {
                        "Check for Updates Now"
                    };
                    if pill_action_button(
                        ui,
                        btn_lbl,
                        148.0,
                        25.0,
                        true,
                        tokens.accent_purple,
                        Color32::WHITE,
                        tokens,
                    )
                    .clicked()
                    {
                        state.trigger_update_check(cfg);
                    }
                    if ui.button("Clear Check History").clicked() {
                        cfg.last_update_check = None;
                        cfg.latest_found_version = None;
                        cfg.last_update_notes =
                            "Check history cleared. Click \"Check for Updates Now\" to check again."
                                .to_string();
                        state.update_status_badge = "Up to Date".to_string();
                        out.layout_dirty = true;
                    }
                    if ui.button("View Releases").clicked() {
                        open_external_url(REPO_RELEASES_URL);
                    }
                });

                ui.add_space(10.0);
                egui::Frame::new()
                    .fill(tokens.bg_inset)
                    .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        let rw = ui.available_width();
                        ui.set_width(rw);
                        ui.label(
                            RichText::new("RELEASE NOTES & DETAILS")
                                .size(9.0)
                                .strong()
                                .color(tokens.text_weak),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(&cfg.last_update_notes)
                                .size(10.0)
                                .color(tokens.text_mid),
                        );
                    });
            },
        );
    };

    if two_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_schedule_left(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_checker_right(ui, col_w, state, cfg, out);
            });
        });
    } else {
        draw_schedule_left(ui, col_w, cfg, out);
        ui.add_space(10.0);
        draw_checker_right(ui, col_w, state, cfg, out);
    }
}

fn draw_license_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    cfg: &mut AppConfig,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    let inner_w = (avail_w - 28.0).max(260.0);
    let frame_resp = egui::Frame::new()
        .fill(tokens.bg_card)
        .stroke(Stroke::new(1.0_f32, tokens.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new("End-User Software License Agreement (MIT)")
                            .size(13.0)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    ui.label(
                        RichText::new(format!("Windows Audio Mixer {APP_VERSION} · Source repository: {REPO_SLUG}"))
                            .size(9.5)
                            .color(tokens.text_weak),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui.button("Copy License Text").clicked() {
                        out.copy_text = Some(MIT_LICENSE_TEXT.to_string());
                    }
                    status_badge_pill(ui, "MIT License", tokens.accent_purple, false, tokens);
                });
            });

            ui.add_space(10.0);
            egui::Frame::new()
                .fill(tokens.bg_inset)
                .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .max_height(210.0)
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(MIT_LICENSE_TEXT)
                                    .monospace()
                                    .size(10.2)
                                    .color(tokens.text_mid),
                            );
                        });
                });

            ui.add_space(10.0);
            let third_w = ((inner_w - 16.0) / 3.0).max(160.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (title, body) in [
                    (
                        "PERMISSIONS",
                        "Commercial use, modification, distribution, and private use are permitted.",
                    ),
                    (
                        "CONDITIONS",
                        "Include the original copyright notice and MIT permission notice in copies.",
                    ),
                    (
                        "LIMITATIONS",
                        "Provided \"as is\", without warranty or liability for audio/hardware issues.",
                    ),
                ] {
                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(third_w - 20.0);
                            ui.label(
                                RichText::new(title)
                                    .size(9.0)
                                    .strong()
                                    .color(tokens.text_weak),
                            );
                            ui.add_space(2.0);
                            ui.label(RichText::new(body).size(9.5).color(tokens.text_mid));
                        });
                }
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(
                        RichText::new("Acknowledge & Accept License Terms")
                            .size(11.0)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    ui.label(
                        RichText::new("Confirm you have read and agree to the MIT software license terms above.")
                            .size(9.5)
                            .color(tokens.text_weak),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if cfg.license_accepted {
                        status_badge_pill(ui, "Accepted ✓", tokens.accent_mint, true, tokens);
                    } else if pill_action_button(
                        ui,
                        "Accept License",
                        108.0,
                        25.0,
                        true,
                        tokens.accent_purple,
                        Color32::WHITE,
                        tokens,
                    )
                    .clicked()
                    {
                        cfg.license_accepted = true;
                        out.layout_dirty = true;
                    }
                });
            });
        });
    paint_glass_sheen(ui.painter(), frame_resp.response.rect, 11, tokens);
}

fn studio_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    subtitle: &str,
    badge: Option<&str>,
    tokens: ThemeTokens,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let inner_w = (width - 28.0).max(240.0);
    let resp = egui::Frame::new()
        .fill(tokens.bg_card)
        .stroke(Stroke::new(1.0_f32, tokens.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(12.5)
                        .strong()
                        .color(tokens.text_strong),
                );
                if let Some(b) = badge {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        status_badge_pill(ui, b, tokens.accent_purple, false, tokens);
                    });
                }
            });
            ui.label(RichText::new(subtitle).size(9.5).color(tokens.text_weak));
            ui.add_space(10.0);
            add_contents(ui);
        });
    paint_glass_sheen(ui.painter(), resp.response.rect, 11, tokens);
}

fn switch_row(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    val: &mut bool,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let text_w = (ui.available_width() - 48.0).max(120.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 0.0),
            egui::Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new(title)
                        .size(10.8)
                        .strong()
                        .color(tokens.text_strong),
                );
                ui.label(RichText::new(subtitle).size(9.3).color(tokens.text_weak));
            },
        );
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            if ios_toggle_switch(ui, val, tokens).changed() {
                changed = true;
            }
        });
    });
    changed
}

fn import_plugin_paths(cfg: &mut AppConfig, paths: &[String]) -> usize {
    let mut added = 0;
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_lowercase();
        let format = if lower.ends_with(".vst3") {
            VstFormat::Vst3
        } else if lower.ends_with(".dll") {
            VstFormat::Vst2
        } else {
            continue;
        };
        if cfg.vst_plugins.iter().any(|p| p.path.eq_ignore_ascii_case(trimmed)) {
            continue;
        }
        let name = Path::new(trimmed)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Plugin")
            .to_string();
        let id = cfg.alloc_id("vst");
        cfg.vst_plugins.push(VstPluginEntry {
            id,
            name,
            path: trimmed.to_string(),
            format,
            enabled: true,
        });
        added += 1;
    }
    added
}

fn scan_configured_vst_paths(cfg: &mut AppConfig) -> usize {
    let mut discovered = Vec::new();
    for root in &cfg.vst_search_paths {
        collect_vst_in_dir(Path::new(root), 0, &mut discovered);
    }
    import_plugin_paths(cfg, &discovered)
}

fn collect_vst_in_dir(dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let lower = p.to_string_lossy().to_lowercase();
        if lower.ends_with(".vst3") || (p.is_file() && lower.ends_with(".dll")) {
            out.push(p.to_string_lossy().to_string());
        } else if p.is_dir() {
            collect_vst_in_dir(&p, depth + 1, out);
        }
    }
}

fn pick_vst_files_native() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Filter = 'Audio Plugins (*.vst3;*.dll)|*.vst3;*.dll|All files (*.*)|*.*'
$dlg.Multiselect = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    $dlg.FileNames | ForEach-Object { Write-Output $_ }
}
"#;
        if let Ok(out) = std::process::Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", script])
            .output()
        {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
            }
        }
    }
    Vec::new()
}

fn sync_os_startup(enabled: bool) {
    #[cfg(target_os = "windows")]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let val = format!("\"{}\"", exe.display());
                let _ = std::process::Command::new("reg")
                    .args(["add", key, "/v", "WindowsAudioMixer", "/t", "REG_SZ", "/d", &val, "/f"])
                    .output();
            }
        } else {
            let _ = std::process::Command::new("reg")
                .args(["delete", key, "/v", "WindowsAudioMixer", "/f"])
                .output();
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = enabled;
}

fn open_external_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn format_utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Civil date from Unix days (Howard Hinnant algorithm)
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    format!("{m}/{d}/{y}, {hh:02}:{mm:02} UTC")
}

fn fetch_github_release(include_prerelease: bool) -> UpdateCheckResult {
    let url = format!("https://api.github.com/repos/{REPO_SLUG}/releases");
    let checked_at = format_utc_now();

    #[cfg(target_os = "windows")]
    let raw_out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "Invoke-RestMethod -Headers @{{'User-Agent'='WindowsAudioMixer'}} -Uri '{url}' | ConvertTo-Json -Depth 4"
            ),
        ])
        .output();

    #[cfg(not(target_os = "windows"))]
    let raw_out = std::process::Command::new("curl")
        .args(["-fsSL", "-H", "User-Agent: WindowsAudioMixer", &url])
        .output();

    let Ok(out) = raw_out else {
        return UpdateCheckResult {
            latest_tag: None,
            notes: format!("Unable to query GitHub releases; local build {APP_VERSION} is active."),
            checked_at,
            update_available: false,
            status_label: "Offline".to_string(),
        };
    };

    if !out.status.success() {
        return UpdateCheckResult {
            latest_tag: Some(APP_VERSION.to_string()),
            notes: format!("No published GitHub releases found yet; local build {APP_VERSION} is current."),
            checked_at,
            update_available: false,
            status_label: "Up to Date".to_string(),
        };
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => {
            return UpdateCheckResult {
                latest_tag: Some(APP_VERSION.to_string()),
                notes: format!("No published GitHub releases found yet; local build {APP_VERSION} is current."),
                checked_at,
                update_available: false,
                status_label: "Up to Date".to_string(),
            };
        }
    };

    let list: Vec<&serde_json::Value> = if let Some(arr) = parsed.as_array() {
        arr.iter().collect()
    } else if parsed.is_object() {
        vec![&parsed]
    } else {
        Vec::new()
    };

    let picked = list.into_iter().find(|r| {
        let draft = r.get("draft").and_then(|v| v.as_bool()).unwrap_or(false);
        let pre = r.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false);
        !draft && (include_prerelease || !pre)
    });

    if let Some(rel) = picked {
        let tag = rel
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or(APP_VERSION)
            .to_string();
        let body = rel
            .get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("Release available on GitHub.")
            .trim()
            .to_string();
        let newer = tag.trim_start_matches('v') != APP_VERSION.trim_start_matches('v');
        UpdateCheckResult {
            latest_tag: Some(tag.clone()),
            notes: if body.is_empty() {
                format!("Latest release: {tag}")
            } else {
                body
            },
            checked_at,
            update_available: newer,
            status_label: if newer {
                "Update Available".to_string()
            } else {
                "Up to Date".to_string()
            },
        }
    } else {
        UpdateCheckResult {
            latest_tag: Some(APP_VERSION.to_string()),
            notes: format!("No published GitHub releases found yet; local build {APP_VERSION} is current."),
            checked_at,
            update_available: false,
            status_label: "Up to Date".to_string(),
        }
    }
}
