use crate::audio::AudioEngine;
use crate::i18n::Strings;
use crate::model::{
    bus_rgb, config_path, default_eq_bands, default_hotkeys, gain_to_db, load_config, save_config,
    AppConfig, HotkeyAction, InputChannel, InputFx, Language, MeterDecay, OutputBus,
    ReleaseChannel, Skin, UiPreset, UpdateSchedule, VstFormat, VstPluginEntry, DEFAULT_DEVICE_ID,
    TEST_TONE_ID, VIRTUAL_APP_CAPTURE_ID, VIRTUAL_SILENT_ID,
};
use crate::ui_widgets::{
    blend, consume_scroll_steps, ios_toggle_switch, paint_glass_sheen, pill_action_button,
    purple_tab_pill, rgb, status_badge_pill, truncate_chars, ThemeTokens,
};
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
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
    VirtualCables,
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
    pub offline: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UpdateBadge {
    UpToDate,
    Checking,
    Available,
    Offline,
}

impl UpdateBadge {
    fn label(self, tr: &Strings) -> &'static str {
        match self {
            UpdateBadge::UpToDate => tr.upd_status_uptodate,
            UpdateBadge::Checking => tr.upd_checking,
            UpdateBadge::Available => tr.upd_status_avail,
            UpdateBadge::Offline => tr.upd_status_offline,
        }
    }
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
    update_badge: UpdateBadge,
    cable_status_msg: Option<String>,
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
            update_badge: UpdateBadge::UpToDate,
            cable_status_msg: None,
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
                self.update_badge = if res.update_available {
                    UpdateBadge::Available
                } else if res.offline {
                    UpdateBadge::Offline
                } else {
                    UpdateBadge::UpToDate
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
        self.update_badge = UpdateBadge::Checking;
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

    let viewport_avail_h = ui.available_height().max(280.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = (ui.available_width() - 14.0).max(200.0);
            let telemetry_h = if cfg.show_top_telemetry_cards { 74.0 } else { 0.0 };
            let subtab_avail_h = (viewport_avail_h - telemetry_h - 48.0).max(240.0);

            // ---- Top 6-card telemetry strip ----
            if cfg.show_top_telemetry_cards {
                draw_telemetry_cards(ui, avail_w, cfg, engine, dsp_ms, total_hw_ms, tr, tokens);
                ui.add_space(10.0);
            }

            // ---- Settings sub-tab pills ----
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for (tab, label) in [
                    (SettingsSubTab::General, tr.subtab_general),
                    (SettingsSubTab::VirtualCables, "Virtual Cables"),
                    (SettingsSubTab::VstImport, tr.subtab_vst),
                    (SettingsSubTab::UpdateChecker, tr.subtab_updates),
                    (SettingsSubTab::License, tr.subtab_license),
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
                SettingsSubTab::VirtualCables => {
                    draw_virtual_cables_subtab(
                        ui,
                        avail_w,
                        state,
                        cfg,
                        engine,
                        tokens,
                        &mut out,
                    );
                }
                SettingsSubTab::VstImport => {
                    draw_vst_subtab(
                        ui,
                        avail_w,
                        subtab_avail_h,
                        state,
                        cfg,
                        tr,
                        tokens,
                        &mut out,
                    );
                }
                SettingsSubTab::UpdateChecker => {
                    draw_update_subtab(ui, avail_w, state, cfg, tr, tokens, &mut out);
                }
                SettingsSubTab::License => {
                    draw_license_subtab(
                        ui,
                        avail_w,
                        subtab_avail_h,
                        cfg,
                        tr,
                        tokens,
                        &mut out,
                    );
                }
            }
        });

    out
}

#[allow(clippy::too_many_arguments)]
fn draw_telemetry_cards(
    ui: &mut egui::Ui,
    avail_w: f32,
    cfg: &AppConfig,
    engine: &mut AudioEngine,
    dsp_ms: f32,
    total_hw_ms: f32,
    tr: &Strings,
    tokens: ThemeTokens,
) {
    let gap = 8.0_f32;
    let cols = if avail_w >= 960.0 {
        6
    } else if avail_w >= 580.0 {
        3
    } else if avail_w >= 340.0 {
        2
    } else {
        1
    };
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(100.0);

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

    let draw_tile = |ui: &mut egui::Ui,
                     title: &str,
                     val: &str,
                     sub: Option<&str>,
                     dot: Option<Color32>,
                     clickable: bool|
     -> bool {
        let mut clicked = false;
        let inner_w = (card_w - 20.0).max(76.0);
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
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(inner_w);
                    ui.set_max_width(inner_w);
                    ui.add(
                        egui::Label::new(
                            RichText::new(title)
                                .size(9.0)
                                .strong()
                                .color(tokens.text_weak),
                        )
                        .wrap(),
                    );
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                        if let Some(d) = dot {
                            let (dr, _) =
                                ui.allocate_exact_size(Vec2::new(8.0, 14.0), egui::Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.2, d);
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new(val)
                                    .monospace()
                                    .size(11.0)
                                    .strong()
                                    .color(tokens.text_strong),
                            )
                            .wrap(),
                        );
                        if let Some(s) = sub {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(s)
                                        .monospace()
                                        .size(9.5)
                                        .color(tokens.text_weak),
                                )
                                .wrap(),
                            );
                        }
                    });
                });
            });
        paint_glass_sheen(ui.painter(), frame_resp.response.rect, tokens);
        if clickable && frame_resp.response.interact(egui::Sense::click()).clicked() {
            clicked = true;
        }
        clicked
    };

    let items = [
        (
            tr.tel_audio_engine,
            if engine.running {
                tr.tel_running
            } else {
                tr.tel_stopped
            }
            .to_string(),
            None,
            Some(if engine.running {
                tokens.accent_purple
            } else {
                tokens.text_weak
            }),
            true,
        ),
        (
            tr.tel_sample_block,
            format!("{sr_khz:.1} kHz · {} smp", engine.active_buffer_size),
            None,
            None,
            false,
        ),
        (
            tr.tel_active_io,
            format!("{} in · {} out · {active_fx}/{total_fx} FX", cfg.inputs.len(), cfg.outputs.len()),
            None,
            None,
            false,
        ),
        (tr.tel_dsp_delay, format!("+{dsp_ms:.1} ms"), None, None, false),
        (
            tr.tel_est_latency,
            if engine.running {
                format!("{total_hw_ms:.1} ms")
            } else {
                "— ms".to_string()
            },
            Some(format!("({blk_ms:.1}ms blk)")),
            None,
            false,
        ),
        (tr.tel_master_peak, peak_txt, None, None, false),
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
    let three_col = avail_w >= 940.0;
    let two_col = !three_col && avail_w >= 620.0;
    let col_w = if three_col {
        ((avail_w - gap * 2.0) / 3.0).floor().max(220.0)
    } else if two_col {
        ((avail_w - gap) * 0.5).floor().max(220.0)
    } else {
        avail_w.max(200.0)
    };

    // ---- Row 1: Language | Startup & System Tray | UI / UX Presets & Zoom ----
    let draw_language_card = |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
        studio_card(
            ui,
            w,
            tr.language,
            tr.lang_subtitle,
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
                            ui.vertical(|ui| {
                                ui.set_width(rw);
                                ui.set_max_width(rw);
                                ui.horizontal(|ui| {
                                    let code_bg = if active {
                                        tokens.accent_purple
                                    } else {
                                        blend(tokens.bg_card, tokens.text_weak, 0.14)
                                    };
                                    let (cr, _) = ui.allocate_exact_size(
                                        Vec2::new(26.0, 26.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(cr, CornerRadius::same(6), code_bg);
                                    ui.painter().text(
                                        cr.center(),
                                        egui::Align2::CENTER_CENTER,
                                        lang.code(),
                                        FontId::monospace(10.0),
                                        if active { Color32::WHITE } else { tokens.text_mid },
                                    );
                                    ui.add_space(4.0);
                                    let text_w =
                                        (rw - if active { 96.0 } else { 38.0 }).max(60.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, 0.0),
                                        egui::Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.set_max_width(text_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(lang.label())
                                                        .size(11.5)
                                                        .strong()
                                                        .color(tokens.text_strong),
                                                )
                                                .wrap(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(tr.lang_desc(lang))
                                                        .size(9.5)
                                                        .color(tokens.text_weak),
                                                )
                                                .wrap(),
                                            );
                                        },
                                    );
                                    if active {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(Align::Center),
                                            |ui| {
                                                status_badge_pill(
                                                    ui,
                                                    tr.active_badge,
                                                    tokens.accent_purple,
                                                    true,
                                                    tokens,
                                                );
                                            },
                                        );
                                    }
                                });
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
                tr.startup_title,
                tr.startup_subtitle,
                None,
                tokens,
                |ui| {
                    if switch_row(
                        ui,
                        tr.launch_os,
                        tr.launch_os_desc,
                        &mut cfg.launch_on_startup,
                        tokens,
                    ) {
                        sync_os_startup(cfg.launch_on_startup);
                        out.layout_dirty = true;
                    }
                    ui.add_space(8.0);

                    if switch_row(
                        ui,
                        tr.auto_start_audio,
                        tr.auto_start_audio_desc,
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
                            ui.vertical(|ui| {
                                ui.set_width(iw);
                                ui.set_max_width(iw);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                    ui.label(
                                        RichText::new(tr.startup_delay)
                                            .size(11.0)
                                            .strong()
                                            .color(tokens.text_strong),
                                    );
                                    let lbl = if cfg.startup_delay_secs == 0 {
                                        tr.instant_lbl.to_string()
                                    } else {
                                        format!("{} s", cfg.startup_delay_secs)
                                    };
                                    status_badge_pill(ui, &lbl, tokens.text_mid, false, tokens);
                                });
                                ui.add_space(4.0);
                                ui.spacing_mut().slider_width = iw.max(60.0);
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
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr.startup_delay_desc)
                                            .size(9.5)
                                            .color(tokens.text_weak),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                    ui.add_space(8.0);

                    if switch_row(
                        ui,
                        tr.start_min_tray,
                        tr.start_min_tray_desc,
                        &mut cfg.start_minimized_to_tray,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                },
            );
        };

    let draw_presets_zoom_card =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                tr.presets_title,
                tr.presets_subtitle,
                Some(tr.skin_label(cfg.skin)),
                tokens,
                |ui| {
                    for s in Skin::ALL {
                        let active = cfg.skin == s;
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
                                ui.vertical(|ui| {
                                    ui.set_width(pw);
                                    ui.set_max_width(pw);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 2.0);
                                        let (dr, _) = ui.allocate_exact_size(
                                            Vec2::new(10.0, 14.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            dr.center(),
                                            3.6,
                                            rgb(s.dot_rgb()),
                                        );
                                        ui.label(
                                            RichText::new(tr.skin_label(s))
                                                .size(11.0)
                                                .strong()
                                                .color(tokens.text_strong),
                                        );
                                        ui.label(
                                            RichText::new(s.tag())
                                                .monospace()
                                                .size(9.0)
                                                .color(tokens.text_weak),
                                        );
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tr.skin_desc(s))
                                                .size(9.5)
                                                .color(tokens.text_weak),
                                        )
                                        .wrap(),
                                    );
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.clicked() {
                            cfg.skin = s;
                            if s.is_dark() {
                                cfg.last_dark_skin = s;
                            }
                            cfg.dark_mode = s.is_dark();
                            cfg.ui_preset = UiPreset::Custom;
                            out.apply_visuals = true;
                            out.layout_dirty = true;
                        }
                        ui.add_space(4.0);
                    }

                    if cfg.skin.is_glass() {
                        ui.add_space(2.0);
                        egui::Frame::new()
                            .fill(tokens.bg_inset)
                            .stroke(Stroke::new(1.0_f32, tokens.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                let sw = ui.available_width();
                                ui.vertical(|ui| {
                                    ui.set_width(sw);
                                    ui.set_max_width(sw);
                                    if ui
                                        .checkbox(&mut cfg.ambient_backdrop, tr.ambient_backdrop)
                                        .changed()
                                    {
                                        cfg.ui_preset = UiPreset::Custom;
                                        out.layout_dirty = true;
                                    }
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tr.glass_opacity)
                                                .size(10.0)
                                                .color(tokens.text_mid),
                                        )
                                        .wrap(),
                                    );
                                    ui.scope(|ui| {
                                        let rail_col = blend(tokens.bg_inset, tokens.text_weak, 0.34);
                                        ui.visuals_mut().widgets.inactive.bg_fill = rail_col;
                                        ui.visuals_mut().widgets.inactive.weak_bg_fill = rail_col;
                                        ui.spacing_mut().slider_width = (sw - 54.0).max(80.0);
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut cfg.glass_opacity, 0.55..=1.0)
                                                    .custom_formatter(|v, _| {
                                                        format!("{:.0}%", v * 100.0)
                                                    }),
                                            )
                                            .changed()
                                        {
                                            cfg.ui_preset = UiPreset::Custom;
                                            out.apply_visuals = true;
                                            out.layout_dirty = true;
                                        }
                                    });
                                });
                            });
                    }

                    ui.add_space(6.0);
                    let zoom_buf_id = ui.make_persistent_id("zoom_pct_input_buf");
                    let zoom_last_id = ui.make_persistent_id("zoom_pct_last_val");
                    let cur_pct = (cfg.ui_zoom.clamp(0.75, 1.35) * 100.0).round() as i32;
                    let mut zoom_buf: String = ui
                        .data_mut(|d| d.get_temp::<String>(zoom_buf_id))
                        .unwrap_or_else(|| cur_pct.to_string());
                    let last_pct: i32 = ui
                        .data_mut(|d| d.get_temp::<i32>(zoom_last_id))
                        .unwrap_or(cur_pct);

                    let zoom_frame = egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            let zw = ui.available_width();
                            ui.vertical(|ui| {
                                ui.set_width(zw);
                                ui.set_max_width(zw);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                    ui.label(
                                        RichText::new(tr.zoom_title)
                                            .size(11.0)
                                            .strong()
                                            .color(tokens.text_strong),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                        let is_default = (cfg.ui_zoom - 1.0).abs() < 0.005;
                                        let reset_col = if is_default {
                                            tokens.text_weak
                                        } else {
                                            tokens.text_strong
                                        };
                                        let reset_btn = egui::Button::new(
                                            RichText::new("↺ 100%").size(9.5).color(reset_col),
                                        )
                                        .fill(if is_default {
                                            tokens.bg_card
                                        } else {
                                            blend(tokens.bg_inset, tokens.accent_purple, 0.25)
                                        })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if is_default {
                                                tokens.border
                                            } else {
                                                tokens.accent_purple
                                            },
                                        ))
                                        .corner_radius(CornerRadius::same(5))
                                        .min_size(Vec2::new(0.0, 20.0));
                                        if ui.add_enabled(!is_default, reset_btn).clicked() {
                                            cfg.ui_zoom = 1.0;
                                            zoom_buf = "100".to_string();
                                            out.layout_dirty = true;
                                        }

                                        ui.label(
                                            RichText::new("%")
                                                .monospace()
                                                .size(10.5)
                                                .color(tokens.text_mid),
                                        );
                                        let te_resp = ui.add(
                                            egui::TextEdit::singleline(&mut zoom_buf)
                                                .id(zoom_buf_id.with("edit"))
                                                .desired_width(40.0)
                                                .horizontal_align(Align::Center)
                                                .font(FontId::monospace(10.5))
                                                .text_color(tokens.text_strong)
                                                .margin(Margin::symmetric(4, 2)),
                                        );
                                        if !te_resp.has_focus()
                                            && !te_resp.lost_focus()
                                            && last_pct != cur_pct
                                        {
                                            zoom_buf = cur_pct.to_string();
                                        }
                                        if te_resp.has_focus() {
                                            let shift = ui.input(|i| i.modifiers.shift);
                                            let step = if shift { 5 } else { 1 };
                                            let up = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                                            let dn = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                                            if up || dn {
                                                let base = (cfg.ui_zoom * 100.0).round() as i32;
                                                let next = (base + if up { step } else { -step })
                                                    .clamp(75, 135);
                                                cfg.ui_zoom = (next as f32) / 100.0;
                                                zoom_buf = next.to_string();
                                                out.layout_dirty = true;
                                            }
                                        }
                                        let enter_hit =
                                            ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if te_resp.lost_focus() || (te_resp.has_focus() && enter_hit)
                                        {
                                            let cleaned = zoom_buf
                                                .trim()
                                                .trim_end_matches('%')
                                                .trim()
                                                .replace(',', ".");
                                            if let Ok(val) = cleaned.parse::<f32>() {
                                                if val.is_finite() {
                                                    let clamped = val.clamp(75.0, 135.0).round();
                                                    cfg.ui_zoom = clamped / 100.0;
                                                    zoom_buf = format!("{clamped:.0}");
                                                    out.layout_dirty = true;
                                                } else {
                                                    zoom_buf = cur_pct.to_string();
                                                }
                                            } else {
                                                zoom_buf = cur_pct.to_string();
                                            }
                                        }
                                    });
                                });

                                ui.add_space(6.0);
                                let slider_h = 22.0_f32;
                                let (s_rect, sl_resp) = ui.allocate_exact_size(
                                    Vec2::new(zw, slider_h),
                                    Sense::click_and_drag(),
                                );
                                let pad_x = 8.0_f32;
                                let rail_left = s_rect.left() + pad_x;
                                let rail_right = (s_rect.right() - pad_x).max(rail_left + 12.0);
                                let rail_w = rail_right - rail_left;
                                let rail_y = s_rect.center().y;
                                let rail_h = 6.0_f32;

                                if sl_resp.double_clicked() {
                                    cfg.ui_zoom = 1.0;
                                    zoom_buf = "100".to_string();
                                    out.layout_dirty = true;
                                } else if sl_resp.dragged() || sl_resp.clicked() {
                                    if let Some(pos) = sl_resp.interact_pointer_pos() {
                                        let t = ((pos.x - rail_left) / rail_w).clamp(0.0, 1.0);
                                        let raw_pct = (75.0 + t * 60.0).round().clamp(75.0, 135.0);
                                        let next = raw_pct / 100.0;
                                        if (next - cfg.ui_zoom).abs() > 0.001 {
                                            cfg.ui_zoom = next;
                                            zoom_buf = format!("{raw_pct:.0}");
                                            out.layout_dirty = true;
                                        }
                                    }
                                }

                                let norm = ((cfg.ui_zoom.clamp(0.75, 1.35) - 0.75) / 0.60)
                                    .clamp(0.0, 1.0);
                                let thumb_x = rail_left + norm * rail_w;
                                let unity_x = rail_left + (0.25 / 0.60) * rail_w;
                                let painter = ui.painter_at(s_rect);

                                let rail_rect = Rect::from_min_max(
                                    Pos2::new(rail_left, rail_y - rail_h * 0.5),
                                    Pos2::new(rail_right, rail_y + rail_h * 0.5),
                                );
                                painter.rect(
                                    rail_rect,
                                    CornerRadius::same(3),
                                    blend(tokens.bg_inset, tokens.text_weak, 0.30),
                                    Stroke::new(1.0_f32, tokens.border),
                                    egui::StrokeKind::Inside,
                                );

                                if thumb_x > rail_left + 1.0 {
                                    let fill_rect = Rect::from_min_max(
                                        Pos2::new(rail_left, rail_y - rail_h * 0.5),
                                        Pos2::new(thumb_x, rail_y + rail_h * 0.5),
                                    );
                                    painter.rect_filled(
                                        fill_rect,
                                        CornerRadius::same(3),
                                        tokens.accent_purple,
                                    );
                                }

                                // 100% unity marker tick
                                painter.line_segment(
                                    [
                                        Pos2::new(unity_x, rail_y - rail_h * 0.5 - 3.0),
                                        Pos2::new(unity_x, rail_y + rail_h * 0.5 + 3.0),
                                    ],
                                    Stroke::new(1.25_f32, tokens.text_weak),
                                );

                                let active_thumb = sl_resp.hovered() || sl_resp.dragged();
                                let thumb_r = if active_thumb { 8.0 } else { 7.0 };
                                let thumb_center = Pos2::new(thumb_x, rail_y);
                                painter.circle_filled(thumb_center, thumb_r, tokens.text_strong);
                                painter.circle_stroke(
                                    thumb_center,
                                    thumb_r,
                                    Stroke::new(
                                        if active_thumb { 2.0_f32 } else { 1.5_f32 },
                                        if active_thumb {
                                            tokens.accent_purple
                                        } else {
                                            tokens.border
                                        },
                                    ),
                                );

                                // Micro scale ticks (75% / 100% / 135%)
                                let (tick_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(zw, 11.0),
                                    Sense::hover(),
                                );
                                let tp = ui.painter_at(tick_rect);
                                let font = FontId::monospace(8.5);
                                tp.text(
                                    Pos2::new(rail_left, tick_rect.top()),
                                    egui::Align2::LEFT_TOP,
                                    "75%",
                                    font.clone(),
                                    tokens.text_weak,
                                );
                                tp.text(
                                    Pos2::new(unity_x, tick_rect.top()),
                                    egui::Align2::CENTER_TOP,
                                    "100%",
                                    font.clone(),
                                    tokens.text_mid,
                                );
                                tp.text(
                                    Pos2::new(rail_right, tick_rect.top()),
                                    egui::Align2::RIGHT_TOP,
                                    "135%",
                                    font,
                                    tokens.text_weak,
                                );

                                ui.add_space(3.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr.zoom_desc)
                                            .size(9.5)
                                            .color(tokens.text_weak),
                                    )
                                    .wrap(),
                                );
                            });
                        });

                    if ui.rect_contains_pointer(zoom_frame.response.rect)
                        && !ui.memory(|m| m.any_popup_open())
                    {
                        let steps =
                            consume_scroll_steps(ui, ui.make_persistent_id("zoom_scroll_acc"));
                        if steps != 0 {
                            let shift = ui.input(|i| i.modifiers.shift);
                            let step_pct = if shift { 1 } else { 5 };
                            let base_pct = (cfg.ui_zoom * 100.0).round() as i32;
                            let next_pct = (base_pct + steps * step_pct).clamp(75, 135);
                            cfg.ui_zoom = (next_pct as f32) / 100.0;
                            zoom_buf = next_pct.to_string();
                            out.layout_dirty = true;
                        }
                    }

                    let final_pct = (cfg.ui_zoom.clamp(0.75, 1.35) * 100.0).round() as i32;
                    ui.data_mut(|d| {
                        d.insert_temp(zoom_buf_id, zoom_buf);
                        d.insert_temp(zoom_last_id, final_pct);
                    });
                },
            );
        };

    if three_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_language_card(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_startup_tray_card(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_presets_zoom_card(ui, col_w, cfg, out);
            });
        });
    } else if two_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_language_card(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_startup_tray_card(ui, col_w, cfg, out);
            });
        });
        ui.add_space(10.0);
        draw_presets_zoom_card(ui, avail_w, cfg, out);
    } else {
        draw_language_card(ui, col_w, cfg, out);
        ui.add_space(10.0);
        draw_startup_tray_card(ui, col_w, cfg, out);
        ui.add_space(10.0);
        draw_presets_zoom_card(ui, col_w, cfg, out);
    }

    ui.add_space(12.0);

    // ---- Row 2: Full-width Hotkeys & Media Keys card ----
    draw_hotkeys_card(ui, avail_w, state, cfg, tr, tokens, out);

    ui.add_space(12.0);

    // ---- Row 3: Bottom Grid (Interface & Metering | Controls & Maintenance | Audio Engine & GPU) ----
    let draw_interface_metering =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                tr.iface_title,
                tr.iface_subtitle,
                None,
                tokens,
                |ui| {
                    if switch_row(
                        ui,
                        tr.show_telemetry,
                        tr.show_telemetry_desc,
                        &mut cfg.show_top_telemetry_cards,
                        tokens,
                    ) {
                        cfg.ui_preset = UiPreset::Custom;
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        tr.show_signal_hint,
                        tr.show_signal_hint_desc,
                        &mut cfg.show_signal_path_hint,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        tr.compact_strips,
                        tr.compact_strips_desc,
                        &mut cfg.compact_strips,
                        tokens,
                    ) {
                        cfg.ui_preset = UiPreset::Custom;
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        tr.peak_hold,
                        tr.peak_hold_desc,
                        &mut cfg.peak_hold_marker,
                        tokens,
                    ) {
                        out.layout_dirty = true;
                    }
                    ui.add_space(7.0);
                    if switch_row(
                        ui,
                        tr.remember_routing,
                        tr.remember_routing_desc,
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
                tr.controls_title,
                tr.controls_subtitle,
                None,
                tokens,
                |ui| {
                    for i in 0..4 {
                        let (k, v) = tr.control_tip(i);
                        egui::Frame::new()
                            .fill(tokens.bg_inset)
                            .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(Margin::symmetric(9, 6))
                            .show(ui, |ui| {
                                let rw = ui.available_width();
                                ui.vertical(|ui| {
                                    ui.set_width(rw);
                                    ui.set_max_width(rw);
                                    if rw >= 220.0 {
                                        let key_w = (rw * 0.28).clamp(66.0, 102.0);
                                        let val_w = (rw - key_w - 10.0).max(80.0);
                                        ui.horizontal_top(|ui| {
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(key_w, 16.0),
                                                egui::Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(k)
                                                            .monospace()
                                                            .size(9.6)
                                                            .strong()
                                                            .color(tokens.text_mid),
                                                    );
                                                },
                                            );
                                            ui.allocate_ui_with_layout(
                                                Vec2::new(val_w, 0.0),
                                                egui::Layout::top_down(Align::Min),
                                                |ui| {
                                                    ui.set_max_width(val_w);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(v)
                                                                .size(9.6)
                                                                .color(tokens.text_weak),
                                                        )
                                                        .wrap(),
                                                    );
                                                },
                                            );
                                        });
                                    } else {
                                        ui.label(
                                            RichText::new(k)
                                                .monospace()
                                                .size(9.6)
                                                .strong()
                                                .color(tokens.text_mid),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(v).size(9.6).color(tokens.text_weak),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });
                            });
                        ui.add_space(4.0);
                    }

                    ui.add_space(4.0);
                    if let Some(p) = config_path() {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{}: {}", tr.config_file, p.display()))
                                    .monospace()
                                    .size(9.3)
                                    .color(tokens.text_weak),
                            )
                            .wrap(),
                        );
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        if ui.button(tr.reset_settings_theme).clicked() {
                            cfg.reset_settings_and_theme();
                            out.apply_visuals = true;
                            out.restart_needed = true;
                        }
                        if ui.button(tr.clear_saved_mixer).clicked() {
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
            tr.engine_card_subtitle,
            Some(&badge_txt),
            tokens,
            |ui| {
                let row_w = ui.available_width();
                let cb_w = 128.0_f32.min((row_w * 0.48).max(96.0));
                let lbl_w = (row_w - cb_w - 8.0).max(80.0);
                let stacked = row_w < 240.0;

                let cur_sr = match cfg.sample_rate {
                    0 => tr.sys_default.to_string(),
                    r => format!("{:.1} kHz", r as f32 / 1000.0),
                };
                if stacked {
                    ui.add(egui::Label::new(RichText::new(tr.sample_rate).color(tokens.text_mid)).wrap());
                }
                ui.horizontal(|ui| {
                    if !stacked {
                        ui.allocate_ui_with_layout(
                            Vec2::new(lbl_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(lbl_w);
                                ui.add(egui::Label::new(RichText::new(tr.sample_rate).color(tokens.text_mid)).wrap());
                            },
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_sample_rate")
                            .width(if stacked { row_w } else { cb_w })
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

                let cur_buf = match cfg.buffer_size {
                    0 => tr.sys_default.to_string(),
                    b => format!("{b} smp"),
                };
                if stacked {
                    ui.add(egui::Label::new(RichText::new(tr.buffer_size).color(tokens.text_mid)).wrap());
                }
                ui.horizontal(|ui| {
                    if !stacked {
                        ui.allocate_ui_with_layout(
                            Vec2::new(lbl_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(lbl_w);
                                ui.add(egui::Label::new(RichText::new(tr.buffer_size).color(tokens.text_mid)).wrap());
                            },
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_buffer_size")
                            .width(if stacked { row_w } else { cb_w })
                            .selected_text(cur_buf)
                            .show_ui(ui, |ui| {
                                for (val, lbl) in [
                                    (0u32, tr.sys_default),
                                    (128, "128 smp"),
                                    (256, "256 smp"),
                                    (512, "512 smp"),
                                    (1024, "1024 smp"),
                                ] {
                                    if ui.selectable_value(&mut cfg.buffer_size, val, lbl).changed() {
                                        out.restart_needed = true;
                                    }
                                }
                            });
                    });
                });
                ui.add_space(4.0);

                if stacked {
                    ui.add(egui::Label::new(RichText::new(tr.meter_decay).color(tokens.text_mid)).wrap());
                }
                ui.horizontal(|ui| {
                    if !stacked {
                        ui.allocate_ui_with_layout(
                            Vec2::new(lbl_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(lbl_w);
                                ui.add(egui::Label::new(RichText::new(tr.meter_decay).color(tokens.text_mid)).wrap());
                            },
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_meter_decay")
                            .width(if stacked { row_w } else { cb_w })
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

                if stacked {
                    ui.add(egui::Label::new(RichText::new(tr.meter_fps).color(tokens.text_mid)).wrap());
                }
                ui.horizontal(|ui| {
                    if !stacked {
                        ui.allocate_ui_with_layout(
                            Vec2::new(lbl_w, 0.0),
                            egui::Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_max_width(lbl_w);
                                ui.add(egui::Label::new(RichText::new(tr.meter_fps).color(tokens.text_mid)).wrap());
                            },
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("cfg_meter_fps")
                            .width(if stacked { row_w } else { cb_w })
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
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(tr.default_in_width).size(10.0).color(tokens.text_mid)).wrap());
                ui.spacing_mut().slider_width = (row_w - 58.0).max(80.0);
                if ui
                    .add(
                        egui::Slider::new(&mut cfg.input_strip_width, 142.0..=280.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    out.layout_dirty = true;
                }
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(tr.default_out_width).size(10.0).color(tokens.text_mid)).wrap());
                if ui
                    .add(
                        egui::Slider::new(&mut cfg.out_strip_width, 96.0..=180.0)
                            .max_decimals(0),
                    )
                    .changed()
                {
                    out.layout_dirty = true;
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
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
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_interface_metering(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_controls_maint(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_engine_gpu(ui, col_w, cfg, engine, out);
            });
        });
    } else if two_col {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_interface_metering(ui, col_w, cfg, out);
            });
            ui.vertical(|ui| {
                ui.set_width(col_w);
                ui.set_max_width(col_w);
                draw_controls_maint(ui, col_w, cfg, out);
            });
        });
        ui.add_space(10.0);
        draw_engine_gpu(ui, avail_w, cfg, engine, out);
    } else {
        draw_interface_metering(ui, col_w, cfg, out);
        ui.add_space(10.0);
        draw_controls_maint(ui, col_w, cfg, out);
        ui.add_space(10.0);
        draw_engine_gpu(ui, col_w, cfg, engine, out);
    }
}

fn draw_hotkeys_card(
    ui: &mut egui::Ui,
    avail_w: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    tr: &Strings,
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
                    if modifiers.ctrl {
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
        tr.hotkeys_title,
        tr.hotkeys_subtitle,
        None,
        tokens,
        |ui| {
            let inner_w = ui.available_width();
            let wide_switches = inner_w >= 580.0;
            let switch_w = if wide_switches {
                ((inner_w - 12.0) * 0.5).floor().max(220.0)
            } else {
                inner_w.max(160.0)
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(12.0, 6.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(switch_w, 0.0),
                    egui::Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(switch_w);
                        if switch_row(
                            ui,
                            tr.enable_hotkeys,
                            tr.enable_hotkeys_desc,
                            &mut cfg.enable_hotkeys,
                            tokens,
                        ) {
                            out.layout_dirty = true;
                        }
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(switch_w, 0.0),
                    egui::Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(switch_w);
                        if switch_row(
                            ui,
                            tr.hw_media_api,
                            tr.hw_media_api_desc,
                            &mut cfg.hardware_media_session,
                            tokens,
                        ) {
                            out.layout_dirty = true;
                        }
                    },
                );
            });

            ui.add_space(8.0);
            let wide_row = avail_w >= 780.0;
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
                        ui.vertical(|ui| {
                            ui.set_width(rw);
                            ui.set_max_width(rw);
                            let mut draw_controls = |ui: &mut egui::Ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if ui.small_button("×").clicked() {
                                    b.shortcut.clear();
                                    b.media_key = None;
                                    out.layout_dirty = true;
                                }

                                let media_cur = b
                                    .media_key
                                    .as_deref()
                                    .unwrap_or(tr.media_key_prompt)
                                    .to_string();
                                egui::ComboBox::from_id_salt(("hk_media", b.action as u8))
                                    .width(106.0)
                                    .selected_text(media_cur)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(b.media_key.is_none(), tr.none_lbl)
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
                                            let selected = b.media_key.as_deref() == Some(mk);
                                            if ui.selectable_label(selected, mk).clicked() {
                                                b.media_key = Some(mk.to_string());
                                                b.shortcut.clear();
                                                out.layout_dirty = true;
                                            }
                                        }
                                    });

                                let rec_lbl = if is_rec {
                                    tr.cancel_lbl
                                } else {
                                    tr.record_lbl
                                };
                                if ui.button(rec_lbl).clicked() {
                                    state.recording_hotkey =
                                        if is_rec { None } else { Some(b.action) };
                                }

                                let badge_txt = if is_rec {
                                    tr.press_keys.to_string()
                                } else if let Some(mk) = &b.media_key {
                                    format!("MEDIA  {mk}")
                                } else if !b.shortcut.is_empty() {
                                    b.shortcut.clone()
                                } else {
                                    tr.unbound_lbl.to_string()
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
                            };

                            if wide_row {
                                ui.horizontal(|ui| {
                                    let label_w = (rw - 370.0).max(140.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(label_w, 0.0),
                                        egui::Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.set_max_width(label_w);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(tr.hotkey_title(b.action))
                                                        .size(11.0)
                                                        .strong()
                                                        .color(tokens.text_strong),
                                                )
                                                .wrap(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(tr.hotkey_subtitle(b.action))
                                                        .size(9.5)
                                                        .color(tokens.text_weak),
                                                )
                                                .wrap(),
                                            );
                                        },
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            draw_controls(ui);
                                        },
                                    );
                                });
                            } else {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr.hotkey_title(b.action))
                                            .size(11.0)
                                            .strong()
                                            .color(tokens.text_strong),
                                    )
                                    .wrap(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr.hotkey_subtitle(b.action))
                                            .size(9.5)
                                            .color(tokens.text_weak),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                    draw_controls(ui);
                                });
                            }
                        });
                    });
                ui.add_space(5.0);
            }

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.hotkeys_tip)
                            .size(9.5)
                            .color(tokens.text_weak),
                    )
                    .wrap(),
                );
                if ui.button(tr.reset_hotkeys).clicked() {
                    cfg.hotkeys = default_hotkeys();
                    state.recording_hotkey = None;
                    out.layout_dirty = true;
                }
            });
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_vst_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    avail_h: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    tr: &Strings,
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
            let bw = (avail_w - 24.0).max(170.0);
            ui.vertical(|ui| {
                ui.set_width(bw);
                ui.set_max_width(bw);
                ui.add(
                    egui::Label::new(
                        RichText::new(tr.vst_banner)
                            .size(10.5)
                            .color(tokens.text_mid),
                    )
                    .wrap(),
                );
            });
        });
    ui.add_space(10.0);

    let two_col = avail_w >= 760.0;
    let col_w = if two_col {
        ((avail_w - 12.0) * 0.5).floor().max(240.0)
    } else {
        avail_w.max(200.0)
    };

    let draw_import_left =
        |ui: &mut egui::Ui, w: f32, state: &mut SettingsUiState, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                tr.vst_import_title,
                tr.vst_import_subtitle,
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
                                    RichText::new(tr.vst_drop_title)
                                        .size(11.5)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(tr.vst_drop_sub)
                                        .size(9.5)
                                        .color(tokens.text_weak),
                                );
                                ui.add_space(10.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                    if pill_action_button(
                                        ui,
                                        tr.vst_pick_btn,
                                        138.0,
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
                                    if ui.button(tr.vst_scan_btn).clicked() {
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
                        RichText::new(tr.vst_paths_title)
                            .size(11.0)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    ui.label(
                        RichText::new(tr.vst_paths_sub)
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
                                ui.vertical(|ui| {
                                    ui.set_width(pw);
                                    ui.set_max_width(pw);
                                    ui.horizontal(|ui| {
                                        let lbl_w = (pw - 28.0).max(80.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(lbl_w, 0.0),
                                            egui::Layout::top_down(Align::Min),
                                            |ui| {
                                                ui.set_max_width(lbl_w);
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(p)
                                                            .monospace()
                                                            .size(10.0)
                                                            .color(tokens.text_mid),
                                                    )
                                                    .wrap(),
                                                );
                                            },
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if ui.small_button("×").clicked() {
                                                    remove_path_idx = Some(idx);
                                                }
                                            },
                                        );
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
                    let row_w = ui.available_width();
                    if row_w >= 230.0 {
                        ui.horizontal(|ui| {
                            let edit_w = (row_w - 96.0).max(90.0);
                            ui.add_sized(
                                [edit_w, 24.0],
                                egui::TextEdit::singleline(&mut state.new_vst_path)
                                    .hint_text(r"C:\Program Files\Common Files\VST3"),
                            );
                            if ui.button(tr.vst_add_path).clicked() {
                                let clean = state.new_vst_path.trim().to_string();
                                if !clean.is_empty()
                                    && !cfg.vst_search_paths.iter().any(|x| x == &clean)
                                {
                                    cfg.vst_search_paths.push(clean);
                                    out.layout_dirty = true;
                                }
                            }
                        });
                    } else {
                        ui.add_sized(
                            [row_w, 24.0],
                            egui::TextEdit::singleline(&mut state.new_vst_path)
                                .hint_text(r"C:\Program Files\Common Files\VST3"),
                        );
                        ui.add_space(4.0);
                        if ui.button(tr.vst_add_path).clicked() {
                            let clean = state.new_vst_path.trim().to_string();
                            if !clean.is_empty() && !cfg.vst_search_paths.iter().any(|x| x == &clean)
                            {
                                cfg.vst_search_paths.push(clean);
                                out.layout_dirty = true;
                            }
                        }
                    }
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
            let header_title = format!("{} ({})", tr.vst_lib_title, cfg.vst_plugins.len());
            let badge_txt = format!("VST3: {vst3_cnt}  ·  VST2: {vst2_cnt}");

            studio_card(
                ui,
                w,
                &header_title,
                tr.vst_lib_sub,
                Some(&badge_txt),
                tokens,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (f, lbl) in [
                            (VstFilter::All, tr.vst_all),
                            (VstFilter::Vst3, "VST3"),
                            (VstFilter::Vst2, "VST2"),
                        ] {
                            if purple_tab_pill(ui, lbl, state.vst_filter == f, 23.0, tokens)
                                .clicked()
                            {
                                state.vst_filter = f;
                            }
                        }
                    });
                    ui.add_space(5.0);
                    let search_w = ui.available_width().max(120.0);
                    ui.add_sized(
                        [search_w, 23.0],
                        egui::TextEdit::singleline(&mut state.vst_query)
                            .hint_text(tr.vst_filter_hint),
                    );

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
                                ui.vertical_centered(|ui| {
                                    ui.set_width(ew);
                                    ui.set_max_width(ew);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tr.vst_empty)
                                                .size(10.0)
                                                .color(tokens.text_weak),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        let list_max_h = (avail_h - 270.0).max(240.0);
                        egui::ScrollArea::vertical()
                            .max_height(list_max_h)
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
                                                ui.vertical(|ui| {
                                                    ui.set_width(rw);
                                                    ui.set_max_width(rw);
                                                    ui.horizontal(|ui| {
                                                        status_badge_pill(
                                                            ui,
                                                            p.format.label(),
                                                            tokens.accent_purple,
                                                            true,
                                                            tokens,
                                                        );
                                                        let text_w = (rw - 118.0).max(70.0);
                                                        ui.allocate_ui_with_layout(
                                                            Vec2::new(text_w, 0.0),
                                                            egui::Layout::top_down(Align::Min),
                                                            |ui| {
                                                                ui.spacing_mut().item_spacing.y =
                                                                    1.0;
                                                                ui.set_max_width(text_w);
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(&p.name)
                                                                            .size(10.8)
                                                                            .strong()
                                                                            .color(
                                                                                tokens.text_strong,
                                                                            ),
                                                                    )
                                                                    .wrap(),
                                                                );
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        RichText::new(&p.path)
                                                                            .monospace()
                                                                            .size(8.8)
                                                                            .color(tokens.text_weak),
                                                                    )
                                                                    .wrap(),
                                                                );
                                                            },
                                                        );
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                Align::Center,
                                                            ),
                                                            |ui| {
                                                                if ui.small_button("×").clicked() {
                                                                    remove_idx = Some(idx);
                                                                }
                                                                if ios_toggle_switch(
                                                                    ui,
                                                                    &mut p.enabled,
                                                                    tokens,
                                                                )
                                                                .changed()
                                                                {
                                                                    out.layout_dirty = true;
                                                                }
                                                            },
                                                        );
                                                    });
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
    tr: &Strings,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    let two_col = avail_w >= 760.0;
    let col_w = if two_col {
        ((avail_w - 12.0) * 0.5).floor().max(240.0)
    } else {
        avail_w.max(200.0)
    };

    let draw_schedule_left =
        |ui: &mut egui::Ui, w: f32, cfg: &mut AppConfig, out: &mut SettingsOutcome| {
            studio_card(
                ui,
                w,
                tr.upd_sched_title,
                tr.upd_sched_sub,
                None,
                tokens,
                |ui| {
                    let sched_inner_w = (w - 28.0).max(160.0);
                    let sched_cols = if sched_inner_w >= 430.0 {
                        3
                    } else if sched_inner_w >= 260.0 {
                        2
                    } else {
                        1
                    };
                    let sched_gap = 6.0_f32;
                    let tile_w = ((sched_inner_w - sched_gap * (sched_cols as f32 - 1.0))
                        / sched_cols as f32)
                        .floor()
                        .max(100.0);

                    for row_items in UpdateSchedule::ALL.chunks(sched_cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = sched_gap;
                            for &sched in row_items {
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
                                        let iw = (tile_w - 18.0).max(80.0);
                                        ui.vertical(|ui| {
                                            ui.set_width(iw);
                                            ui.set_max_width(iw);
                                            ui.set_min_height(64.0);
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
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(tr.sched_label(sched))
                                                            .size(10.5)
                                                            .strong()
                                                            .color(tokens.text_strong),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                            ui.add_space(3.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(tr.sched_desc(sched))
                                                        .size(9.0)
                                                        .color(tokens.text_weak),
                                                )
                                                .wrap(),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.clicked() {
                                    cfg.update_schedule = sched;
                                    out.layout_dirty = true;
                                }
                            }
                        });
                        ui.add_space(6.0);
                    }

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.set_max_width(sched_inner_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.upd_channel_title)
                                        .size(11.0)
                                        .strong()
                                        .color(tokens.text_strong),
                                )
                                .wrap(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(tr.upd_channel_sub)
                                        .size(9.5)
                                        .color(tokens.text_weak),
                                )
                                .wrap(),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            if purple_tab_pill(
                                ui,
                                tr.upd_stable,
                                cfg.release_channel == ReleaseChannel::Stable,
                                23.0,
                                tokens,
                            )
                            .clicked()
                            {
                                cfg.release_channel = ReleaseChannel::Stable;
                                out.layout_dirty = true;
                            }
                            if purple_tab_pill(
                                ui,
                                tr.upd_prerelease,
                                cfg.release_channel == ReleaseChannel::PreRelease,
                                23.0,
                                tokens,
                            )
                            .clicked()
                            {
                                cfg.release_channel = ReleaseChannel::PreRelease;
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
        let status_badge = state.update_badge.label(tr);
        studio_card(
            ui,
            w,
            tr.upd_checker_title,
            &format!("Repository: {REPO_SLUG}"),
            Some(status_badge),
            tokens,
            |ui| {
                let inner_w = (w - 28.0).max(160.0);
                let two_tiles = inner_w >= 300.0;
                let tile_w = if two_tiles {
                    ((inner_w - 8.0) * 0.5).floor().max(110.0)
                } else {
                    inner_w
                };
                let latest = cfg
                    .latest_found_version
                    .as_deref()
                    .unwrap_or(APP_VERSION);
                let last_chk = cfg.last_update_check.as_deref().unwrap_or(tr.upd_never);
                let next_sched = match cfg.update_schedule {
                    UpdateSchedule::Startup => tr.upd_next_launch,
                    UpdateSchedule::Daily => tr.upd_24h,
                    UpdateSchedule::Weekly => tr.upd_7d,
                    UpdateSchedule::Monthly => tr.upd_30d,
                    UpdateSchedule::Never => tr.upd_manual_only,
                };

                let metric_tile = |ui: &mut egui::Ui, lbl: &str, val: &str| {
                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            let iw = (tile_w - 20.0).max(80.0);
                            ui.vertical(|ui| {
                                ui.set_width(iw);
                                ui.set_max_width(iw);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(lbl)
                                            .size(9.0)
                                            .strong()
                                            .color(tokens.text_weak),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(val)
                                            .monospace()
                                            .size(10.5)
                                            .strong()
                                            .color(tokens.text_strong),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                };

                if two_tiles {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        metric_tile(ui, tr.upd_installed, APP_VERSION);
                        metric_tile(ui, tr.upd_latest, latest);
                    });
                    ui.add_space(6.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        metric_tile(ui, tr.upd_last_checked, last_chk);
                        metric_tile(ui, tr.upd_next_sched, next_sched);
                    });
                } else {
                    metric_tile(ui, tr.upd_installed, APP_VERSION);
                    ui.add_space(6.0);
                    metric_tile(ui, tr.upd_latest, latest);
                    ui.add_space(6.0);
                    metric_tile(ui, tr.upd_last_checked, last_chk);
                    ui.add_space(6.0);
                    metric_tile(ui, tr.upd_next_sched, next_sched);
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    let btn_lbl = if state.checking_updates {
                        tr.upd_checking
                    } else {
                        tr.upd_check_now
                    };
                    if pill_action_button(
                        ui,
                        btn_lbl,
                        160.0_f32.min(inner_w),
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
                    if ui.button(tr.upd_clear_hist).clicked() {
                        cfg.last_update_check = None;
                        cfg.latest_found_version = None;
                        cfg.last_update_notes =
                            "Check history cleared. Click \"Check for Updates Now\" to check again."
                                .to_string();
                        state.update_badge = UpdateBadge::UpToDate;
                        out.layout_dirty = true;
                    }
                    if ui.button(tr.upd_view_rel).clicked() {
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
                        let rw = (inner_w - 20.0).max(80.0);
                        ui.vertical(|ui| {
                            ui.set_width(rw);
                            ui.set_max_width(rw);
                            ui.label(
                                RichText::new(tr.upd_notes_title)
                                    .size(9.0)
                                    .strong()
                                    .color(tokens.text_weak),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&cfg.last_update_notes)
                                        .size(10.0)
                                        .color(tokens.text_mid),
                                )
                                .wrap(),
                            );
                        });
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

#[derive(Clone)]
pub(crate) struct DetectedCablePair {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) driver_hint: &'static str,
    pub(crate) playback_id: Option<String>,
    pub(crate) recording_id: Option<String>,
}

const VB_CABLE_URL: &str = "https://vb-audio.com/Cable/";
const SOUNDWEAVE_URL: &str = "https://soundweave.net/";
const SONAR_URL: &str = "https://steelseries.com/gg/sonar";
const PATCHD_URL: &str = "https://patchd.studio/";
const VIRTUAL_AUDIO_DRIVER_URL: &str = "https://github.com/VirtualDrivers/Virtual-Audio-Driver";
const DEFAULT_FOUR_BUS_LABELS: [&str; 4] = ["MIC", "GAME", "CALL", "MUSIC"];

pub(crate) fn virtual_driver_hint(name_lower: &str) -> Option<&'static str> {
    if name_lower.contains("vb-audio")
        || name_lower.contains("vb-cable")
        || name_lower.contains("cable-a")
        || name_lower.contains("cable-b")
        || name_lower.contains("cable-c")
        || name_lower.contains("cable-d")
        || name_lower.contains("cable input")
        || name_lower.contains("cable output")
        || name_lower.contains("hi-fi cable")
    {
        Some("VB-Cable")
    } else if name_lower.contains("soundweave") {
        Some("Soundweave")
    } else if name_lower.contains("steelseries sonar") || name_lower.contains("sonar - ") {
        Some("Sonar")
    } else if name_lower.contains("voicemeeter") {
        Some("Voicemeeter")
    } else if name_lower.contains("patchd") {
        Some("Patchd")
    } else if name_lower.contains("synchronous audio") {
        Some("SAR")
    } else if name_lower.contains("virtual audio cable")
        || (name_lower.contains("line ") && name_lower.contains("virtual"))
    {
        Some("VAC")
    } else if name_lower.contains("virtual audio")
        || name_lower.contains("virtual cable")
        || name_lower.contains("virtual speaker")
        || name_lower.contains("virtual microphone")
        || name_lower.contains("wam cable")
    {
        Some("Virtual")
    } else {
        None
    }
}

fn normalize_cable_pair_key(label: &str) -> (String, String) {
    let lower = label.to_lowercase();
    let mut key = lower
        .replace("input", "")
        .replace("output", "")
        .replace("playback", "")
        .replace("recording", "")
        .replace("16ch", "")
        .replace("(", " ")
        .replace(")", " ")
        .replace('-', " ");
    key = key.split_whitespace().collect::<Vec<_>>().join(" ");
    let pretty = if lower.contains("cable-a") {
        "VB-CABLE A".to_string()
    } else if lower.contains("cable-b") {
        "VB-CABLE B".to_string()
    } else if lower.contains("cable-c") {
        "VB-CABLE C".to_string()
    } else if lower.contains("cable-d") {
        "VB-CABLE D".to_string()
    } else if lower.contains("vb-audio virtual cable")
        || lower.contains("cable input")
        || lower.contains("cable output")
    {
        "VB-CABLE".to_string()
    } else if lower.contains("vaio3") {
        "Voicemeeter VAIO3".to_string()
    } else if lower.contains("aux") && lower.contains("voicemeeter") {
        "Voicemeeter AUX".to_string()
    } else if lower.contains("voicemeeter") {
        "Voicemeeter VAIO".to_string()
    } else if lower.contains("steelseries sonar") || lower.contains("sonar - ") {
        let base = label.split('(').next().unwrap_or(label).trim();
        base.replace("SteelSeries ", "")
    } else {
        let base = label
            .split('(')
            .next()
            .unwrap_or(label)
            .trim()
            .to_string();
        if base.is_empty() {
            label.to_string()
        } else {
            base
        }
    };
    (key, pretty)
}

pub(crate) fn detect_virtual_cables(engine: &AudioEngine) -> Vec<DetectedCablePair> {
    let mut pairs: Vec<DetectedCablePair> = Vec::new();

    for d in &engine.output_devices {
        if d.id == VIRTUAL_SILENT_ID || d.id == DEFAULT_DEVICE_ID {
            continue;
        }
        let lower = d.label.to_lowercase();
        let Some(hint) = virtual_driver_hint(&lower) else {
            continue;
        };
        let (key, name) = normalize_cable_pair_key(&d.label);
        if let Some(p) = pairs.iter_mut().find(|p| p.key == key && p.playback_id.is_none()) {
            p.playback_id = Some(d.id.clone());
        } else {
            pairs.push(DetectedCablePair {
                key,
                name,
                driver_hint: hint,
                playback_id: Some(d.id.clone()),
                recording_id: None,
            });
        }
    }

    for d in &engine.input_devices {
        if d.id == DEFAULT_DEVICE_ID
            || d.id == VIRTUAL_SILENT_ID
            || d.id == VIRTUAL_APP_CAPTURE_ID
            || d.id == TEST_TONE_ID
        {
            continue;
        }
        let lower = d.label.to_lowercase();
        let Some(hint) = virtual_driver_hint(&lower) else {
            continue;
        };
        let (key, name) = normalize_cable_pair_key(&d.label);
        if let Some(p) = pairs.iter_mut().find(|p| p.key == key && p.recording_id.is_none()) {
            p.recording_id = Some(d.id.clone());
        } else {
            pairs.push(DetectedCablePair {
                key,
                name,
                driver_hint: hint,
                playback_id: None,
                recording_id: Some(d.id.clone()),
            });
        }
    }

    pairs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    pairs
}

fn ensure_four_virtual_buses(cfg: &mut AppConfig) -> usize {
    let mut added = 0usize;
    let mut existing = cfg.outputs.iter().filter(|o| o.is_virtual).count();
    while existing < 4 && cfg.outputs.len() < 16 {
        let id = cfg.alloc_id("bus");
        let label = DEFAULT_FOUR_BUS_LABELS
            .get(existing)
            .copied()
            .unwrap_or("BUS")
            .to_string();
        cfg.outputs.push(OutputBus {
            id,
            label,
            is_virtual: true,
            device_id: VIRTUAL_SILENT_ID.to_string(),
            gain_db: 0.0,
            mute: false,
            eq_enabled: true,
            eq_bands: default_eq_bands(),
            dsp: Vec::new(),
        });
        existing += 1;
        added += 1;
    }
    added
}

pub(crate) fn next_free_virtual_cable(
    cfg: &AppConfig,
    engine: &AudioEngine,
) -> Option<(String, String)> {
    let pairs = detect_virtual_cables(engine);
    let used: Vec<&str> = cfg
        .outputs
        .iter()
        .filter(|o| o.is_virtual && o.device_id != VIRTUAL_SILENT_ID)
        .map(|o| o.device_id.as_str())
        .collect();
    pairs.into_iter().find_map(|p| {
        let pid = p.playback_id?;
        if used.iter().any(|u| *u == pid.as_str()) {
            None
        } else {
            Some((pid, p.name))
        }
    })
}

fn auto_pair_virtual_cables(cfg: &mut AppConfig, pairs: &[DetectedCablePair]) -> usize {
    let avail: Vec<String> = pairs
        .iter()
        .filter_map(|p| p.playback_id.clone())
        .collect();
    if avail.is_empty() {
        return 0;
    }
    let mut used: Vec<String> = cfg
        .outputs
        .iter()
        .filter(|o| o.is_virtual && o.device_id != VIRTUAL_SILENT_ID)
        .map(|o| o.device_id.clone())
        .collect();
    let mut linked = 0usize;
    for bus in cfg.outputs.iter_mut().filter(|o| o.is_virtual) {
        if bus.device_id != VIRTUAL_SILENT_ID {
            continue;
        }
        if let Some(next_id) = avail.iter().find(|id| !used.contains(*id)) {
            bus.device_id = next_id.clone();
            used.push(next_id.clone());
            linked += 1;
        }
    }
    linked
}

fn draw_virtual_cables_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    state: &mut SettingsUiState,
    cfg: &mut AppConfig,
    engine: &mut AudioEngine,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    let pairs = detect_virtual_cables(engine);
    let playback_cables_count = pairs.iter().filter(|p| p.playback_id.is_some()).count();
    let bus_indices = cfg.virtual_indices();
    let linked_count = bus_indices
        .iter()
        .filter(|&&i| cfg.outputs[i].device_id != VIRTUAL_SILENT_ID)
        .count();
    let target_slots = bus_indices.len().max(4);
    let badge_txt = format!("{linked_count} / {target_slots} LINKED");
    let mint = tokens.accent_mint;
    let amber = Color32::from_rgb(0xf5, 0x9e, 0x0b);
    let cyan = Color32::from_rgb(0x22, 0xd3, 0xee);

    // ---- Card 1: 4 Virtual Channels & Auto-Pairing ----
    studio_card(
        ui,
        avail_w,
        "Virtual Cables (4 Channels)",
        "Create and link up to 4 virtual BUS channels to VB-Cable, Voicemeeter, or other installed virtual audio drivers.",
        Some(&badge_txt),
        tokens,
        |ui| {
            // Action bar
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                if pill_action_button(
                    ui,
                    "Ensure 4 Virtual Channels",
                    168.0,
                    26.0,
                    true,
                    mint,
                    Color32::from_rgb(0x04, 0x13, 0x0d),
                    tokens,
                )
                .clicked()
                {
                    let added = ensure_four_virtual_buses(cfg);
                    let paired = auto_pair_virtual_cables(cfg, &pairs);
                    state.cable_status_msg = Some(format!(
                        "Ready: {added} virtual channel(s) created, {paired} cable(s) auto-paired."
                    ));
                    out.restart_needed = true;
                }
                if pill_action_button(
                    ui,
                    "Auto-Pair Cables",
                    120.0,
                    26.0,
                    playback_cables_count > 0,
                    cyan,
                    Color32::from_rgb(0x05, 0x16, 0x1a),
                    tokens,
                )
                .clicked()
                {
                    let paired = auto_pair_virtual_cables(cfg, &pairs);
                    state.cable_status_msg = Some(if paired > 0 {
                        format!("Auto-paired {paired} virtual cable(s) to BUS strips.")
                    } else if playback_cables_count == 0 {
                        "No VB-Cable / virtual cable drivers detected yet. Install VB-Cable below and click Refresh.".to_string()
                    } else {
                        "All detected virtual cables are already assigned.".to_string()
                    });
                    if paired > 0 {
                        out.restart_needed = true;
                    }
                }
                if linked_count > 0 && ui.button("Unlink All").clicked() {
                    for bus in cfg.outputs.iter_mut().filter(|o| o.is_virtual) {
                        bus.device_id = VIRTUAL_SILENT_ID.to_string();
                    }
                    state.cable_status_msg = Some("Unlinked all virtual BUS channels.".to_string());
                    out.restart_needed = true;
                }
                if ui.button("↻ Refresh Devices").clicked() {
                    engine.refresh_devices();
                    let found = detect_virtual_cables(engine).len();
                    state.cable_status_msg = Some(format!(
                        "Refreshed audio devices — {found} virtual cable pair(s) detected."
                    ));
                    out.restart_needed = true;
                }
                if ui.button("Sound Panel (mmsys.cpl)").clicked() {
                    crate::apps::open_sound_control_panel();
                }
                if ui.button("App Volume ↗").clicked() {
                    crate::apps::open_windows_app_audio_settings();
                }
            });

            if let Some(msg) = &state.cable_status_msg {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).size(10.0).color(cyan));
            }

            ui.add_space(10.0);

            // 4 (or more) virtual channel rows
            let mut create_one_slot: Option<usize> = None;
            let row_w = ui.available_width();
            for slot in 0..target_slots {
                let col_rgb = bus_rgb(slot);
                let col = rgb(col_rgb);
                let maybe_idx = bus_indices.get(slot).copied();

                egui::Frame::new()
                    .fill(tokens.bg_inset)
                    .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width((row_w - 22.0).max(160.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

                            // Color badge
                            let (br, _) = ui.allocate_exact_size(
                                Vec2::new(22.0, 22.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(br, CornerRadius::same(5), col);
                            ui.painter().text(
                                br.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", slot + 1),
                                FontId::monospace(10.5),
                                Color32::from_rgb(0x09, 0x0d, 0x12),
                            );

                            if let Some(idx) = maybe_idx {
                                let bus = &mut cfg.outputs[idx];
                                let lbl_resp = ui.add_sized(
                                    Vec2::new(78.0, 20.0),
                                    egui::TextEdit::singleline(&mut bus.label)
                                        .clip_text(true)
                                        .text_color(tokens.text_strong)
                                        .font(FontId::monospace(11.0)),
                                );
                                if lbl_resp.changed() {
                                    bus.label = bus.label.to_uppercase();
                                    out.layout_dirty = true;
                                }

                                let is_linked = bus.device_id != VIRTUAL_SILENT_ID;
                                if is_linked {
                                    status_badge_pill(ui, "LINKED", mint, true, tokens);
                                } else {
                                    status_badge_pill(ui, "METER ONLY", amber, false, tokens);
                                }

                                let combo_w = (ui.available_width() - 8.0).clamp(150.0, 340.0);
                                let cur_lbl = engine
                                    .output_devices
                                    .iter()
                                    .find(|d| d.id == bus.device_id)
                                    .map(|d| d.label.as_str())
                                    .unwrap_or("No Cable (Meter Only)");
                                let max_chars = ((combo_w - 22.0) / 6.3).floor().max(8.0) as usize;
                                egui::ComboBox::from_id_salt(("vcable_slot_dev", &bus.id))
                                    .width(combo_w)
                                    .selected_text(
                                        RichText::new(truncate_chars(cur_lbl, max_chars))
                                            .size(10.2),
                                    )
                                    .show_ui(ui, |ui| {
                                        for d in &engine.output_devices {
                                            let is_virt = virtual_driver_hint(&d.label.to_lowercase()).is_some();
                                            let entry_txt = if is_virt {
                                                format!("● {}", d.label)
                                            } else {
                                                d.label.clone()
                                            };
                                            if ui
                                                .selectable_value(
                                                    &mut bus.device_id,
                                                    d.id.clone(),
                                                    entry_txt,
                                                )
                                                .changed()
                                            {
                                                out.restart_needed = true;
                                            }
                                        }
                                    });
                            } else {
                                let suggested = DEFAULT_FOUR_BUS_LABELS
                                    .get(slot)
                                    .copied()
                                    .unwrap_or("BUS");
                                ui.label(
                                    RichText::new(format!("VIRTUAL {suggested}"))
                                        .monospace()
                                        .size(11.0)
                                        .color(tokens.text_weak),
                                );
                                status_badge_pill(ui, "NOT CREATED", tokens.text_weak, false, tokens);
                                if ui.button("+ Create Channel").clicked() {
                                    create_one_slot = Some(slot);
                                }
                            }
                        });
                    });
                ui.add_space(5.0);
            }

            if let Some(slot) = create_one_slot {
                if cfg.outputs.len() < 16 {
                    let id = cfg.alloc_id("bus");
                    let label = DEFAULT_FOUR_BUS_LABELS
                        .get(slot)
                        .copied()
                        .unwrap_or("BUS")
                        .to_string();
                    cfg.outputs.push(OutputBus {
                        id,
                        label,
                        is_virtual: true,
                        device_id: VIRTUAL_SILENT_ID.to_string(),
                        gain_db: 0.0,
                        mute: false,
                        eq_enabled: true,
                        eq_bands: default_eq_bands(),
                        dsp: Vec::new(),
                    });
                    state.cable_status_msg = Some(format!(
                        "Created virtual channel {}.",
                        slot + 1
                    ));
                    out.restart_needed = true;
                }
            }
        },
    );

    ui.add_space(10.0);

    // ---- Card 2: Detected Virtual Cable Drivers ----
    let det_badge = format!("{} DETECTED", pairs.len());
    studio_card(
        ui,
        avail_w,
        "Detected Virtual Cable Pairs",
        "Playback (send from BUS) ↔ Recording (pick in Discord/OBS or add as an INPUT strip).",
        Some(&det_badge),
        tokens,
        |ui| {
            if pairs.is_empty() {
                ui.label(
                    RichText::new("No virtual audio cable drivers detected on this PC yet.")
                        .size(11.0)
                        .color(tokens.text_mid),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "To get 4 real OS-level virtual cables (visible in Windows Sound, Discord, and OBS), install VB-Cable (1 free cable) plus VB-Cable A+B and C+D (+4 cables). Without any driver, you can still use App Lasso (APP) on each input strip to capture apps directly.",
                        )
                        .size(10.0)
                        .color(tokens.text_weak),
                    )
                    .wrap(),
                );
            } else {
                let mut add_input_req: Option<(String, String)> = None;
                for p in &pairs {
                    let row_w = ui.available_width();
                    let linked_bus = p.playback_id.as_ref().and_then(|pid| {
                        cfg.outputs
                            .iter()
                            .find(|o| o.is_virtual && &o.device_id == pid)
                            .map(|o| o.label.clone())
                    });
                    let already_input = p.recording_id.as_ref().is_some_and(|rid| {
                        cfg.inputs.iter().any(|i| &i.device_id == rid)
                    });

                    egui::Frame::new()
                        .fill(tokens.bg_inset)
                        .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width((row_w - 22.0).max(160.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                ui.label(
                                    RichText::new(&p.name)
                                        .size(11.5)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                status_badge_pill(ui, p.driver_hint, cyan, false, tokens);
                                if let Some(b_lbl) = &linked_bus {
                                    status_badge_pill(
                                        ui,
                                        &format!("BUS: {b_lbl}"),
                                        mint,
                                        true,
                                        tokens,
                                    );
                                }
                                if let Some(rec_id) = &p.recording_id {
                                    if !already_input && cfg.inputs.len() < 16 {
                                        if ui.small_button("+ Add as Input").clicked() {
                                            add_input_req = Some((p.name.clone(), rec_id.clone()));
                                        }
                                    } else if already_input {
                                        status_badge_pill(ui, "IN USE", tokens.accent_purple, false, tokens);
                                    }
                                }
                            });
                            ui.add_space(2.0);
                            let pb_txt = p.playback_id.as_deref().unwrap_or("—");
                            let rc_txt = p.recording_id.as_deref().unwrap_or("—");
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("OUT: {pb_txt}  ↔  IN: {rc_txt}"))
                                        .monospace()
                                        .size(9.3)
                                        .color(tokens.text_weak),
                                )
                                .wrap(),
                            );
                        });
                    ui.add_space(5.0);
                }

                if let Some((name, rec_id)) = add_input_req {
                    let id = cfg.alloc_id("in");
                    cfg.inputs.push(InputChannel {
                        id,
                        label: name.to_uppercase(),
                        device_id: rec_id,
                        gain_db: 0.0,
                        mute: false,
                        solo: false,
                        use_fx: true,
                        output_ids: cfg
                            .outputs
                            .iter()
                            .find(|o| !o.is_virtual)
                            .map(|o| vec![o.id.clone()])
                            .unwrap_or_default(),
                        fx: InputFx::default(),
                        dsp: Vec::new(),
                        assigned_apps: Vec::new(),
                    });
                    state.cable_status_msg = Some(format!("Added input strip for {name}."));
                    out.restart_needed = true;
                }
            }
        },
    );

    ui.add_space(10.0);

    // ---- Card 3: Virtual Cable Drivers & Setup Guide ----
    studio_card(
        ui,
        avail_w,
        "Install Virtual Cable Drivers (Soundweave / Sonar / VB-Cable / Open-Source)",
        "Because Windows requires a Microsoft-signed kernel driver for virtual sound devices, install one of these drivers — then clicking + on BUSES auto-binds each cable.",
        Some("OFFICIAL"),
        tokens,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                if pill_action_button(
                    ui,
                    "Soundweave (Free — 4 Cables) ↗",
                    198.0,
                    26.0,
                    true,
                    cyan,
                    Color32::from_rgb(0x05, 0x16, 0x1a),
                    tokens,
                )
                .clicked()
                {
                    open_external_url(SOUNDWEAVE_URL);
                }
                if pill_action_button(
                    ui,
                    "SteelSeries Sonar (Free — 5+ Ch) ↗",
                    214.0,
                    26.0,
                    true,
                    tokens.accent_mint,
                    Color32::from_rgb(0x04, 0x13, 0x0d),
                    tokens,
                )
                .clicked()
                {
                    open_external_url(SONAR_URL);
                }
                if pill_action_button(
                    ui,
                    "VB-Cable (Free + A+B/C+D) ↗",
                    188.0,
                    26.0,
                    true,
                    tokens.accent_purple,
                    Color32::WHITE,
                    tokens,
                )
                .clicked()
                {
                    open_external_url(VB_CABLE_URL);
                }
                if ui.button("Patchd Studio ↗").clicked() {
                    open_external_url(PATCHD_URL);
                }
                if ui.button("Virtual-Audio-Driver (MIT / Signed) ↗").clicked() {
                    open_external_url(VIRTUAL_AUDIO_DRIVER_URL);
                }
            });
            ui.add_space(8.0);
            for step in [
                "1. Install Soundweave (4 free virtual cables), SteelSeries Sonar (5+ free channels), VB-Cable (+ A+B / C+D), Patchd, or the open-source Virtual-Audio-Driver.",
                "2. Click Refresh Devices above — installed cable pairs (Soundweave, Sonar, VB-Cable, Voicemeeter, Patchd, VAC, SAR, WAM) appear automatically.",
                "3. Clicking + on BUSES in the mixer automatically binds the next unused virtual cable. To build your own custom driver, see driver/virtual-cable-starter/.",
            ] {
                ui.add(
                    egui::Label::new(RichText::new(step).size(10.0).color(tokens.text_mid)).wrap(),
                );
                ui.add_space(2.0);
            }
        },
    );
}

fn draw_license_subtab(
    ui: &mut egui::Ui,
    avail_w: f32,
    avail_h: f32,
    cfg: &mut AppConfig,
    tr: &Strings,
    tokens: ThemeTokens,
    out: &mut SettingsOutcome,
) {
    let inner_w = (avail_w - 36.0).max(180.0);
    let card_min_h = (avail_h - 14.0).max(360.0);

    let frame_resp = egui::Frame::new()
        .fill(tokens.bg_card)
        .stroke(Stroke::new(1.0_f32, tokens.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_height((card_min_h - 36.0).max(320.0));
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);

                // ---- Header Row ----
                if inner_w >= 520.0 {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.label(
                                RichText::new(tr.lic_title)
                                    .size(15.0)
                                    .strong()
                                    .color(tokens.text_strong),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Windows Audio Mixer {APP_VERSION} · {REPO_SLUG}"
                                ))
                                .size(10.0)
                                .color(tokens.text_weak),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if pill_action_button(
                                ui,
                                tr.lic_copy,
                                108.0,
                                26.0,
                                false,
                                tokens.accent_purple,
                                Color32::WHITE,
                                tokens,
                            )
                            .clicked()
                            {
                                out.copy_text = Some(MIT_LICENSE_TEXT.to_string());
                            }
                            status_badge_pill(
                                ui,
                                "MIT LICENSE",
                                tokens.accent_purple,
                                true,
                                tokens,
                            );
                        });
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr.lic_title)
                                    .size(14.5)
                                    .strong()
                                    .color(tokens.text_strong),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "Windows Audio Mixer {APP_VERSION} · {REPO_SLUG}"
                                ))
                                .size(9.8)
                                .color(tokens.text_weak),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            status_badge_pill(
                                ui,
                                "MIT LICENSE",
                                tokens.accent_purple,
                                true,
                                tokens,
                            );
                            if ui.button(tr.lic_copy).clicked() {
                                out.copy_text = Some(MIT_LICENSE_TEXT.to_string());
                            }
                        });
                    });
                }

                ui.add_space(14.0);

                // ---- Permissions / Conditions / Limitations Summary Cards ----
                let summary_items: [(&str, &str, Color32); 3] = [
                    (tr.lic_perm_t, tr.lic_perm_b, tokens.accent_mint),
                    (tr.lic_cond_t, tr.lic_cond_b, tokens.accent_secondary),
                    (
                        tr.lic_lim_t,
                        tr.lic_lim_b,
                        Color32::from_rgb(0xf5, 0x9e, 0x0b),
                    ),
                ];

                let draw_summary_card =
                    |ui: &mut egui::Ui, card_w: f32, title: &str, body: &str, accent: Color32| {
                        let cresp = egui::Frame::new()
                            .fill(blend(tokens.bg_inset, accent, 0.05))
                            .stroke(Stroke::new(1.0_f32, accent.linear_multiply(0.35)))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(12, 11))
                            .show(ui, |ui| {
                                let cw = (card_w - 24.0).max(100.0);
                                ui.set_width(cw);
                                ui.set_max_width(cw);
                                ui.set_min_height(52.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let (dr, _) = ui.allocate_exact_size(
                                        Vec2::new(7.0, 12.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(dr.center(), 3.2, accent);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title)
                                                .size(9.5)
                                                .strong()
                                                .color(accent),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.add_space(5.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(body)
                                            .size(10.2)
                                            .color(tokens.text_mid),
                                    )
                                    .wrap(),
                                );
                            });
                        let top_bar = egui::Rect::from_min_size(
                            cresp.response.rect.left_top() + Vec2::new(10.0, 0.0),
                            Vec2::new((cresp.response.rect.width() - 20.0).max(12.0), 2.0),
                        );
                        ui.painter()
                            .rect_filled(top_bar, CornerRadius::same(1), accent.linear_multiply(0.8));
                    };

                if inner_w >= 560.0 {
                    let gap = 10.0;
                    let third_w = ((inner_w - gap * 2.0) / 3.0).floor().max(150.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (title, body, accent) in summary_items {
                            draw_summary_card(ui, third_w, title, body, accent);
                        }
                    });
                } else {
                    for (idx, (title, body, accent)) in summary_items.iter().enumerate() {
                        draw_summary_card(ui, inner_w, title, body, *accent);
                        if idx < 2 {
                            ui.add_space(8.0);
                        }
                    }
                }

                ui.add_space(14.0);

                // ---- Dynamic Full-Height License Document Viewer ----
                let doc_reserved_h = if inner_w >= 560.0 { 255.0 } else { 420.0 };
                let doc_max_h = (card_min_h - doc_reserved_h).max(260.0);

                egui::Frame::new()
                    .fill(tokens.bg_inset)
                    .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.set_max_width(inner_w);

                        // Subtle document header bar
                        egui::Frame::new()
                            .fill(blend(tokens.bg_inset, tokens.bg_strip, 0.7))
                            .corner_radius(CornerRadius {
                                nw: 10,
                                ne: 10,
                                sw: 0,
                                se: 0,
                            })
                            .inner_margin(Margin::symmetric(14, 7))
                            .show(ui, |ui| {
                                ui.set_width((inner_w - 28.0).max(120.0));
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("LICENSE.TXT")
                                            .monospace()
                                            .size(9.5)
                                            .strong()
                                            .color(tokens.text_mid),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new("OPEN SOURCE · MIT")
                                                    .monospace()
                                                    .size(8.8)
                                                    .color(tokens.text_weak),
                                            );
                                        },
                                    );
                                });
                            });

                        let (sep_r, _) = ui.allocate_exact_size(
                            Vec2::new(inner_w, 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(sep_r, CornerRadius::ZERO, tokens.border_soft);

                        egui::Frame::new()
                            .inner_margin(Margin::symmetric(18, 16))
                            .show(ui, |ui| {
                                let lw = (inner_w - 36.0).max(120.0);
                                ui.set_width(lw);
                                ui.set_max_width(lw);
                                egui::ScrollArea::vertical()
                                    .id_salt("license_text_scroll")
                                    .max_height(doc_max_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(MIT_LICENSE_TEXT)
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(tokens.text_mid),
                                            )
                                            .wrap(),
                                        );
                                    });
                            });
                    });

                ui.add_space(14.0);

                // ---- Footer Acknowledgement Bar ----
                egui::Frame::new()
                    .fill(blend(
                        tokens.bg_inset,
                        if cfg.license_accepted {
                            tokens.accent_mint
                        } else {
                            tokens.accent_purple
                        },
                        0.06,
                    ))
                    .stroke(Stroke::new(
                        1.0_f32,
                        if cfg.license_accepted {
                            tokens.accent_mint.linear_multiply(0.35)
                        } else {
                            tokens.border_soft
                        },
                    ))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(14, 11))
                    .show(ui, |ui| {
                        let fw = (inner_w - 28.0).max(120.0);
                        ui.set_width(fw);
                        ui.set_max_width(fw);
                        if fw >= 420.0 {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new(tr.lic_ack_t)
                                            .size(11.5)
                                            .strong()
                                            .color(tokens.text_strong),
                                    );
                                    ui.label(
                                        RichText::new(tr.lic_ack_b)
                                            .size(9.8)
                                            .color(tokens.text_weak),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if cfg.license_accepted {
                                        status_badge_pill(
                                            ui,
                                            tr.lic_accepted,
                                            tokens.accent_mint,
                                            true,
                                            tokens,
                                        );
                                    } else if pill_action_button(
                                        ui,
                                        tr.lic_accept,
                                        124.0,
                                        28.0,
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
                        } else {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr.lic_ack_t)
                                            .size(11.5)
                                            .strong()
                                            .color(tokens.text_strong),
                                    )
                                    .wrap(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(tr.lic_ack_b)
                                            .size(9.8)
                                            .color(tokens.text_weak),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(4.0);
                                if cfg.license_accepted {
                                    status_badge_pill(
                                        ui,
                                        tr.lic_accepted,
                                        tokens.accent_mint,
                                        true,
                                        tokens,
                                    );
                                } else if pill_action_button(
                                    ui,
                                    tr.lic_accept,
                                    124.0_f32.min(fw),
                                    28.0,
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
                        }
                    });
            });
        });
    paint_glass_sheen(ui.painter(), frame_resp.response.rect, tokens);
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
    let inner_w = (width - 28.0).max(160.0);
    let resp = egui::Frame::new()
        .fill(tokens.bg_card)
        .stroke(Stroke::new(1.0_f32, tokens.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(title)
                                .size(12.5)
                                .strong()
                                .color(tokens.text_strong),
                        )
                        .wrap(),
                    );
                    if let Some(b) = badge {
                        status_badge_pill(ui, b, tokens.accent_purple, false, tokens);
                    }
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(subtitle)
                            .size(9.5)
                            .color(tokens.text_weak),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);
                add_contents(ui);
            });
        });
    paint_glass_sheen(ui.painter(), resp.response.rect, tokens);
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
        let text_w = (ui.available_width() - 48.0).max(80.0);
        ui.allocate_ui_with_layout(
            Vec2::new(text_w, 0.0),
            egui::Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.set_max_width(text_w);
                ui.add(
                    egui::Label::new(
                        RichText::new(title)
                            .size(10.8)
                            .strong()
                            .color(tokens.text_strong),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(RichText::new(subtitle).size(9.3).color(tokens.text_weak))
                        .wrap(),
                );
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
    Vec::new()
}

fn sync_os_startup(enabled: bool) {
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

fn open_external_url(url: &str) {
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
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

    let raw_out = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "Invoke-RestMethod -Headers @{{'User-Agent'='WindowsAudioMixer'}} -Uri '{url}' | ConvertTo-Json -Depth 4"
            ),
        ])
        .output();

    let Ok(out) = raw_out else {
        return UpdateCheckResult {
            latest_tag: None,
            notes: format!("Unable to query GitHub releases; local build {APP_VERSION} is active."),
            checked_at,
            update_available: false,
            offline: true,
        };
    };

    if !out.status.success() {
        return UpdateCheckResult {
            latest_tag: Some(APP_VERSION.to_string()),
            notes: format!("No published GitHub releases found yet; local build {APP_VERSION} is current."),
            checked_at,
            update_available: false,
            offline: false,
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
                offline: false,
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
            offline: false,
        }
    } else {
        UpdateCheckResult {
            latest_tag: Some(APP_VERSION.to_string()),
            notes: format!("No published GitHub releases found yet; local build {APP_VERSION} is current."),
            checked_at,
            update_available: false,
            offline: false,
        }
    }
}
