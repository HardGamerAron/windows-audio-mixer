use crate::audio::{DeviceEntry, MeterBank};
use crate::dsp_ui::{dsp_rack, sidechain_sources, DspUi};
use crate::i18n::Strings;
use crate::model::{
    bus_rgb, config_path, default_eq_bands, gain_to_db, hardware_rgb, load_config, save_config,
    AppConfig, HotkeyAction, InputChannel, InputFx, OutputBus, Skin, UpdateSchedule,
    DEFAULT_DEVICE_ID, VIRTUAL_APP_CAPTURE_ID, VIRTUAL_SILENT_ID,
};
use crate::settings_ui::{
    draw_settings_view, next_free_virtual_cable, SettingsSubTab, SettingsUiState,
};
use crate::ui_widgets::{
    app_lasso_button, blend, bottom_dsp_pill, build_glass_backdrop_image,
    empty_section_placeholder, fx_patch_button, header_sep_dot, header_telemetry_button,
    paint_glass_backdrop_texture, paint_glass_sheen, paint_mute_glow, pill_action_button,
    purple_tab_pill, rgb, rgba, section_divider_handle, section_header_stepper, send_pill_button,
    status_badge_pill, strip_resize_edge, studio_fader, subtle_close_button, top_tab_pill,
    truncate_chars, window_control_button, ThemeTokens, WinBtnKind,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Pos2, RichText, Stroke, StrokeKind, Vec2};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Mixer,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderPopup {
    None,
    Clock,
    HwLatency,
    BusLatency,
}

#[derive(Clone)]
enum ModalTarget {
    InputDsp(String),
    BusDsp(String),
}

#[derive(Clone)]
enum PendingDelete {
    Input { id: String, label: String },
    Bus { id: String, label: String },
}

/// Snapshot of latency figures (ms) shown in the header telemetry popups.
type LatencyStats = (f32, f32, f32, f32, f32, Vec<(String, f32)>, Vec<(String, f32)>);

pub struct MixerApp {
    config: AppConfig,
    engine: crate::audio::AudioEngine,
    tab: ActiveTab,
    header_popup: HeaderPopup,
    popup_anchor_x: f32,
    modal: Option<ModalTarget>,
    pending_delete: Option<PendingDelete>,
    dirty_since: Option<Instant>,
    watcher_stop: Arc<AtomicBool>,
    smart_idle_flag: Arc<AtomicBool>,
    meter_fps_flag: Arc<AtomicU32>,
    backdrop_cache: Option<(Skin, egui::TextureHandle)>,
    dsp_ui: DspUi,
    settings_ui: SettingsUiState,
    base_ppp: Option<f32>,
    startup_pending_until: Option<Instant>,
    tray_mode: bool,
    tray_hidden: bool,
    tray: crate::tray::TrayHandle,
    last_window_size: Vec2,
    app_assign_ch: Option<String>,
    running_apps: Vec<crate::apps::RunningApp>,
    app_search: String,
    cable_notice: Option<(String, bool)>, // (message, missing_driver)
}

impl MixerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut config = load_config();
        // Keep dark_mode flag synchronized with skin
        config.dark_mode = config.skin.is_dark();

        let mut engine = crate::audio::AudioEngine::new();
        let mut startup_pending_until = None;
        if config.auto_start_engine {
            if config.startup_delay_secs == 0 {
                engine.start(&config);
            } else {
                startup_pending_until =
                    Some(Instant::now() + Duration::from_secs(u64::from(config.startup_delay_secs)));
            }
        }
        apply_visuals(&cc.egui_ctx, config.skin, config.glass_opacity);

        let mut settings_ui = SettingsUiState::default();
        if config.update_schedule == UpdateSchedule::Startup {
            settings_ui.trigger_update_check(&config);
        }

        let init_tr = Strings::for_lang(config.language);
        let tray = crate::tray::TrayHandle::spawn(
            cc.egui_ctx.clone(),
            include_bytes!("../assets/icon_64.rgba"),
            init_tr.tray_restore,
            init_tr.tray_exit,
        );
        let start_hidden = config.start_minimized_to_tray;
        if start_hidden {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Background wake thread: stops GPU redraws completely (0% GPU) when audio is silent.
        let watcher_stop = Arc::new(AtomicBool::new(false));
        let smart_idle_flag = Arc::new(AtomicBool::new(config.smart_idle));
        let meter_fps_flag = Arc::new(AtomicU32::new(config.effective_meter_fps()));

        let w_stop = watcher_stop.clone();
        let w_smart = smart_idle_flag.clone();
        let w_fps = meter_fps_flag.clone();
        let w_running = engine.running_flag.clone();
        let w_peak = engine.meters.global_max_peak.clone();
        let w_ctx = cc.egui_ctx.clone();

        let _ = std::thread::Builder::new()
            .name("meter-wake".to_string())
            .spawn(move || {
                let mut was_active = false;
                while !w_stop.load(Ordering::Relaxed) {
                    if !w_running.load(Ordering::Relaxed) {
                        was_active = false;
                        std::thread::sleep(Duration::from_millis(200));
                        continue;
                    }

                    let peak = f32::from_bits(w_peak.load(Ordering::Relaxed));
                    let smart = w_smart.load(Ordering::Relaxed);
                    let fps = w_fps.load(Ordering::Relaxed).clamp(10, 60);
                    let active_ms = (1000 / fps).max(16) as u64;

                    if peak > 0.0004 {
                        was_active = true;
                        w_ctx.request_repaint();
                        std::thread::sleep(Duration::from_millis(active_ms));
                    } else if was_active {
                        was_active = false;
                        w_ctx.request_repaint();
                        std::thread::sleep(Duration::from_millis(75));
                    } else if !smart {
                        w_ctx.request_repaint();
                        std::thread::sleep(Duration::from_millis(active_ms));
                    } else {
                        std::thread::sleep(Duration::from_millis(60));
                    }
                }
            });

        Self {
            config,
            engine,
            tab: ActiveTab::Mixer,
            header_popup: HeaderPopup::None,
            popup_anchor_x: 120.0,
            modal: None,
            pending_delete: None,
            dirty_since: None,
            watcher_stop,
            smart_idle_flag,
            meter_fps_flag,
            backdrop_cache: None,
            dsp_ui: DspUi::default(),
            settings_ui,
            base_ppp: None,
            startup_pending_until,
            tray_mode: false,
            tray_hidden: start_hidden,
            tray,
            last_window_size: Vec2::new(1380.0, 820.0),
            app_assign_ch: None,
            running_apps: Vec::new(),
            app_search: String::new(),
            cable_notice: None,
        }
    }

    fn sync_watcher_flags(&self) {
        self.smart_idle_flag
            .store(self.config.smart_idle, Ordering::Relaxed);
        self.meter_fps_flag
            .store(self.config.effective_meter_fps(), Ordering::Relaxed);
    }

    fn mark_dirty(&mut self) {
        self.engine.sync_params(&self.config);
        self.sync_watcher_flags();
        self.dirty_since = Some(Instant::now());
    }

    fn mark_layout_dirty(&mut self) {
        self.sync_watcher_flags();
        self.dirty_since = Some(Instant::now());
    }

    fn restart_engine_if_running(&mut self) {
        if self.engine.running {
            self.engine.start(&self.config);
        } else {
            self.engine.sync_params(&self.config);
        }
        self.sync_watcher_flags();
        self.dirty_since = Some(Instant::now());
    }

    fn maybe_flush_save(&mut self) {
        if let Some(t) = self.dirty_since {
            if t.elapsed() >= Duration::from_millis(450) {
                save_config(&self.config);
                self.dirty_since = None;
            }
        }
    }

    fn exit_tray_mode(&mut self, ctx: &egui::Context) {
        if self.tray_mode {
            self.tray_mode = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(640.0, 460.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(self.last_window_size));
        }
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.tray_mode = false;
        self.header_popup = HeaderPopup::None;
        if self.tray.is_active() {
            self.tray_hidden = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    fn restore_from_tray(&mut self, ctx: &egui::Context) {
        self.tray_hidden = false;
        self.tray_mode = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn process_hotkeys(&mut self, ctx: &egui::Context) {
        if !self.config.enable_hotkeys
            || self.settings_ui.recording_hotkey.is_some()
            || ctx.wants_keyboard_input()
        {
            return;
        }
        let bindings = self.config.hotkeys.clone();
        let mut triggered: Vec<HotkeyAction> = Vec::new();
        ctx.input(|i| {
            for b in &bindings {
                if !b.shortcut.is_empty() && shortcut_pressed(i, &b.shortcut) {
                    triggered.push(b.action);
                }
            }
        });
        for action in triggered {
            match action {
                HotkeyAction::ToggleEngine => {
                    if self.engine.running {
                        self.engine.stop();
                    } else {
                        self.engine.start(&self.config);
                    }
                }
                HotkeyAction::MuteMaster => {
                    let any_unmuted = self
                        .config
                        .outputs
                        .iter()
                        .any(|o| !o.is_virtual && !o.mute);
                    for o in &mut self.config.outputs {
                        if !o.is_virtual {
                            o.mute = any_unmuted;
                        }
                    }
                    self.mark_dirty();
                }
                HotkeyAction::MasterVolUp => {
                    for o in &mut self.config.outputs {
                        if !o.is_virtual {
                            o.gain_db = (o.gain_db + 1.5).clamp(-60.0, 12.0);
                        }
                    }
                    self.mark_dirty();
                }
                HotkeyAction::MasterVolDown => {
                    for o in &mut self.config.outputs {
                        if !o.is_virtual {
                            o.gain_db = (o.gain_db - 1.5).clamp(-60.0, 12.0);
                        }
                    }
                    self.mark_dirty();
                }
                HotkeyAction::MuteInput1 => {
                    if let Some(ch) = self.config.inputs.first_mut() {
                        ch.mute = !ch.mute;
                        self.mark_dirty();
                    }
                }
                HotkeyAction::BypassInput1Fx => {
                    if let Some(ch) = self.config.inputs.first_mut() {
                        ch.use_fx = !ch.use_fx;
                        self.mark_dirty();
                    }
                }
                HotkeyAction::ToggleTray => {
                    if self.tray_hidden || self.tray_mode {
                        self.restore_from_tray(ctx);
                    } else {
                        self.hide_to_tray(ctx);
                    }
                }
            }
        }
    }

    fn compute_latency_stats(&self) -> LatencyStats {
        let live = self.engine.running;
        let engine_ms = if live {
            self.engine.measured_engine_ms()
        } else {
            0.0
        };
        let output_ms = if live {
            self.engine.nominal_buffer_ms()
        } else {
            0.0
        };
        let dsp_ms = if live {
            self.engine.measured_dsp_ms()
        } else {
            0.0
        };

        let hw_rows: Vec<(String, f32)> = self
            .config
            .hardware_indices()
            .into_iter()
            .map(|idx| {
                let b = &self.config.outputs[idx];
                let ms = if live { engine_ms + output_ms } else { 0.0 };
                (b.label.clone(), ms)
            })
            .collect();
        let hw_total_ms = if live { engine_ms + output_ms } else { 0.0 };

        let bus_rows: Vec<(String, f32)> = self
            .config
            .virtual_indices()
            .into_iter()
            .map(|idx| {
                let b = &self.config.outputs[idx];
                let has_fx = !b.dsp.is_empty()
                    || self
                        .config
                        .inputs
                        .iter()
                        .any(|ch| ch.use_fx && ch.output_ids.iter().any(|id| id == &b.id));
                let fx_part = if has_fx { dsp_ms } else { 0.0 };
                let ms = if live {
                    engine_ms + fx_part + output_ms
                } else {
                    0.0
                };
                (b.label.clone(), ms)
            })
            .collect();
        let bus_total_ms = bus_rows
            .iter()
            .map(|(_, ms)| *ms)
            .fold(if live { engine_ms + output_ms } else { 0.0 }, f32::max);
        let bus_fx_ms = if live {
            (bus_total_ms - engine_ms - output_ms).max(0.0)
        } else {
            0.0
        };

        (
            engine_ms,
            output_ms,
            bus_fx_ms,
            hw_total_ms,
            bus_total_ms,
            hw_rows,
            bus_rows,
        )
    }

    fn handle_window_resize(&self, ctx: &egui::Context) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if is_maximized || self.modal.is_some() || self.pending_delete.is_some() {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let rect = ctx.screen_rect();
        let edge = 4.0_f32;
        let corner = 10.0_f32;

        // Avoid interfering with top-right window control buttons
        let in_caption_btns = pos.y < rect.top() + 38.0 && pos.x > rect.right() - 132.0;
        let near_left = pos.x <= rect.left() + edge;
        let near_right = pos.x >= rect.right() - edge;
        let near_top = pos.y <= rect.top() + 3.0 && !in_caption_btns;
        let near_bottom = pos.y >= rect.bottom() - edge;

        let dir = if pos.x <= rect.left() + corner && pos.y <= rect.top() + corner && !in_caption_btns
        {
            if near_left || near_top {
                Some(egui::ResizeDirection::NorthWest)
            } else {
                None
            }
        } else if pos.x >= rect.right() - corner && pos.y >= rect.bottom() - corner {
            Some(egui::ResizeDirection::SouthEast)
        } else if pos.x <= rect.left() + corner && pos.y >= rect.bottom() - corner {
            Some(egui::ResizeDirection::SouthWest)
        } else if pos.x >= rect.right() - corner && pos.y <= rect.top() + 3.0 {
            Some(egui::ResizeDirection::NorthEast)
        } else if near_left {
            Some(egui::ResizeDirection::West)
        } else if near_right && !in_caption_btns {
            Some(egui::ResizeDirection::East)
        } else if near_top {
            Some(egui::ResizeDirection::North)
        } else if near_bottom {
            Some(egui::ResizeDirection::South)
        } else {
            None
        };

        if let Some(d) = dir {
            let icon = match d {
                egui::ResizeDirection::North | egui::ResizeDirection::South => {
                    egui::CursorIcon::ResizeVertical
                }
                egui::ResizeDirection::East | egui::ResizeDirection::West => {
                    egui::CursorIcon::ResizeHorizontal
                }
                egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                    egui::CursorIcon::ResizeNwSe
                }
                egui::ResizeDirection::NorthEast | egui::ResizeDirection::SouthWest => {
                    egui::CursorIcon::ResizeNeSw
                }
            };
            ctx.set_cursor_icon(icon);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }

    fn draw_top_bar(&mut self, ctx: &egui::Context, tr: &Strings, tokens: ThemeTokens) {
        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let win_w = ctx.screen_rect().width();
        let show_path = self.config.show_signal_path_hint && win_w >= 1080.0;
        let show_native = win_w >= 940.0;
        let show_clock = win_w >= 840.0;
        let show_sr = win_w >= 720.0;
        let show_latencies = win_w >= 600.0;
        let show_status = win_w >= 500.0;

        let live = self.engine.running;
        let (_engine_ms, _output_ms, _bus_fx_ms, hw_total_ms, bus_total_ms, _hw_rows, _bus_rows) =
            self.compute_latency_stats();

        let panel_resp = egui::TopBottomPanel::top("top_nav")
            .exact_height(38.0)
            .frame(egui::Frame::new().fill(tokens.bg_topbar).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(10.0);

                    if top_tab_pill(ui, tr.tab_mixer, self.tab == ActiveTab::Mixer, tokens)
                        .clicked()
                    {
                        self.tab = ActiveTab::Mixer;
                        self.header_popup = HeaderPopup::None;
                    }
                    if purple_tab_pill(
                        ui,
                        tr.tab_settings,
                        self.tab == ActiveTab::Settings,
                        26.0,
                        tokens,
                    )
                    .clicked()
                    {
                        self.tab = ActiveTab::Settings;
                        self.header_popup = HeaderPopup::None;
                    }
                    if show_native {
                        status_badge_pill(ui, "NATIVE", tokens.accent_purple, false, tokens);
                    }

                    if show_path {
                        ui.add_space(4.0);
                        let hw_cnt = self.config.hardware_indices().len();
                        let bus_cnt = self.config.virtual_indices().len();
                        ui.label(
                            RichText::new(format!(
                                "{} IN → {} HW · {} BUS",
                                self.config.inputs.len(),
                                hw_cnt,
                                bus_cnt
                            ))
                            .monospace()
                            .size(9.5)
                            .color(tokens.text_weak),
                        );
                    }

                    if show_status {
                        ui.add_space(6.0);
                        let (sep_r, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 16.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(sep_r, CornerRadius::ZERO, tokens.border_soft);
                        ui.add_space(6.0);
                    }

                    let mut need_dot = false;

                    // ---- MASTER CLOCK ⌄ · 48 KHZ · HW XX.X MS   BUS XX.X MS · ● ONLINE ----
                    if show_clock {
                        let clock_resp = header_telemetry_button(
                            ui,
                            tr.master_clock,
                            true,
                            None,
                            self.header_popup == HeaderPopup::Clock,
                            tokens.text_mid,
                            tokens,
                        );
                        if clock_resp.clicked() {
                            if self.header_popup == HeaderPopup::Clock {
                                self.header_popup = HeaderPopup::None;
                            } else {
                                self.header_popup = HeaderPopup::Clock;
                                self.popup_anchor_x = clock_resp.rect.left();
                            }
                        }
                        need_dot = true;
                    }

                    if show_sr {
                        if need_dot {
                            header_sep_dot(ui, tokens);
                        }
                        let sr_hz = self.engine.active_sample_rate;
                        let sr_txt = if sr_hz.is_multiple_of(1000) {
                            format!("{} KHZ", sr_hz / 1000)
                        } else {
                            format!("{:.1} KHZ", sr_hz as f32 / 1000.0)
                        };
                        let sr_resp = header_telemetry_button(
                            ui,
                            &sr_txt,
                            false,
                            None,
                            false,
                            tokens.text_strong,
                            tokens,
                        );
                        if sr_resp.clicked() {
                            if self.header_popup == HeaderPopup::Clock {
                                self.header_popup = HeaderPopup::None;
                            } else {
                                self.header_popup = HeaderPopup::Clock;
                                self.popup_anchor_x = sr_resp.rect.left();
                            }
                        }
                        need_dot = true;
                    }

                    if show_latencies {
                        if need_dot {
                            header_sep_dot(ui, tokens);
                        }
                        let hw_txt = if live {
                            format!("{} {hw_total_ms:.1} MS", tr.hw_label)
                        } else {
                            format!("{} — MS", tr.hw_label)
                        };
                        let hw_resp = header_telemetry_button(
                            ui,
                            &hw_txt,
                            false,
                            None,
                            self.header_popup == HeaderPopup::HwLatency,
                            if live {
                                tokens.text_strong
                            } else {
                                tokens.text_weak
                            },
                            tokens,
                        );
                        if hw_resp.clicked() {
                            if self.header_popup == HeaderPopup::HwLatency {
                                self.header_popup = HeaderPopup::None;
                            } else {
                                self.header_popup = HeaderPopup::HwLatency;
                                self.popup_anchor_x = hw_resp.rect.left();
                            }
                        }

                        ui.add_space(4.0);

                        let bus_txt = if live {
                            format!("{} {bus_total_ms:.1} MS", tr.bus_label)
                        } else {
                            format!("{} — MS", tr.bus_label)
                        };
                        let bus_resp = header_telemetry_button(
                            ui,
                            &bus_txt,
                            false,
                            None,
                            self.header_popup == HeaderPopup::BusLatency,
                            if live {
                                tokens.text_strong
                            } else {
                                tokens.text_weak
                            },
                            tokens,
                        );
                        if bus_resp.clicked() {
                            if self.header_popup == HeaderPopup::BusLatency {
                                self.header_popup = HeaderPopup::None;
                            } else {
                                self.header_popup = HeaderPopup::BusLatency;
                                self.popup_anchor_x = bus_resp.rect.left();
                            }
                        }
                        need_dot = true;
                    }

                    if show_status {
                        if need_dot {
                            header_sep_dot(ui, tokens);
                        }
                        let status_col = if live {
                            tokens.accent_mint
                        } else {
                            tokens.text_weak
                        };
                        let status_lbl = if live { tr.online } else { tr.offline };
                        let status_tip = if live { tr.stop } else { tr.start };
                        if header_telemetry_button(
                            ui,
                            status_lbl,
                            false,
                            Some(status_col),
                            false,
                            if live {
                                tokens.text_strong
                            } else {
                                tokens.text_weak
                            },
                            tokens,
                        )
                        .on_hover_text(status_tip)
                        .clicked()
                        {
                            if live {
                                self.engine.stop();
                            } else {
                                self.engine.start(&self.config);
                            }
                        }
                    }

                    // ---- RIGHT GROUP: Theme · Gear · | · Min · Max/Restore · Close + middle drag area ----
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;

                        if window_control_button(ui, WinBtnKind::Close, tr.win_close, tokens)
                            .clicked()
                        {
                            self.hide_to_tray(ctx);
                        }
                        let max_kind = if is_maximized {
                            WinBtnKind::Restore
                        } else {
                            WinBtnKind::Maximize
                        };
                        let max_tip = if is_maximized {
                            tr.win_restore
                        } else {
                            tr.win_maximize
                        };
                        if window_control_button(ui, max_kind, max_tip, tokens).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }
                        if window_control_button(ui, WinBtnKind::Minimize, tr.win_minimize, tokens)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        ui.add_space(4.0);
                        let (rsep, _) =
                            ui.allocate_exact_size(Vec2::new(1.0, 16.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rsep, CornerRadius::ZERO, tokens.border_soft);
                        ui.add_space(6.0);

                        // Empty draggable title-bar spacer filling all remaining space
                        let drag_w = ui.available_width();
                        if drag_w > 6.0 {
                            let (_, drag_resp) = ui.allocate_exact_size(
                                Vec2::new(drag_w, 38.0),
                                egui::Sense::click_and_drag(),
                            );
                            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                            if drag_resp.double_clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
                                    !is_maximized,
                                ));
                            }
                        }
                    });
                });
            });

        // Subtle crisp 1px bottom hairline divider under custom title bar
        let bar_rect = panel_resp.response.rect;
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("top_bar_hairline"),
        ))
        .line_segment(
            [
                Pos2::new(bar_rect.left(), bar_rect.bottom()),
                Pos2::new(bar_rect.right(), bar_rect.bottom()),
            ],
            Stroke::new(1.0_f32, tokens.border_soft),
        );
    }

    fn draw_header_popup(&mut self, ctx: &egui::Context, tr: &Strings, tokens: ThemeTokens) {
        if self.header_popup == HeaderPopup::None {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.header_popup = HeaderPopup::None;
            return;
        }

        let (engine_ms, output_ms, bus_fx_ms, hw_total_ms, bus_total_ms, hw_rows, bus_rows) =
            self.compute_latency_stats();

        let screen = ctx.screen_rect();
        let base_popup_w = match self.header_popup {
            HeaderPopup::Clock => 270.0_f32,
            HeaderPopup::HwLatency | HeaderPopup::BusLatency => 296.0_f32,
            HeaderPopup::None => return,
        };
        let popup_w = base_popup_w.min((screen.width() - 16.0).max(220.0));
        let x = self
            .popup_anchor_x
            .clamp(screen.left() + 8.0, (screen.right() - popup_w - 8.0).max(8.0));
        let pos = Pos2::new(x, screen.top() + 42.0);
        let max_popup_h = (screen.height() - 64.0).max(160.0);

        let mut restart_needed = false;
        let area_resp = egui::Area::new(egui::Id::new("header_telemetry_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let frame_resp = egui::Frame::new()
                    .fill(tokens.bg_card)
                    .stroke(Stroke::new(1.0_f32, tokens.border))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, if tokens.dark { 130 } else { 40 }),
                    })
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width((popup_w - 28.0).max(180.0));
                        egui::ScrollArea::vertical()
                            .max_height(max_popup_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                        match self.header_popup {
                            HeaderPopup::Clock => {
                                ui.label(
                                    RichText::new(tr.master_clock)
                                        .monospace()
                                        .size(10.5)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.add_space(10.0);

                                ui.label(
                                    RichText::new(tr.sample_rate)
                                        .size(10.0)
                                        .color(tokens.text_weak),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                    for (val, lbl) in [
                                        (0u32, tr.sys_default),
                                        (44_100, "44.1 kHz"),
                                        (48_000, "48 kHz"),
                                        (96_000, "96 kHz"),
                                    ] {
                                        let active = self.config.sample_rate == val;
                                        if pill_action_button(
                                            ui,
                                            lbl,
                                            if val == 0 { 112.0 } else { 64.0 },
                                            23.0,
                                            active,
                                            tokens.accent_mint,
                                            Color32::from_rgb(0x04, 0x13, 0x0d),
                                            tokens,
                                        )
                                        .clicked()
                                        {
                                            self.config.sample_rate = val;
                                            restart_needed = true;
                                        }
                                    }
                                });

                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(tr.buffer_size)
                                        .size(10.0)
                                        .color(tokens.text_weak),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                    for (val, lbl) in [
                                        (0u32, tr.sys_default),
                                        (128, "128"),
                                        (256, "256"),
                                        (512, "512"),
                                        (1024, "1024"),
                                    ] {
                                        let active = self.config.buffer_size == val;
                                        if pill_action_button(
                                            ui,
                                            lbl,
                                            if val == 0 { 112.0 } else { 52.0 },
                                            23.0,
                                            active,
                                            tokens.accent_mint,
                                            Color32::from_rgb(0x04, 0x13, 0x0d),
                                            tokens,
                                        )
                                        .clicked()
                                        {
                                            self.config.buffer_size = val;
                                            restart_needed = true;
                                        }
                                    }
                                });

                                ui.add_space(10.0);
                                let nom_ms = self.engine.nominal_buffer_ms();
                                ui.label(
                                    RichText::new(format!(
                                        "{}: {nom_ms:.1} ms ({} smp)",
                                        tr.est_latency, self.engine.active_buffer_size
                                    ))
                                    .monospace()
                                    .size(9.8)
                                    .color(tokens.text_weak),
                                );
                            }
                            HeaderPopup::HwLatency => {
                                ui.label(
                                    RichText::new(tr.hw_latency_title)
                                        .monospace()
                                        .size(10.5)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.add_space(8.0);

                                latency_kv_row(ui, tr.total, hw_total_ms, true, tokens);
                                latency_kv_row(ui, tr.mixer_engine, engine_ms, false, tokens);
                                latency_kv_row(ui, tr.audio_output, output_ms, false, tokens);

                                if !hw_rows.is_empty() {
                                    ui.add_space(6.0);
                                    let (lr, _) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 1.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(lr, CornerRadius::ZERO, tokens.border_soft);
                                    ui.add_space(6.0);

                                    for (name, ms) in &hw_rows {
                                        latency_kv_row(ui, name, *ms, false, tokens);
                                    }
                                }

                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(tr.hw_latency_note)
                                        .size(10.0)
                                        .color(tokens.text_weak),
                                );
                            }
                            HeaderPopup::BusLatency => {
                                ui.label(
                                    RichText::new(tr.bus_latency_title)
                                        .monospace()
                                        .size(10.5)
                                        .strong()
                                        .color(tokens.text_strong),
                                );
                                ui.add_space(8.0);

                                latency_kv_row(ui, tr.total, bus_total_ms, true, tokens);
                                latency_kv_row(ui, tr.mixer_engine, engine_ms, false, tokens);
                                latency_kv_row(ui, tr.dsp_fx, bus_fx_ms, false, tokens);
                                latency_kv_row(ui, tr.virtual_bus, output_ms, false, tokens);

                                if !bus_rows.is_empty() {
                                    ui.add_space(6.0);
                                    let (lr, _) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 1.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(lr, CornerRadius::ZERO, tokens.border_soft);
                                    ui.add_space(6.0);

                                    for (name, ms) in &bus_rows {
                                        latency_kv_row(ui, name, *ms, false, tokens);
                                    }
                                }

                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(tr.bus_latency_note)
                                        .size(10.0)
                                        .color(tokens.text_weak),
                                );
                            }
                            HeaderPopup::None => {}
                        }
                        });
                    });
                paint_glass_sheen(ui.painter(), frame_resp.response.rect, tokens);
            });

        if restart_needed {
            self.restart_engine_if_running();
        }

        // Dismiss on click outside both popup card and top bar
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(p) && p.y > screen.top() + 38.0 {
                    self.header_popup = HeaderPopup::None;
                }
            }
        }
    }

    fn draw_mixer(&mut self, ui: &mut egui::Ui, tr: &Strings, tokens: ThemeTokens) {
        if let Some(err) = &self.engine.last_error {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 32))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xef, 0x44, 0x44)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(err).color(Color32::from_rgb(0xfc, 0xa5, 0xa5)));
                });
            ui.add_space(6.0);
        }

        if let Some((notice, needs_setup)) = self.cable_notice.clone() {
            let accent = if needs_setup {
                Color32::from_rgb(0x22, 0xd3, 0xee)
            } else {
                tokens.accent_mint
            };
            let mut dismiss = false;
            let mut open_cables = false;
            egui::Frame::new()
                .fill(accent.linear_multiply(if tokens.dark { 0.14 } else { 0.12 }))
                .stroke(Stroke::new(1.0_f32, accent.linear_multiply(0.55)))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                        ui.label(RichText::new(&notice).size(10.5).color(tokens.text_strong));
                        if needs_setup
                            && pill_action_button(
                                ui,
                                "Set up Cables",
                                98.0,
                                21.0,
                                true,
                                accent,
                                Color32::from_rgb(0x05, 0x16, 0x1a),
                                tokens,
                            )
                            .clicked()
                        {
                            open_cables = true;
                        }
                        if subtle_close_button(ui, "Dismiss", tokens).clicked() {
                            dismiss = true;
                        }
                    });
                });
            ui.add_space(6.0);
            if open_cables {
                self.tab = ActiveTab::Settings;
                self.settings_ui.sub_tab = SettingsSubTab::VirtualCables;
                self.cable_notice = None;
            } else if dismiss {
                self.cable_notice = None;
            }
        }

        let avail_w = ui.available_width().max(520.0);
        let total_h = ui.available_height().max(260.0);
        let strip_h = (total_h - 34.0).max(230.0);

        let hw_indices = self.config.hardware_indices();
        let bus_indices = self.config.virtual_indices();
        let hw_count = hw_indices.len();
        let bus_count = bus_indices.len();
        let any_solo = self.config.has_any_solo();

        let default_in_w = if self.config.compact_strips {
            (self.config.input_strip_width * 0.80).clamp(142.0, 220.0)
        } else {
            self.config.input_strip_width
        };
        let default_out_w = if self.config.compact_strips {
            (self.config.out_strip_width * 0.84).clamp(96.0, 150.0)
        } else {
            self.config.out_strip_width
        };
        let show_peak_readout = self.config.show_peak_readout;
        let show_peak_hold = self.config.peak_hold_marker;
        let show_source_badges = self.config.show_source_badges;
        let allow_glow = self.config.show_active_glow && !self.config.low_gpu_mode;
        let confirm_delete = self.config.confirm_delete;

        let mut add_input = false;
        let mut remove_last_input = false;
        let mut delete_input_req: Option<(String, String)> = None;

        let mut add_hw = false;
        let mut remove_last_hw = false;
        let mut add_bus = false;
        let mut remove_last_bus = false;
        let mut delete_bus_req: Option<(String, String)> = None;

        let mut toggle_sends: Vec<(String, String)> = Vec::new();
        let mut open_modal: Option<ModalTarget> = None;
        let mut toggle_app_assign: Option<String> = None;
        let mut strip_resizes: Vec<(String, f32)> = Vec::new();
        let mut strip_resets: Vec<String> = Vec::new();
        let mut changed = false;
        let mut layout_changed = false;
        let mut restart_needed = false;

        let hw_meta: Vec<(String, String, [u8; 3])> = hw_indices
            .iter()
            .enumerate()
            .map(|(pos, &idx)| {
                let b = &self.config.outputs[idx];
                (b.id.clone(), b.label.clone(), hardware_rgb(pos))
            })
            .collect();
        let bus_meta: Vec<(String, String, [u8; 3])> = bus_indices
            .iter()
            .enumerate()
            .map(|(pos, &idx)| {
                let b = &self.config.outputs[idx];
                (b.id.clone(), b.label.clone(), bus_rgb(pos))
            })
            .collect();
        let hw_src_counts: Vec<usize> = hw_indices
            .iter()
            .map(|&idx| {
                self.config
                    .count_sources_for_bus(&self.config.outputs[idx].id)
            })
            .collect();
        let bus_src_counts: Vec<usize> = bus_indices
            .iter()
            .map(|&idx| {
                self.config
                    .count_sources_for_bus(&self.config.outputs[idx].id)
            })
            .collect();

        let mut sum_in_w = 6.0_f32; // includes the glow margin
        for ch in &self.config.inputs {
            let key = format!("in:{}", ch.id);
            let w = self
                .config
                .strip_widths
                .get(&key)
                .copied()
                .unwrap_or(default_in_w)
                .clamp(142.0, 420.0);
            sum_in_w += w + 8.0;
        }
        let base_in_w = sum_in_w.max(200.0);

        let mut sum_hw_w = 6.0_f32; // includes the glow margin
        for &idx in &hw_indices {
            let key = format!("out:{}", self.config.outputs[idx].id);
            let w = self
                .config
                .strip_widths
                .get(&key)
                .copied()
                .unwrap_or(default_out_w)
                .clamp(96.0, 260.0);
            sum_hw_w += w + 8.0;
        }
        let base_hw_w = sum_hw_w.max(152.0);

        let mut sum_bus_w = 6.0_f32; // includes the glow margin
        for &idx in &bus_indices {
            let key = format!("out:{}", self.config.outputs[idx].id);
            let w = self
                .config
                .strip_widths
                .get(&key)
                .copied()
                .unwrap_or(default_out_w)
                .clamp(96.0, 260.0);
            sum_bus_w += w + 8.0;
        }
        let base_bus_w = sum_bus_w.max(152.0);

        // Dynamically distribute extra fullscreen width across INPUTS, HARDWARE, and BUSES
        let dividers_and_gaps = 50.0_f32;
        let sections_avail_w = (avail_w - dividers_and_gaps).max(480.0);
        let extra_w = (sections_avail_w - (base_in_w + base_hw_w + base_bus_w)).max(0.0);
        let w_in_weight = (self.config.inputs.len().max(1) as f32) * 1.45;
        let w_hw_weight = hw_count.max(1) as f32;
        let w_bus_weight = bus_count.max(1) as f32;
        let w_total = (w_in_weight + w_hw_weight + w_bus_weight).max(1.0);

        let inputs_w = self
            .config
            .inputs_section_width
            .unwrap_or(base_in_w + extra_w * (w_in_weight / w_total))
            .max(196.0);
        let hw_w = self
            .config
            .hardware_section_width
            .unwrap_or(base_hw_w + extra_w * (w_hw_weight / w_total))
            .max(148.0);
        let bus_w = (sections_avail_w - inputs_w - hw_w).max(base_bus_w.max(152.0));

        // Flexible strip widths when a strip does not have a manual width override
        let auto_in_w = {
            let mut pinned_sum = 0.0_f32;
            let mut unpinned_n = 0usize;
            for ch in &self.config.inputs {
                let key = format!("in:{}", ch.id);
                if let Some(w) = self.config.strip_widths.get(&key).copied() {
                    pinned_sum += w.clamp(142.0, 420.0) + 8.0;
                } else {
                    unpinned_n += 1;
                }
            }
            if unpinned_n > 0 {
                (((inputs_w - 10.0 - pinned_sum) / (unpinned_n as f32)) - 8.0)
                    .clamp(default_in_w.max(142.0), 360.0)
            } else {
                default_in_w.clamp(142.0, 360.0)
            }
        };
        let auto_hw_w = {
            let mut pinned_sum = 0.0_f32;
            let mut unpinned_n = 0usize;
            for &idx in &hw_indices {
                let key = format!("out:{}", self.config.outputs[idx].id);
                if let Some(w) = self.config.strip_widths.get(&key).copied() {
                    pinned_sum += w.clamp(96.0, 260.0) + 8.0;
                } else {
                    unpinned_n += 1;
                }
            }
            if unpinned_n > 0 {
                (((hw_w - 10.0 - pinned_sum) / (unpinned_n as f32)) - 8.0)
                    .clamp(default_out_w.max(106.0), 260.0)
            } else {
                default_out_w.clamp(106.0, 260.0)
            }
        };
        let auto_bus_w = {
            let mut pinned_sum = 0.0_f32;
            let mut unpinned_n = 0usize;
            for &idx in &bus_indices {
                let key = format!("out:{}", self.config.outputs[idx].id);
                if let Some(w) = self.config.strip_widths.get(&key).copied() {
                    pinned_sum += w.clamp(96.0, 260.0) + 8.0;
                } else {
                    unpinned_n += 1;
                }
            }
            if unpinned_n > 0 {
                (((bus_w - 10.0 - pinned_sum) / (unpinned_n as f32)) - 8.0)
                    .clamp(default_out_w.max(106.0), 260.0)
            } else {
                default_out_w.clamp(106.0, 260.0)
            }
        };

        let input_devices: &[DeviceEntry] = &self.engine.input_devices;
        let output_devices: &[DeviceEntry] = &self.engine.output_devices;
        let meters: &MeterBank = &self.engine.meters;

        egui::ScrollArea::both()
            .id_salt("console_outer_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // ---- LEFT COLUMN: INPUTS ----
                    ui.allocate_ui_with_layout(
                        Vec2::new(inputs_w, total_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let (rem, add) = section_header_stepper(
                                ui,
                                tr.inputs,
                                self.config.inputs.len(),
                                !self.config.inputs.is_empty(),
                                self.config.inputs.len() < 16,
                                tokens,
                            );
                            remove_last_input = rem;
                            add_input = add;
                            ui.add_space(6.0);

                            egui::ScrollArea::horizontal()
                                .id_salt("inputs_section_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        ui.add_space(5.0);

                                        if self.config.inputs.is_empty() {
                                            empty_section_placeholder(
                                                ui,
                                                (inputs_w - 8.0).max(160.0),
                                                strip_h,
                                                tokens,
                                            );
                                        }

                                        let inner_h = strip_h - 14.0;
                                        let hw_block_h = if hw_count > 0 {
                                            17.5 + (hw_count as f32) * 23.0
                                        } else {
                                            0.0
                                        };
                                        let bus_block_h = if bus_count > 0 {
                                            18.5 + (bus_count as f32) * 23.0
                                        } else {
                                            0.0
                                        };
                                        let fader_h =
                                            (inner_h - 108.0 - hw_block_h - bus_block_h).max(116.0);

                                        for ch in &mut self.config.inputs {
                                            let key = format!("in:{}", ch.id);
                                            let strip_w = self
                                                .config
                                                .strip_widths
                                                .get(&key)
                                                .copied()
                                                .unwrap_or(auto_in_w)
                                                .clamp(142.0, 420.0);
                                            let inner_w = strip_w - 16.0;
                                            let peak = meters.read_input_peak(&ch.id);
                                            let muted = ch.mute;
                                            let soloed = ch.solo;
                                            let dimmed = any_solo && !soloed;

                                            let level = signal_glow(
                                                ui,
                                                &key,
                                                allow_glow && !muted && !dimmed,
                                                peak,
                                            );
                                            let border_col = blend(
                                                tokens.border,
                                                tokens.accent_mint.linear_multiply(0.65),
                                                level,
                                            );

                                            let frame_resp = egui::Frame::new()
                                                .fill(tokens.bg_strip)
                                                .stroke(Stroke::new(1.0_f32, border_col))
                                                .corner_radius(CornerRadius::same(11))
                                                .inner_margin(Margin::symmetric(8, 7))
                                                .show(ui, |ui| {
                                                    ui.allocate_ui_with_layout(
                                                        Vec2::new(inner_w, inner_h),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.spacing_mut().item_spacing.y = 0.0;

                                                            // 1. Title + subtle top-right close button
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                                let title_w =
                                                                    (inner_w - 18.0).max(60.0);
                                                                let name_resp = ui.add_sized(
                                                                    Vec2::new(title_w, 20.0),
                                                                    egui::TextEdit::singleline(
                                                                        &mut ch.label,
                                                                    )
                                                                    .horizontal_align(
                                                                        egui::Align::Center,
                                                                    )
                                                                    .clip_text(true)
                                                                    .text_color(tokens.text_strong)
                                                                    .font(FontId::proportional(11.5))
                                                                    .frame(false),
                                                                );
                                                                if name_resp.changed() {
                                                                    ch.label =
                                                                        ch.label.to_uppercase();
                                                                    changed = true;
                                                                }
                                                                if subtle_close_button(
                                                                    ui,
                                                                    tr.delete_input_tip,
                                                                    tokens,
                                                                )
                                                                .clicked()
                                                                {
                                                                    delete_input_req = Some((
                                                                        ch.id.clone(),
                                                                        ch.label.clone(),
                                                                    ));
                                                                }
                                                            });

                                                            ui.add_space(4.0);

                                                            // 2. Device selector + App Lasso + FX patch button.
                                                            // The MIC channel (id "in-1", the default MICROPHONE
                                                            // strip) drops the lasso — patchd style: a plain source
                                                            // strip; apps are assigned to the other inputs.
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                                let is_mic = ch.id == "in-1";
                                                                let lasso_w = if is_mic {
                                                                    0.0
                                                                } else if ch.assigned_apps.is_empty() {
                                                                    26.0
                                                                } else {
                                                                    22.0
                                                                };
                                                                let combo_w = (inner_w - 34.0 - lasso_w - 8.0)
                                                                    .max(52.0);
                                                                let max_chars =
                                                                    ((combo_w - 22.0) / 6.3)
                                                                        .floor()
                                                                        .max(5.0)
                                                                        as usize;
                                                                let cur_label = input_devices
                                                                    .iter()
                                                                    .find(|d| d.id == ch.device_id)
                                                                    .map(|d| d.label.as_str())
                                                                    .unwrap_or(tr.default_mic);
                                                                let shown = truncate_chars(
                                                                    cur_label, max_chars,
                                                                );
                                                                egui::ComboBox::from_id_salt((
                                                                    "in_dev", &ch.id,
                                                                ))
                                                                .width(combo_w)
                                                                .selected_text(
                                                                    RichText::new(shown).size(10.5),
                                                                )
                                                                .show_ui(ui, |ui| {
                                                                    for d in input_devices {
                                                                        if ui
                                                                            .selectable_value(
                                                                                &mut ch.device_id,
                                                                                d.id.clone(),
                                                                                &d.label,
                                                                            )
                                                                            .changed()
                                                                        {
                                                                            restart_needed = true;
                                                                        }
                                                                    }
                                                                });

                                                                if !is_mic
                                                                    && app_lasso_button(
                                                                        ui,
                                                                        ch.assigned_apps.len(),
                                                                        tokens,
                                                                    )
                                                                    .on_hover_text(
                                                                        "Assign apps to this channel",
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    toggle_app_assign =
                                                                        Some(ch.id.clone());
                                                                }

                                                                if fx_patch_button(
                                                                    ui, ch.use_fx, tokens,
                                                                )
                                                                .clicked()
                                                                {
                                                                    open_modal = Some(
                                                                        ModalTarget::InputDsp(
                                                                            ch.id.clone(),
                                                                        ),
                                                                    );
                                                                }
                                                            });

                                                            ui.add_space(6.0);

                                                            // 3. Tall slim centered vertical fader
                                                            if studio_fader(
                                                                ui,
                                                                &format!("in_fader_{}", ch.id),
                                                                &mut ch.gain_db,
                                                                peak,
                                                                inner_w,
                                                                fader_h,
                                                                None,
                                                                show_peak_readout,
                                                                show_peak_hold,
                                                                tr.fader_tip,
                                                                tokens,
                                                            ) {
                                                                changed = true;
                                                            }

                                                            // 4. HW Send Matrix
                                                            if !hw_meta.is_empty() {
                                                                ui.add_space(4.0);
                                                                ui.label(
                                                                    RichText::new(tr.hw_label)
                                                                        .size(8.5)
                                                                        .strong()
                                                                        .color(tokens.text_weak),
                                                                );
                                                                ui.add_space(2.0);
                                                                for (idx, (hw_id, hw_label, col)) in
                                                                    hw_meta.iter().enumerate()
                                                                {
                                                                    let active = ch
                                                                        .output_ids
                                                                        .iter()
                                                                        .any(|x| x == hw_id);
                                                                    if send_pill_button(
                                                                        ui, hw_label, active, *col,
                                                                        tokens,
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        toggle_sends.push((
                                                                            ch.id.clone(),
                                                                            hw_id.clone(),
                                                                        ));
                                                                    }
                                                                    if idx + 1 < hw_meta.len() {
                                                                        ui.add_space(3.0);
                                                                    }
                                                                }
                                                            }

                                                            // 5. BUS Send Matrix
                                                            if !bus_meta.is_empty() {
                                                                ui.add_space(5.0);
                                                                ui.label(
                                                                    RichText::new(tr.bus_label)
                                                                        .size(8.5)
                                                                        .strong()
                                                                        .color(tokens.text_weak),
                                                                );
                                                                ui.add_space(2.0);
                                                                for (idx, (bus_id, bus_label, col)) in
                                                                    bus_meta.iter().enumerate()
                                                                {
                                                                    let active = ch
                                                                        .output_ids
                                                                        .iter()
                                                                        .any(|x| x == bus_id);
                                                                    if send_pill_button(
                                                                        ui, bus_label, active,
                                                                        *col, tokens,
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        toggle_sends.push((
                                                                            ch.id.clone(),
                                                                            bus_id.clone(),
                                                                        ));
                                                                    }
                                                                    if idx + 1 < bus_meta.len() {
                                                                        ui.add_space(3.0);
                                                                    }
                                                                }
                                                            }

                                                            ui.add_space(6.0);

                                                            // 6. M / S / FX row
                                                            let btn_w =
                                                                ((inner_w - 8.0) / 3.0).max(26.0);
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                                if pill_action_button(
                                                                    ui,
                                                                    "M",
                                                                    btn_w,
                                                                    23.0,
                                                                    ch.mute,
                                                                    Color32::from_rgb(
                                                                        0xef, 0x44, 0x44,
                                                                    ),
                                                                    Color32::WHITE,
                                                                    tokens,
                                                                )
                                                                .clicked()
                                                                {
                                                                    ch.mute = !ch.mute;
                                                                    changed = true;
                                                                }
                                                                if pill_action_button(
                                                                    ui,
                                                                    "S",
                                                                    btn_w,
                                                                    23.0,
                                                                    ch.solo,
                                                                    Color32::from_rgb(
                                                                        0xf5, 0x9e, 0x0b,
                                                                    ),
                                                                    Color32::from_rgb(
                                                                        0x0b, 0x09, 0x04,
                                                                    ),
                                                                    tokens,
                                                                )
                                                                .clicked()
                                                                {
                                                                    ch.solo = !ch.solo;
                                                                    changed = true;
                                                                }
                                                                if pill_action_button(
                                                                    ui,
                                                                    "FX",
                                                                    btn_w,
                                                                    23.0,
                                                                    ch.use_fx,
                                                                    Color32::from_rgb(
                                                                        0x2e, 0xe6, 0xa6,
                                                                    ),
                                                                    Color32::from_rgb(
                                                                        0x04, 0x13, 0x0d,
                                                                    ),
                                                                    tokens,
                                                                )
                                                                .clicked()
                                                                {
                                                                    ch.use_fx = !ch.use_fx;
                                                                    changed = true;
                                                                }
                                                            });

                                                            ui.add_space(4.0);

                                                            // 7. Bottom violet-tinted • DSP pill
                                                            if bottom_dsp_pill(ui, ch.dsp.len(), tokens).clicked()
                                                            {
                                                                open_modal = Some(
                                                                    ModalTarget::InputDsp(
                                                                        ch.id.clone(),
                                                                    ),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });

                                            paint_glass_sheen(ui.painter(), frame_resp.response.rect, tokens);
                                            if muted {
                                                paint_mute_glow(ui.painter(), frame_resp.response.rect, ch.mute, Color32::from_rgb(0xef, 0x44, 0x44));
                                            }

                                            let (dx, reset) = strip_resize_edge(
                                                ui,
                                                strip_h,
                                                tr.resize_col_tip,
                                                tokens,
                                            );
                                            if let Some(d) = dx {
                                                strip_resizes.push((
                                                    key.clone(),
                                                    (strip_w + d).clamp(142.0, 420.0),
                                                ));
                                            }
                                            if reset {
                                                strip_resets.push(key);
                                            }
                                        }
                                    });
                                });
                        },
                    );

                    // ---- DIVIDER: INPUTS | HARDWARE ----
                    let (dx_in, reset_in) =
                        section_divider_handle(ui, total_h, tr.divider_in_hw_tip, tokens);
                    if let Some(d) = dx_in {
                        self.config.inputs_section_width =
                            Some((inputs_w + d).clamp(196.0, 1400.0));
                        layout_changed = true;
                    }
                    if reset_in {
                        self.config.inputs_section_width = None;
                        layout_changed = true;
                    }

                    // ---- MIDDLE COLUMN: HARDWARE OUTPUTS ----
                    ui.allocate_ui_with_layout(
                        Vec2::new(hw_w, total_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let (rem, add) = section_header_stepper(
                                ui,
                                tr.hardware,
                                hw_count,
                                hw_count > 0,
                                self.config.outputs.len() < 16,
                                tokens,
                            );
                            remove_last_hw = rem;
                            add_hw = add;
                            ui.add_space(6.0);

                            egui::ScrollArea::horizontal()
                                .id_salt("hw_section_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        ui.add_space(5.0);

                                        if hw_indices.is_empty() {
                                            empty_section_placeholder(
                                                ui,
                                                (hw_w - 8.0).max(120.0),
                                                strip_h,
                                                tokens,
                                            );
                                        }

                                        for (pos, &idx) in hw_indices.iter().enumerate() {
                                            let col = hardware_rgb(pos);
                                            let src_n = hw_src_counts[pos];
                                            let bus = &mut self.config.outputs[idx];
                                            let key = format!("out:{}", bus.id);
                                            let strip_w = self
                                                .config
                                                .strip_widths
                                                .get(&key)
                                                .copied()
                                                .unwrap_or(auto_hw_w)
                                                .clamp(96.0, 260.0);
                                            let peak = meters.read_output_peak(&bus.id);
                                            draw_output_strip(
                                                ui,
                                                bus,
                                                col,
                                                src_n,
                                                peak,
                                                strip_h,
                                                strip_w,
                                                output_devices,
                                                show_source_badges,
                                                show_peak_hold,
                                                allow_glow,
                                                tr,
                                                tokens,
                                                &mut changed,
                                                &mut restart_needed,
                                                &mut delete_bus_req,
                                            );
                                            let (dx, reset) = strip_resize_edge(
                                                ui,
                                                strip_h,
                                                tr.resize_col_tip,
                                                tokens,
                                            );
                                            if let Some(d) = dx {
                                                strip_resizes.push((
                                                    key.clone(),
                                                    (strip_w + d).clamp(96.0, 260.0),
                                                ));
                                            }
                                            if reset {
                                                strip_resets.push(key);
                                            }
                                        }
                                    });
                                });
                        },
                    );

                    // ---- DIVIDER: HARDWARE | BUSES ----
                    let (dx_hw, reset_hw) =
                        section_divider_handle(ui, total_h, tr.divider_hw_bus_tip, tokens);
                    if let Some(d) = dx_hw {
                        self.config.hardware_section_width =
                            Some((hw_w + d).clamp(148.0, 900.0));
                        layout_changed = true;
                    }
                    if reset_hw {
                        self.config.hardware_section_width = None;
                        layout_changed = true;
                    }

                    // ---- RIGHT COLUMN: VIRTUAL BUSES ----
                    ui.allocate_ui_with_layout(
                        Vec2::new(bus_w, total_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let (rem, add) = section_header_stepper(
                                ui,
                                tr.buses,
                                bus_count,
                                bus_count > 0,
                                self.config.outputs.len() < 16,
                                tokens,
                            );
                            remove_last_bus = rem;
                            add_bus = add;
                            ui.add_space(6.0);

                            egui::ScrollArea::horizontal()
                                .id_salt("bus_section_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        ui.add_space(5.0);

                                        if bus_indices.is_empty() {
                                            empty_section_placeholder(
                                                ui,
                                                (bus_w - 8.0).max(120.0),
                                                strip_h,
                                                tokens,
                                            );
                                        }

                                        for (pos, &idx) in bus_indices.iter().enumerate() {
                                            let col = bus_rgb(pos);
                                            let src_n = bus_src_counts[pos];
                                            let bus = &mut self.config.outputs[idx];
                                            let key = format!("out:{}", bus.id);
                                            let strip_w = self
                                                .config
                                                .strip_widths
                                                .get(&key)
                                                .copied()
                                                .unwrap_or(auto_bus_w)
                                                .clamp(96.0, 260.0);
                                            let peak = meters.read_output_peak(&bus.id);
                                            draw_output_strip(
                                                ui,
                                                bus,
                                                col,
                                                src_n,
                                                peak,
                                                strip_h,
                                                strip_w,
                                                output_devices,
                                                show_source_badges,
                                                show_peak_hold,
                                                allow_glow,
                                                tr,
                                                tokens,
                                                &mut changed,
                                                &mut restart_needed,
                                                &mut delete_bus_req,
                                            );
                                            let (dx, reset) =
                                                strip_resize_edge(ui, strip_h, tr.resize_col_tip, tokens);
                                            if let Some(d) = dx {
                                                strip_resizes.push((
                                                    key.clone(),
                                                    (strip_w + d).clamp(96.0, 260.0),
                                                ));
                                            }
                                            if reset {
                                                strip_resets.push(key);
                                            }
                                        }
                                    });
                                });
                        },
                    );
                });
            });

        for (k, w) in strip_resizes {
            self.config.strip_widths.insert(k, w);
            layout_changed = true;
        }
        for k in strip_resets {
            self.config.strip_widths.remove(&k);
            layout_changed = true;
        }

        for (in_id, out_id) in toggle_sends {
            self.config.toggle_input_output(&in_id, &out_id);
            changed = true;
        }
        if let Some((id, label)) = delete_input_req {
            if confirm_delete {
                self.pending_delete = Some(PendingDelete::Input { id, label });
            } else {
                self.config.inputs.retain(|c| c.id != id);
                restart_needed = true;
            }
        }
        if remove_last_input {
            self.config.inputs.pop();
            restart_needed = true;
        }
        if add_input {
            self.engine.refresh_devices();
            let id = self.config.alloc_id("in");
            let num = self.config.inputs.len() + 1;
            let input_label = format!("INPUT {num}");
            let (dev_id, notice) = if let Some((cable_id, cable_name)) =
                next_free_virtual_cable(&self.config, &self.engine)
            {
                (
                    cable_id,
                    (
                        format!("{input_label} auto-linked to virtual cable: {cable_name}"),
                        false,
                    ),
                )
            } else {
                (
                    VIRTUAL_SILENT_ID.to_string(),
                    (
                        format!(
                            "{input_label} created (no free virtual cable found). Install Soundweave (4 free), SteelSeries Sonar (5+ free), VB-Cable, or Patchd to expose it to Windows apps."
                        ),
                        true,
                    ),
                )
            };
            self.config.inputs.push(InputChannel {
                id,
                label: input_label,
                device_id: dev_id,
                gain_db: 0.0,
                mute: false,
                solo: false,
                use_fx: true,
                output_ids: self
                    .config
                    .outputs
                    .iter()
                    .find(|o| !o.is_virtual)
                    .map(|o| vec![o.id.clone()])
                    .unwrap_or_default(),
                fx: InputFx::default(),
                dsp: Vec::new(),
                assigned_apps: Vec::new(),
            });
            self.cable_notice = Some(notice);
            restart_needed = true;
        }
        if let Some((id, label)) = delete_bus_req {
            if confirm_delete {
                self.pending_delete = Some(PendingDelete::Bus { id, label });
            } else {
                self.config.remove_output_bus(&id);
                restart_needed = true;
            }
        }
        if remove_last_hw {
            if let Some(&idx) = hw_indices.last() {
                let id = self.config.outputs[idx].id.clone();
                self.config.remove_output_bus(&id);
                restart_needed = true;
            }
        }
        if add_hw {
            let id = self.config.alloc_id("hw");
            let num = hw_count + 1;
            self.config.outputs.push(OutputBus {
                id,
                label: format!("OUT {num}"),
                is_virtual: false,
                device_id: DEFAULT_DEVICE_ID.to_string(),
                gain_db: 0.0,
                mute: false,
                eq_enabled: false,
                eq_bands: default_eq_bands(),
                dsp: Vec::new(),
            });
            restart_needed = true;
        }
        if remove_last_bus {
            if let Some(&idx) = bus_indices.last() {
                let id = self.config.outputs[idx].id.clone();
                self.config.remove_output_bus(&id);
                restart_needed = true;
            }
        }
        if add_bus {
            self.engine.refresh_devices();
            let id = self.config.alloc_id("bus");
            let num = bus_count + 1;
            let bus_label = format!("BUS {num}");
            let (dev_id, notice) = if let Some((cable_id, cable_name)) =
                next_free_virtual_cable(&self.config, &self.engine)
            {
                (
                    cable_id,
                    (
                        format!("{bus_label} auto-linked to virtual cable: {cable_name}"),
                        false,
                    ),
                )
            } else {
                (
                    VIRTUAL_SILENT_ID.to_string(),
                    (
                        format!(
                            "{bus_label} created (no free virtual cable found). Install Soundweave (4 free), SteelSeries Sonar (5+ free), VB-Cable, or Patchd to expose it to Windows apps."
                        ),
                        true,
                    ),
                )
            };
            self.config.outputs.push(OutputBus {
                id,
                label: bus_label,
                is_virtual: true,
                device_id: dev_id,
                gain_db: 0.0,
                mute: false,
                eq_enabled: true,
                eq_bands: default_eq_bands(),
                dsp: Vec::new(),
            });
            self.cable_notice = Some(notice);
            restart_needed = true;
        }

        if let Some(m) = open_modal {
            self.modal = Some(m);
        }
        if let Some(ch_id) = toggle_app_assign {
            if self.app_assign_ch.as_deref() == Some(ch_id.as_str()) {
                self.app_assign_ch = None;
            } else {
                self.running_apps = crate::apps::list_running_apps();
                self.app_search.clear();
                self.app_assign_ch = Some(ch_id);
            }
        }

        if restart_needed {
            self.restart_engine_if_running();
        } else if changed {
            self.mark_dirty();
        } else if layout_changed {
            self.mark_layout_dirty();
        }
    }

    fn draw_settings(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        tr: &Strings,
        tokens: ThemeTokens,
    ) {
        let (_eng_ms, _out_ms, bus_fx_ms, hw_total_ms, _bus_total_ms, _hw_rows, _bus_rows) =
            self.compute_latency_stats();

        let out = draw_settings_view(
            ctx,
            ui,
            &mut self.settings_ui,
            &mut self.config,
            &mut self.engine,
            bus_fx_ms,
            hw_total_ms,
            open_config_directory,
            tr,
            tokens,
        );

        if out.apply_visuals {
            apply_visuals(ctx, self.config.skin, self.config.glass_opacity);
        }
        if let Some(txt) = out.copy_text {
            ctx.copy_text(txt);
        }
        if out.minimize_to_tray_now {
            self.hide_to_tray(ctx);
        }
        if out.restart_needed {
            self.restart_engine_if_running();
        } else if out.audio_dirty {
            self.mark_dirty();
        } else if out.layout_dirty {
            self.mark_layout_dirty();
        }
    }

    fn draw_modal(&mut self, ctx: &egui::Context, tr: &Strings, tokens: ThemeTokens) {
        if let Some(target) = self.modal.clone() {
            let mut keep_open = true;
            let mut changed = false;
            let mut next_target: Option<ModalTarget> = None;
            let mut audition_update: Option<(u64, u8)> = None;
            let mut selection_changed = false;
            let sr = self.engine.active_sample_rate as f32;
            let live_meter = self.dsp_ui.selected.and_then(|id| self.engine.node_meter(id));

            let switch_targets: Vec<(ModalTarget, String, String)> = self
                .config
                .inputs
                .iter()
                .map(|c| {
                    (
                        ModalTarget::InputDsp(c.id.clone()),
                        truncate_chars(&c.label.to_uppercase(), 10),
                        format!("IN: {}", c.label),
                    )
                })
                .chain(self.config.outputs.iter().map(|b| {
                    (
                        ModalTarget::BusDsp(b.id.clone()),
                        truncate_chars(&b.label.to_uppercase(), 10),
                        format!("BUS: {}", b.label),
                    )
                }))
                .collect();

            let screen = ctx.screen_rect();
            let max_w = (screen.width() - 24.0).max(320.0);
            let max_h = (screen.height() - 36.0).max(240.0);
            let default_w = (screen.width() * 0.78).clamp(320.0, 1020.0).min(max_w);
            let default_h = (screen.height() * 0.80).clamp(240.0, 760.0).min(max_h);
            let win_frame = egui::Frame::window(&ctx.style())
                .fill(tokens.bg_card.to_opaque())
                .stroke(Stroke::new(1.0_f32, tokens.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14));

            egui::Window::new("DSP")
                .id(egui::Id::new("modal_dsp_rack"))
                .title_bar(false)
                .collapsible(false)
                .resizable(true)
                .constrain(true)
                .min_width(320.0_f32.min(max_w))
                .min_height(240.0_f32.min(max_h))
                .max_width(max_w)
                .max_height(max_h)
                .default_size([default_w, default_h])
                .default_pos(screen.center())
                .pivot(egui::Align2::CENTER_CENTER)
                .frame(win_frame)
                .show(ctx, |ui| {
                    let (ch_label, short_badge, bypassed) = match &target {
                        ModalTarget::InputDsp(in_id) => {
                            if let Some(ch) = self.config.inputs.iter().find(|c| c.id == *in_id) {
                                (
                                    ch.label.to_uppercase(),
                                    truncate_chars(&ch.label.to_uppercase(), 10),
                                    !ch.use_fx,
                                )
                            } else {
                                keep_open = false;
                                (String::new(), String::new(), false)
                            }
                        }
                        ModalTarget::BusDsp(bus_id) => {
                            if let Some(bus) = self.config.outputs.iter().find(|b| b.id == *bus_id) {
                                (
                                    bus.label.to_uppercase(),
                                    truncate_chars(&bus.label.to_uppercase(), 10),
                                    !bus.dsp.is_empty() && bus.dsp.iter().all(|n| !n.enabled),
                                )
                            } else {
                                keep_open = false;
                                (String::new(), String::new(), false)
                            }
                        }
                    };

                    if !keep_open {
                        return;
                    }

                    // Custom studio modal top header bar
                    let mut toggle_bypass = false;
                    ui.horizontal(|ui| {
                        let (bar_r, _) =
                            ui.allocate_exact_size(Vec2::new(3.0, 16.0), egui::Sense::hover());
                        ui.painter().rect_filled(bar_r, CornerRadius::same(1), tokens.accent_mint);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(&ch_label)
                                .monospace()
                                .size(13.0)
                                .strong()
                                .color(tokens.text_strong),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            // Close X button
                            let (xr, x_resp) =
                                ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
                            ui.painter().text(
                                xr.center(),
                                egui::Align2::CENTER_CENTER,
                                "×",
                                FontId::monospace(14.0),
                                if x_resp.hovered() {
                                    tokens.text_strong
                                } else {
                                    tokens.text_weak
                                },
                            );
                            if x_resp.clicked() {
                                keep_open = false;
                            }

                            // BYPASS pill button
                            let byp_btn = pill_action_button(
                                ui,
                                "BYPASS",
                                62.0,
                                22.0,
                                bypassed,
                                Color32::from_rgb(0xE6, 0x9A, 0x3C),
                                Color32::from_rgb(0x0b, 0x0e, 0x12),
                                tokens,
                            )
                            .on_hover_text(tr.fx_enabled);
                            if byp_btn.clicked() {
                                toggle_bypass = true;
                            }

                            // Channel / Bus switcher dropdown
                            egui::ComboBox::from_id_salt("dsp_modal_switch")
                                .width(84.0)
                                .selected_text(
                                    RichText::new(&short_badge)
                                        .monospace()
                                        .size(10.0)
                                        .color(tokens.text_mid),
                                )
                                .show_ui(ui, |ui| {
                                    for (cand, _, menu_lbl) in &switch_targets {
                                        let active = match (&target, cand) {
                                            (ModalTarget::InputDsp(a), ModalTarget::InputDsp(b)) => a == b,
                                            (ModalTarget::BusDsp(a), ModalTarget::BusDsp(b)) => a == b,
                                            _ => false,
                                        };
                                        if ui
                                            .selectable_label(
                                                active,
                                                RichText::new(menu_lbl).monospace().size(10.5),
                                            )
                                            .clicked()
                                        {
                                            next_target = Some(cand.clone());
                                        }
                                    }
                                });
                        });
                    });

                    ui.add_space(6.0);
                    let (hsep, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [hsep.left_center(), hsep.right_center()],
                        Stroke::new(1.0_f32, tokens.border_soft),
                    );
                    ui.add_space(10.0);

                    match &target {
                        ModalTarget::InputDsp(in_id) => {
                            let sources = sidechain_sources(&self.config.inputs, in_id);
                            if let Some(ch) = self.config.inputs.iter_mut().find(|c| c.id == *in_id) {
                                if toggle_bypass {
                                    ch.use_fx = !ch.use_fx;
                                    changed = true;
                                }
                                let next_id = &mut self.config.next_id;
                                let dsp_ui = &mut self.dsp_ui;
                                let res = dsp_rack(
                                    ui,
                                    dsp_ui,
                                    &mut ch.dsp,
                                    next_id,
                                    &sources,
                                    sr,
                                    live_meter,
                                    tr,
                                    tokens,
                                );
                                changed |= res.changed;
                                audition_update = res.audition_update;
                                selection_changed = res.selection_changed;
                            }
                        }
                        ModalTarget::BusDsp(bus_id) => {
                            let sources = sidechain_sources(&self.config.inputs, "");
                            if let Some(bus) = self.config.outputs.iter_mut().find(|b| b.id == *bus_id) {
                                if toggle_bypass && !bus.dsp.is_empty() {
                                    let any_on = bus.dsp.iter().any(|n| n.enabled);
                                    for n in &mut bus.dsp {
                                        n.enabled = !any_on;
                                    }
                                    changed = true;
                                }
                                let next_id = &mut self.config.next_id;
                                let dsp_ui = &mut self.dsp_ui;
                                let res = dsp_rack(
                                    ui,
                                    dsp_ui,
                                    &mut bus.dsp,
                                    next_id,
                                    &sources,
                                    sr,
                                    live_meter,
                                    tr,
                                    tokens,
                                );
                                changed |= res.changed;
                                audition_update = res.audition_update;
                                selection_changed = res.selection_changed;
                            }
                        }
                    }
                });

            if let Some(new_t) = next_target {
                self.engine.clear_all_auditions();
                self.modal = Some(new_t);
                self.dsp_ui = DspUi::default();
            } else if !keep_open {
                self.engine.clear_all_auditions();
                self.modal = None;
                self.dsp_ui = DspUi::default();
            } else {
                if selection_changed {
                    self.engine.clear_all_auditions();
                }
                if let Some((nid, mode)) = audition_update {
                    self.engine.set_node_audition(nid, mode);
                }
            }
            if changed {
                self.mark_dirty();
            }
        }

        if let Some(pending) = self.pending_delete.clone() {
            let mut close = false;
            let mut confirmed = false;
            let name = match &pending {
                PendingDelete::Input { label, .. } => label.as_str(),
                PendingDelete::Bus { label, .. } => label.as_str(),
            };
            egui::Window::new(tr.confirm_del_title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(tokens.bg_card)
                        .stroke(Stroke::new(1.0_f32, tokens.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(14)),
                )
                .show(ctx, |ui| {
                    ui.strong(name);
                    ui.label(RichText::new(tr.confirm_del_msg).color(tokens.text_weak));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(tr.cancel).clicked() {
                            close = true;
                        }
                        if pill_action_button(
                            ui,
                            tr.delete,
                            72.0,
                            24.0,
                            true,
                            Color32::from_rgb(0xef, 0x44, 0x44),
                            Color32::WHITE,
                            tokens,
                        )
                        .clicked()
                        {
                            confirmed = true;
                            close = true;
                        }
                    });
                });

            if confirmed {
                match pending {
                    PendingDelete::Input { id, .. } => {
                        self.config.inputs.retain(|c| c.id != id);
                    }
                    PendingDelete::Bus { id, .. } => {
                        self.config.remove_output_bus(&id);
                    }
                }
                self.restart_engine_if_running();
            }
            if close {
                self.pending_delete = None;
            }
        }
    }

    fn draw_app_assign_popover(&mut self, ctx: &egui::Context, tokens: ThemeTokens) {
        let Some(target_id) = self.app_assign_ch.clone() else {
            return;
        };
        let Some(target_idx) = self.config.inputs.iter().position(|c| c.id == target_id) else {
            self.app_assign_ch = None;
            return;
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.app_assign_ch = None;
            return;
        }

        let ch_label = self.config.inputs[target_idx].label.clone();
        let ch_device_id = self.config.inputs[target_idx].device_id.clone();
        let assigned_here: Vec<String> = self.config.inputs[target_idx].assigned_apps.clone();
        let other_assignments: Vec<(String, String)> = self
            .config
            .inputs
            .iter()
            .filter(|c| c.id != target_id)
            .flat_map(|c| {
                c.assigned_apps
                    .iter()
                    .map(|exe| (exe.to_lowercase(), c.label.clone()))
            })
            .collect();

        let cyan = Color32::from_rgb(0x22, 0xd3, 0xee);
        let screen = ctx.screen_rect();
        let pop_w = 340.0_f32.min((screen.width() - 28.0).max(260.0));
        let max_h = (screen.height() - 100.0).max(260.0);

        let mut close_pop = false;
        let mut do_refresh = false;
        let mut toggle_exe: Option<String> = None;
        let mut remove_exe: Option<String> = None;
        let mut switch_to_app_capture = false;

        egui::Window::new("Assign Apps")
            .id(egui::Id::new("app_assign_popover"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .fixed_size(Vec2::new(pop_w, max_h.min(480.0)))
            .default_pos(Pos2::new(
                (screen.center().x - pop_w * 0.5).max(screen.left() + 12.0),
                (screen.top() + 72.0).min(screen.bottom() - 280.0),
            ))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(tokens.bg_card.to_opaque())
                    .stroke(Stroke::new(1.0_f32, tokens.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                // Header
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("◉")
                            .size(13.0)
                            .color(cyan),
                    );
                    ui.label(
                        RichText::new("App Lasso")
                            .size(12.5)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if subtle_close_button(ui, "Close", tokens).clicked() {
                            close_pop = true;
                        }
                        if ui
                            .small_button(RichText::new("↻").size(12.0))
                            .on_hover_text("Refresh open apps")
                            .clicked()
                        {
                            do_refresh = true;
                        }
                    });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new("ASSIGN APPS TO")
                        .monospace()
                        .size(9.5)
                        .color(tokens.text_weak),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&ch_label)
                            .size(15.0)
                            .strong()
                            .color(tokens.text_strong),
                    );
                    if ch_device_id == VIRTUAL_APP_CAPTURE_ID {
                        status_badge_pill(ui, "APP CAPTURE", cyan, true, tokens);
                    }
                });

                ui.add_space(8.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.app_search)
                        .desired_width(ui.available_width())
                        .hint_text("Search open apps..."),
                );

                ui.add_space(8.0);
                let needle = self.app_search.trim().to_lowercase();
                let open_list_h = (ui.available_height() - 108.0).max(120.0);

                egui::ScrollArea::vertical()
                    .id_salt("app_assign_list")
                    .max_height(open_list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Open right now")
                                .size(10.0)
                                .color(tokens.text_weak),
                        );
                        ui.add_space(4.0);

                        let filtered: Vec<&crate::apps::RunningApp> = self
                            .running_apps
                            .iter()
                            .filter(|a| {
                                needle.is_empty()
                                    || a.display_name.to_lowercase().contains(&needle)
                                    || a.exe_name.contains(&needle)
                            })
                            .collect();

                        if filtered.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("No matching open apps found. Click ↻ to refresh.")
                                    .size(10.5)
                                    .color(tokens.text_weak),
                            );
                        }

                        for app in filtered {
                            let is_here = assigned_here
                                .iter()
                                .any(|e| e.eq_ignore_ascii_case(&app.exe_name));
                            let on_other = other_assignments
                                .iter()
                                .find(|(exe, _)| exe == &app.exe_name)
                                .map(|(_, lbl)| lbl.as_str());

                            let row_resp = egui::Frame::new()
                                .fill(if is_here {
                                    cyan.linear_multiply(if tokens.dark { 0.14 } else { 0.12 })
                                } else {
                                    tokens.bg_inset
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if is_here {
                                        cyan.linear_multiply(0.55)
                                    } else {
                                        tokens.border_soft
                                    },
                                ))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        // Colored initial badge
                                        let badge_col = app_badge_color(&app.exe_name);
                                        let (br, _) = ui.allocate_exact_size(
                                            Vec2::new(26.0, 26.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            br,
                                            CornerRadius::same(6),
                                            badge_col,
                                        );
                                        let init_ch = app
                                            .display_name
                                            .chars()
                                            .next()
                                            .unwrap_or('A')
                                            .to_uppercase()
                                            .to_string();
                                        ui.painter().text(
                                            br.center(),
                                            egui::Align2::CENTER_CENTER,
                                            init_ch,
                                            FontId::proportional(13.0),
                                            Color32::WHITE,
                                        );

                                        ui.add_space(4.0);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.label(
                                                RichText::new(&app.display_name)
                                                    .size(11.5)
                                                    .strong()
                                                    .color(tokens.text_strong),
                                            );
                                            let (status_txt, status_col) = if is_here {
                                                ("Here".to_string(), cyan)
                                            } else if let Some(other) = on_other {
                                                (format!("On {other}"), tokens.accent_purple)
                                            } else {
                                                ("System default".to_string(), tokens.text_weak)
                                            };
                                            ui.label(
                                                RichText::new(status_txt)
                                                    .size(9.5)
                                                    .color(status_col),
                                            );
                                        });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if pill_action_button(
                                                    ui,
                                                    if is_here { "✓" } else { "+" },
                                                    28.0,
                                                    24.0,
                                                    is_here,
                                                    cyan,
                                                    Color32::from_rgb(0x05, 0x16, 0x1a),
                                                    tokens,
                                                )
                                                .on_hover_text(if is_here {
                                                    "Remove from this channel"
                                                } else {
                                                    "Capture this app on this channel"
                                                })
                                                .clicked()
                                                {
                                                    toggle_exe = Some(app.exe_name.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            if !app.window_title.is_empty() {
                                row_resp
                                    .response
                                    .on_hover_text(format!("{}\n{}", app.exe_name, app.window_title));
                            }
                            ui.add_space(4.0);
                        }

                        // Assigned apps not currently open
                        let offline: Vec<String> = assigned_here
                            .iter()
                            .filter(|exe| {
                                !self
                                    .running_apps
                                    .iter()
                                    .any(|a| a.exe_name.eq_ignore_ascii_case(exe))
                            })
                            .cloned()
                            .collect();
                        if !offline.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Not open")
                                    .size(10.0)
                                    .color(tokens.text_weak),
                            );
                            ui.add_space(4.0);
                            for exe in offline {
                                egui::Frame::new()
                                    .fill(tokens.bg_inset)
                                    .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(&exe)
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(tokens.text_mid),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if subtle_close_button(ui, "Remove", tokens)
                                                        .clicked()
                                                    {
                                                        remove_exe = Some(exe.clone());
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(3.0);
                            }
                        }
                    });

                ui.add_space(8.0);
                let (sep_r, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(sep_r, CornerRadius::ZERO, tokens.border_soft);
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    if ch_device_id != VIRTUAL_APP_CAPTURE_ID
                        && pill_action_button(
                            ui,
                            "Use App Capture",
                            116.0,
                            24.0,
                            true,
                            cyan,
                            Color32::from_rgb(0x05, 0x16, 0x1a),
                            tokens,
                        )
                        .clicked()
                    {
                        switch_to_app_capture = true;
                    }
                    if ui
                        .button(RichText::new("Windows App Volume ↗").size(10.5))
                        .on_hover_text("Open Windows Sound App Volume & Device Preferences")
                        .clicked()
                    {
                        crate::apps::open_windows_app_audio_settings();
                    }
                });

                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Uses Windows 10/11 per-app capture (no virtual cable needed). To avoid hearing an app twice, mute or route it in Windows App Volume.",
                    )
                    .size(9.2)
                    .color(tokens.text_weak),
                );
            });

        if do_refresh {
            self.running_apps = crate::apps::list_running_apps();
        }
        let mut restart_needed = false;
        if let Some(exe) = toggle_exe {
            let exe_l = exe.to_lowercase();
            let already_here = self.config.inputs[target_idx]
                .assigned_apps
                .iter()
                .any(|e| e.eq_ignore_ascii_case(&exe_l));
            if already_here {
                self.config.inputs[target_idx]
                    .assigned_apps
                    .retain(|e| !e.eq_ignore_ascii_case(&exe_l));
            } else {
                // Keep each app uniquely assigned across channels.
                for ch in &mut self.config.inputs {
                    ch.assigned_apps.retain(|e| !e.eq_ignore_ascii_case(&exe_l));
                }
                self.config.inputs[target_idx].assigned_apps.push(exe_l);
                if self.config.inputs[target_idx].device_id == VIRTUAL_SILENT_ID {
                    self.config.inputs[target_idx].device_id =
                        VIRTUAL_APP_CAPTURE_ID.to_string();
                }
            }
            restart_needed = true;
        }
        if let Some(exe) = remove_exe {
            self.config.inputs[target_idx]
                .assigned_apps
                .retain(|e| !e.eq_ignore_ascii_case(&exe));
            restart_needed = true;
        }
        if switch_to_app_capture {
            self.config.inputs[target_idx].device_id = VIRTUAL_APP_CAPTURE_ID.to_string();
            restart_needed = true;
        }
        if restart_needed {
            self.restart_engine_if_running();
        }
        if close_pop {
            self.app_assign_ch = None;
        }
    }
}

fn app_badge_color(exe_lower: &str) -> Color32 {
    match exe_lower {
        "brave.exe" => Color32::from_rgb(0xf9, 0x73, 0x16),
        "chrome.exe" => Color32::from_rgb(0x3b, 0x82, 0xf6),
        "msedge.exe" => Color32::from_rgb(0x06, 0xb6, 0xd4),
        "firefox.exe" => Color32::from_rgb(0xea, 0x58, 0x0c),
        "discord.exe" => Color32::from_rgb(0x58, 0x65, 0xf2),
        "spotify.exe" => Color32::from_rgb(0x1d, 0xb9, 0x54),
        "steam.exe" => Color32::from_rgb(0x1b, 0x28, 0x38),
        "obs64.exe" => Color32::from_rgb(0x47, 0x55, 0x69),
        "vlc.exe" => Color32::from_rgb(0xf5, 0x9e, 0x0b),
        _ => {
            let mut h: u32 = 2166136261;
            for b in exe_lower.bytes() {
                h = (h ^ b as u32).wrapping_mul(16777619);
            }
            let palette = [
                [0x63, 0x66, 0xf1],
                [0x0e, 0xa5, 0xe9],
                [0x10, 0xb9, 0x81],
                [0xf5, 0x9e, 0x0b],
                [0xec, 0x48, 0x99],
                [0x8b, 0x5c, 0xf6],
            ];
            let c = palette[(h as usize) % palette.len()];
            Color32::from_rgb(c[0], c[1], c[2])
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_output_strip(
    ui: &mut egui::Ui,
    bus: &mut OutputBus,
    color_rgb: [u8; 3],
    src_count: usize,
    peak: f32,
    strip_h: f32,
    strip_w: f32,
    output_devices: &[DeviceEntry],
    show_source_badges: bool,
    show_peak_hold: bool,
    allow_glow: bool,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
    restart_needed: &mut bool,
    delete_bus_req: &mut Option<(String, String)>,
) {
    let accent = rgb(color_rgb);
    let inner_w = strip_w - 14.0;
    let inner_h = strip_h - 14.0;

    let src_h = if show_source_badges { 13.0 } else { 0.0 };
    let fader_h = (inner_h - 95.0 - src_h).max(116.0);

    let level = signal_glow(ui, &bus.id, allow_glow && !bus.mute, peak);
    let base_alpha = if tokens.dark { 162.0 } else { 198.0 };
    let border_alpha = (base_alpha + (245.0 - base_alpha) * level) as u8;

    let frame_resp = egui::Frame::new()
        .fill(blend(tokens.bg_strip, accent, 0.06))
        .stroke(Stroke::new(1.2_f32, rgba(color_rgb, border_alpha)))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(7, 7))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(inner_w, inner_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;

                    let name_col = if tokens.dark {
                        accent
                    } else {
                        blend(accent, Color32::from_rgb(0x0f, 0x17, 0x2a), 0.55)
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 1.0;
                        let title_w = (inner_w - 17.0).max(48.0);
                        let resp = ui.add_sized(
                            Vec2::new(title_w, 18.0),
                            egui::TextEdit::singleline(&mut bus.label)
                                .horizontal_align(egui::Align::Center)
                                .clip_text(true)
                                .text_color(name_col)
                                .font(FontId::proportional(11.0))
                                .frame(false),
                        );
                        if resp.changed() {
                            bus.label = bus.label.to_uppercase();
                            *changed = true;
                        }
                        if subtle_close_button(ui, tr.delete_bus_tip, tokens).clicked() {
                            *delete_bus_req = Some((bus.id.clone(), bus.label.clone()));
                        }
                    });

                    if show_source_badges {
                        ui.label(
                            RichText::new(format!("{src_count} {}", tr.src_unit))
                                .monospace()
                                .size(8.8)
                                .color(if tokens.dark { rgba(color_rgb, 190) } else { name_col }),
                        );
                    }

                    ui.add_space(4.0);

                    let combo_w = (inner_w - 4.0).max(58.0);
                    let max_chars = ((combo_w - 20.0) / 6.3).floor().max(5.0) as usize;
                    let fallback_lbl = if bus.is_virtual {
                        "No Cable"
                    } else {
                        tr.default_speaker
                    };
                    let cur_label = output_devices
                        .iter()
                        .find(|d| d.id == bus.device_id)
                        .map(|d| d.label.as_str())
                        .unwrap_or(fallback_lbl);
                    let shown = truncate_chars(cur_label, max_chars);
                    egui::ComboBox::from_id_salt(("out_dev", &bus.id))
                        .width(combo_w)
                        .selected_text(RichText::new(shown).size(10.0))
                        .show_ui(ui, |ui| {
                            for d in output_devices {
                                if ui
                                    .selectable_value(&mut bus.device_id, d.id.clone(), &d.label)
                                    .changed()
                                {
                                    *restart_needed = true;
                                }
                            }
                        });

                    ui.add_space(6.0);

                    if studio_fader(
                        ui,
                        &format!("out_fader_{}", bus.id),
                        &mut bus.gain_db,
                        peak,
                        inner_w,
                        fader_h,
                        Some(color_rgb),
                        false,
                        show_peak_hold,
                        tr.fader_tip,
                        tokens,
                    ) {
                        *changed = true;
                    }

                    ui.add_space(6.0);

                    if pill_action_button(
                        ui,
                        "M",
                        (inner_w - 6.0).max(40.0),
                        23.0,
                        bus.mute,
                        Color32::from_rgb(0xef, 0x44, 0x44),
                        Color32::WHITE,
                        tokens,
                    )
                    .clicked()
                    {
                        bus.mute = !bus.mute;
                        *changed = true;
                    }

                    ui.add_space(6.0);

                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(
                        dot_rect.center(),
                        4.2,
                        if bus.mute {
                            rgba(color_rgb, 80)
                        } else {
                            accent
                        },
                    );
                },
            );
        });

    paint_glass_sheen(ui.painter(), frame_resp.response.rect, tokens);
    if bus.mute {
        paint_mute_glow(ui.painter(), frame_resp.response.rect, bus.mute, Color32::from_rgb(0xef, 0x44, 0x44));
    }
}

/// Eased 0..1 "has signal" value. Separate on/off thresholds stop the border flickering.
fn signal_glow(ui: &egui::Ui, key: &str, allowed: bool, peak: f32) -> f32 {
    let id = egui::Id::new(("signal_glow", key));
    let was_on = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let on = allowed && peak > if was_on { 0.012 } else { 0.03 };
    ui.ctx().data_mut(|d| d.insert_temp(id, on));
    ui.ctx().animate_bool_with_time(id.with("fade"), on, 0.25)
}

fn open_config_directory() {
    let Some(path) = config_path() else {
        return;
    };
    let Some(dir) = path.parent() else {
        return;
    };
    let _ = std::fs::create_dir_all(dir);
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
}

fn apply_visuals(ctx: &egui::Context, skin: Skin, glass_opacity: f32) {
    let tokens = ThemeTokens::from_skin(skin, glass_opacity);
    let mut visuals = if tokens.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = tokens.bg_card;
    visuals.panel_fill = tokens.bg_window;
    visuals.extreme_bg_color = tokens.bg_inset;
    visuals.faint_bg_color = tokens.bg_strip;
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0_f32, tokens.border);

    visuals.selection.bg_fill = tokens.accent_mint.linear_multiply(if tokens.dark { 0.30 } else { 0.40 });
    visuals.selection.stroke = Stroke::new(1.0_f32, tokens.accent_mint);

    let widget_bg = tokens.bg_inset;
    let widget_hover = blend(widget_bg, tokens.text_strong, 0.09);
    let widget_active = blend(widget_bg, tokens.accent_mint, 0.24);

    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, tokens.border_soft);

    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.inactive.bg_fill = widget_bg;
    visuals.widgets.inactive.weak_bg_fill = widget_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, tokens.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, tokens.text_mid);

    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.bg_fill = widget_hover;
    visuals.widgets.hovered.weak_bg_fill = widget_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, tokens.text_weak);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, tokens.text_strong);

    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.bg_fill = widget_active;
    visuals.widgets.active.weak_bg_fill = widget_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, tokens.accent_mint);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, tokens.text_strong);

    visuals.widgets.open.corner_radius = CornerRadius::same(6);
    visuals.widgets.open.bg_fill = widget_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, tokens.accent_mint);

    // Pin egui's theme so a Windows light/dark change cannot swap in default visuals.
    ctx.set_theme(if tokens.dark { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.scroll.bar_width = 7.0;
    ctx.set_style(style);
}

fn latency_kv_row(ui: &mut egui::Ui, label: &str, ms: f32, strong: bool, tokens: ThemeTokens) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .monospace()
                .size(10.0)
                .color(if strong {
                    tokens.text_mid
                } else {
                    tokens.text_weak
                }),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let val_txt = format!("{ms:.1} MS");
            let mut rt = RichText::new(val_txt)
                .monospace()
                .size(10.0)
                .color(tokens.text_strong);
            if strong {
                rt = rt.strong();
            }
            ui.label(rt);
        });
    });
    ui.add_space(2.0);
}

impl eframe::App for MixerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Some(action) = self.tray.try_recv() {
            match action {
                crate::tray::TrayAction::Restore => self.restore_from_tray(ctx),
                crate::tray::TrayAction::Quit => {
                    self.tray.shutdown();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
        }

        // Pending startup delay for audio engine
        if let Some(deadline) = self.startup_pending_until {
            if Instant::now() >= deadline {
                self.startup_pending_until = None;
                if self.config.auto_start_engine && !self.engine.running {
                    self.engine.start(&self.config);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }

        // Apply UI Zoom (window scale) safely
        let base_ppp = *self.base_ppp.get_or_insert_with(|| ctx.pixels_per_point());
        let desired_ppp = (base_ppp * self.config.ui_zoom.clamp(0.75, 1.35)).clamp(0.6, 3.0);
        if (ctx.pixels_per_point() - desired_ppp).abs() > 0.005 {
            ctx.set_pixels_per_point(desired_ppp);
        }

        self.process_hotkeys(ctx);

        let tokens = ThemeTokens::from_skin(self.config.skin, self.config.glass_opacity);
        let tr = Strings::for_lang(self.config.language);
        self.maybe_flush_save();

        if self.tray_mode {
            self.draw_tray_dock(ctx, tr, tokens);
            return;
        }

        self.handle_window_resize(ctx);
        self.draw_top_bar(ctx, tr, tokens);
        // The title-bar button may have just changed the skin; never paint with stale colours.
        let tokens = ThemeTokens::from_skin(self.config.skin, self.config.glass_opacity);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(tokens.bg_window).inner_margin(Margin::ZERO))
            .show(ctx, |ui| {
                // Edge-to-edge smooth Gaussian-blurred backdrop texture (cached once per skin)
                if tokens.is_glass && self.config.ambient_backdrop && !self.config.low_gpu_mode {
                    let needs_rebuild = match &self.backdrop_cache {
                        Some((cached_skin, _)) => *cached_skin != self.config.skin,
                        None => true,
                    };
                    if needs_rebuild {
                        let img = build_glass_backdrop_image(tokens);
                        let tex = ctx.load_texture(
                            "glass_backdrop",
                            img,
                            egui::TextureOptions::LINEAR,
                        );
                        self.backdrop_cache = Some((self.config.skin, tex));
                    }
                    if self.backdrop_cache.is_some() {
                        paint_glass_backdrop_texture(ui.painter(), ui.max_rect(), tokens);
                    }
                }

                egui::Frame::new()
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| match self.tab {
                        ActiveTab::Mixer => self.draw_mixer(ui, tr, tokens),
                        ActiveTab::Settings => self.draw_settings(ctx, ui, tr, tokens),
                    });
            });

        self.draw_header_popup(ctx, tr, tokens);
        self.draw_modal(ctx, tr, tokens);
        self.draw_app_assign_popover(ctx, tokens);

        // Crisp subtle 1px border around frameless window when not maximized
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let screen = ctx.screen_rect();
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("frameless_window_border"),
            ))
            .rect_stroke(
                screen,
                CornerRadius::ZERO,
                Stroke::new(1.0_f32, tokens.border),
                StrokeKind::Inside,
            );
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.tray.shutdown();
        self.watcher_stop.store(true, Ordering::Relaxed);
        self.engine.stop();
        save_config(&self.config);
    }
}

impl MixerApp {
    fn draw_tray_dock(&mut self, ctx: &egui::Context, tr: &Strings, tokens: ThemeTokens) {
        self.handle_window_resize(ctx);
        let peak = self.engine.meters.max_peak();
        let peak_txt = if peak > 0.0004 {
            format!("{:.1} dB", gain_to_db(peak))
        } else {
            "-∞ dB".to_string()
        };
        let hw_muted = self
            .config
            .outputs
            .iter()
            .filter(|o| !o.is_virtual)
            .all(|o| o.mute);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg_window)
                    .stroke(Stroke::new(1.0_f32, tokens.accent_purple.linear_multiply(0.7)))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                // Draggable top strip
                let drag_resp = ui
                    .horizontal(|ui| {
                        ui.label(
                            RichText::new("Windows Audio Mixer")
                                .size(12.0)
                                .strong()
                                .color(tokens.text_strong),
                        );
                        status_badge_pill(ui, tr.tray_dock, tokens.accent_purple, true, tokens);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("×").on_hover_text(tr.tray_exit).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if pill_action_button(
                                ui,
                                tr.tray_restore,
                                68.0,
                                21.0,
                                true,
                                tokens.accent_purple,
                                Color32::WHITE,
                                tokens,
                            )
                            .clicked()
                            {
                                self.exit_tray_mode(ctx);
                            }
                        });
                    })
                    .response
                    .interact(egui::Sense::drag());
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let live = self.engine.running;
                    if pill_action_button(
                        ui,
                        if live { tr.stop } else { tr.start },
                        76.0,
                        24.0,
                        live,
                        tokens.accent_mint,
                        Color32::from_rgb(0x04, 0x13, 0x0d),
                        tokens,
                    )
                    .clicked()
                    {
                        if live {
                            self.engine.stop();
                        } else {
                            self.engine.start(&self.config);
                        }
                    }

                    if pill_action_button(
                        ui,
                        if hw_muted {
                            tr.tray_unmute_hw
                        } else {
                            tr.tray_mute_hw
                        },
                        94.0,
                        24.0,
                        hw_muted,
                        Color32::from_rgb(0xef, 0x44, 0x44),
                        Color32::WHITE,
                        tokens,
                    )
                    .clicked()
                    {
                        for o in &mut self.config.outputs {
                            if !o.is_virtual {
                                o.mute = !hw_muted;
                            }
                        }
                        self.mark_dirty();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} {peak_txt}", tr.tray_peak))
                                .monospace()
                                .size(10.5)
                                .color(tokens.text_mid),
                        );
                    });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr.tray_hint)
                        .size(9.5)
                        .color(tokens.text_weak),
                );
            });
    }
}

fn shortcut_pressed(input: &egui::InputState, combo: &str) -> bool {
    let mut need_ctrl = false;
    let mut need_alt = false;
    let mut need_shift = false;
    let mut key_tok: Option<&str> = None;

    for part in combo.split('+') {
        let p = part.trim();
        if p.eq_ignore_ascii_case("ctrl") || p.eq_ignore_ascii_case("control") {
            need_ctrl = true;
        } else if p.eq_ignore_ascii_case("alt") {
            need_alt = true;
        } else if p.eq_ignore_ascii_case("shift") {
            need_shift = true;
        } else {
            key_tok = Some(p);
        }
    }
    let Some(k) = key_tok else {
        return false;
    };
    if input.modifiers.ctrl != need_ctrl
        || input.modifiers.alt != need_alt
        || input.modifiers.shift != need_shift
    {
        return false;
    }
    input.events.iter().any(|ev| {
        matches!(
            ev,
            egui::Event::Key { key, pressed: true, .. }
                if format!("{key:?}").eq_ignore_ascii_case(k)
        )
    })
}
