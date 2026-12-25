use crate::audio::{DeviceEntry, MeterBank};
use crate::i18n::Strings;
use crate::model::{
    bus_rgb, config_path, default_eq_bands, hardware_rgb, load_config, save_config, AppConfig,
    InputChannel, InputFx, Language, MeterDecay, OutputBus, Skin, DEFAULT_DEVICE_ID,
    VIRTUAL_SILENT_ID,
};
use crate::ui_widgets::{
    blend, bottom_eq_pill, empty_section_placeholder, eq_editor_ui, eq_stats_button,
    fx_patch_button, paint_glass_backdrop, paint_glass_sheen, pill_action_button, rgb, rgba,
    section_divider_handle, section_header_stepper, send_pill_button, skin_swatch_card,
    strip_resize_edge, studio_fader, subtle_close_button, top_tab_pill, truncate_chars,
    ThemeTokens,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Mixer,
    Settings,
}

#[derive(Clone)]
enum ModalTarget {
    InputFx(String),
    BusEq(String),
}

#[derive(Clone)]
enum PendingDelete {
    Input { id: String, label: String },
    Bus { id: String, label: String },
}

pub struct MixerApp {
    config: AppConfig,
    engine: crate::audio::AudioEngine,
    tab: ActiveTab,
    modal: Option<ModalTarget>,
    pending_delete: Option<PendingDelete>,
    dirty_since: Option<Instant>,
    watcher_stop: Arc<AtomicBool>,
    smart_idle_flag: Arc<AtomicBool>,
    meter_fps_flag: Arc<AtomicU32>,
}

impl MixerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut config = load_config();
        // Keep dark_mode flag synchronized with skin
        config.dark_mode = config.skin.is_dark();

        let mut engine = crate::audio::AudioEngine::new();
        if config.auto_start_engine {
            engine.start(&config);
        }
        apply_visuals(&cc.egui_ctx, config.skin, config.glass_opacity);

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
            modal: None,
            pending_delete: None,
            dirty_since: None,
            watcher_stop,
            smart_idle_flag,
            meter_fps_flag,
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

    fn draw_top_bar(&mut self, ctx: &egui::Context, tr: &Strings, tokens: ThemeTokens) {
        egui::TopBottomPanel::top("top_nav")
            .exact_height(42.0)
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg_topbar)
                    .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                    .inner_margin(Margin::symmetric(12, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if top_tab_pill(ui, tr.tab_mixer, self.tab == ActiveTab::Mixer, tokens)
                        .clicked()
                    {
                        self.tab = ActiveTab::Mixer;
                    }
                    if top_tab_pill(ui, tr.tab_settings, self.tab == ActiveTab::Settings, tokens)
                        .clicked()
                    {
                        self.tab = ActiveTab::Settings;
                    }

                    ui.add_space(8.0);

                    let live = self.engine.running;
                    let dot_col = if live {
                        tokens.accent_mint
                    } else {
                        tokens.text_weak
                    };
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.4, dot_col);

                    let status_text = if live {
                        let sr_khz = self.engine.active_sample_rate as f32 / 1000.0;
                        let buf = self.engine.active_buffer_size;
                        let lat_ms = if self.engine.active_sample_rate > 0 {
                            (buf as f32 / self.engine.active_sample_rate as f32) * 1000.0
                        } else {
                            0.0
                        };
                        format!("{sr_khz:.1} kHz · {buf} smp · {lat_ms:.1} ms · {}", tr.running)
                    } else {
                        tr.stopped.to_string()
                    };
                    ui.label(
                        RichText::new(status_text)
                            .monospace()
                            .size(10.5)
                            .color(if live { tokens.text_mid } else { tokens.text_weak }),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        let theme_label = if self.config.skin.is_dark() {
                            tr.theme_light
                        } else {
                            tr.theme_dark
                        };
                        if pill_action_button(
                            ui,
                            theme_label,
                            56.0,
                            24.0,
                            false,
                            tokens.accent_mint,
                            Color32::BLACK,
                            tokens,
                        )
                        .clicked()
                        {
                            self.config.skin = if self.config.skin.is_dark() {
                                Skin::DaylightGlass
                            } else {
                                Skin::StudioGlass
                            };
                            self.config.dark_mode = self.config.skin.is_dark();
                            apply_visuals(ctx, self.config.skin, self.config.glass_opacity);
                            self.mark_layout_dirty();
                        }

                        let engine_btn = if live { tr.stop } else { tr.start };
                        if pill_action_button(
                            ui,
                            engine_btn,
                            62.0,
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
                    });
                });
            });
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

        let total_h = ui.available_height().max(400.0);
        let strip_h = (total_h - 32.0).max(360.0);

        let hw_indices = self.config.hardware_indices();
        let bus_indices = self.config.virtual_indices();
        let hw_count = hw_indices.len();
        let bus_count = bus_indices.len();
        let any_solo = self.config.has_any_solo();

        let default_in_w = self.config.input_strip_width;
        let default_out_w = self.config.out_strip_width;
        let show_peak_readout = self.config.show_peak_readout;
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

        let mut sum_in_w = 0.0_f32;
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
        let inputs_w = self
            .config
            .inputs_section_width
            .unwrap_or(sum_in_w.max(200.0))
            .max(196.0);

        let mut sum_hw_w = 0.0_f32;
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
        let hw_w = self
            .config
            .hardware_section_width
            .unwrap_or(sum_hw_w.max(152.0))
            .max(148.0);

        let mut sum_bus_w = 0.0_f32;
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
        let bus_w = sum_bus_w.max(152.0);

        let input_devices: &[DeviceEntry] = &self.engine.input_devices;
        let output_devices: &[DeviceEntry] = &self.engine.output_devices;
        let meters: &MeterBank = &self.engine.meters;

        egui::ScrollArea::horizontal()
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
                                self.config.inputs.len() < 12,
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
                                            14.0 + (hw_count as f32) * 23.0 + 4.0
                                        } else {
                                            0.0
                                        };
                                        let bus_block_h = if bus_count > 0 {
                                            14.0 + (bus_count as f32) * 23.0 + 5.0
                                        } else {
                                            0.0
                                        };
                                        let fader_h =
                                            (inner_h - 108.0 - hw_block_h - bus_block_h)
                                                .clamp(110.0, 560.0);

                                        for ch in &mut self.config.inputs {
                                            let key = format!("in:{}", ch.id);
                                            let strip_w = self
                                                .config
                                                .strip_widths
                                                .get(&key)
                                                .copied()
                                                .unwrap_or(default_in_w)
                                                .clamp(142.0, 420.0);
                                            let inner_w = strip_w - 16.0;
                                            let peak = meters.read_input_peak(&ch.id);
                                            let muted = ch.mute;
                                            let soloed = ch.solo;
                                            let dimmed = any_solo && !soloed;

                                            let border_col = if allow_glow
                                                && peak > 0.025
                                                && !muted
                                                && !dimmed
                                            {
                                                tokens.accent_mint.linear_multiply(0.65)
                                            } else {
                                                tokens.border
                                            };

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

                                                            // 2. Device selector + FX patch button
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                                let combo_w =
                                                                    (inner_w - 28.0).max(58.0);
                                                                let max_chars =
                                                                    ((combo_w - 22.0) / 6.3)
                                                                        .floor()
                                                                        .max(6.0)
                                                                        as usize;
                                                                let cur_label = input_devices
                                                                    .iter()
                                                                    .find(|d| d.id == ch.device_id)
                                                                    .map(|d| d.label.as_str())
                                                                    .unwrap_or("Default Microphone");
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

                                                                if fx_patch_button(
                                                                    ui, ch.use_fx, tokens,
                                                                )
                                                                .clicked()
                                                                {
                                                                    open_modal = Some(
                                                                        ModalTarget::InputFx(
                                                                            ch.id.clone(),
                                                                        ),
                                                                    );
                                                                }
                                                            });

                                                            ui.add_space(6.0);

                                                            // 3. Tall slim centered vertical fader
                                                            if studio_fader(
                                                                ui,
                                                                ("in_fader", &ch.id),
                                                                &mut ch.gain_db,
                                                                peak,
                                                                inner_w,
                                                                fader_h,
                                                                None,
                                                                show_peak_readout,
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

                                                            // 7. Bottom violet-tinted • EQ pill
                                                            if bottom_eq_pill(ui, tokens).clicked()
                                                            {
                                                                open_modal = Some(
                                                                    ModalTarget::InputFx(
                                                                        ch.id.clone(),
                                                                    ),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });

                                            paint_glass_sheen(
                                                ui.painter(),
                                                frame_resp.response.rect,
                                                11,
                                                tokens,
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
                                self.config.outputs.len() < 12,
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
                                                .unwrap_or(default_out_w)
                                                .clamp(96.0, 260.0);
                                            let peak = meters.read_output_peak(&bus.id);
                                            if draw_output_strip(
                                                ui,
                                                bus,
                                                col,
                                                src_n,
                                                peak,
                                                strip_h,
                                                strip_w,
                                                output_devices,
                                                show_source_badges,
                                                allow_glow,
                                                tr,
                                                tokens,
                                                &mut changed,
                                                &mut restart_needed,
                                                &mut delete_bus_req,
                                            ) {
                                                open_modal =
                                                    Some(ModalTarget::BusEq(bus.id.clone()));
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
                                self.config.outputs.len() < 12,
                                tokens,
                            );
                            remove_last_bus = rem;
                            add_bus = add;
                            ui.add_space(6.0);

                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;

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
                                        .unwrap_or(default_out_w)
                                        .clamp(96.0, 260.0);
                                    let peak = meters.read_output_peak(&bus.id);
                                    if draw_output_strip(
                                        ui,
                                        bus,
                                        col,
                                        src_n,
                                        peak,
                                        strip_h,
                                        strip_w,
                                        output_devices,
                                        show_source_badges,
                                        allow_glow,
                                        tr,
                                        tokens,
                                        &mut changed,
                                        &mut restart_needed,
                                        &mut delete_bus_req,
                                    ) {
                                        open_modal = Some(ModalTarget::BusEq(bus.id.clone()));
                                    }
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
            let id = self.config.alloc_id("in");
            let num = self.config.inputs.len() + 1;
            self.config.inputs.push(InputChannel {
                id,
                label: format!("INPUT {num}"),
                device_id: VIRTUAL_SILENT_ID.to_string(),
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
            });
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
            let id = self.config.alloc_id("bus");
            let num = bus_count + 1;
            self.config.outputs.push(OutputBus {
                id,
                label: format!("BUS {num}"),
                is_virtual: true,
                device_id: VIRTUAL_SILENT_ID.to_string(),
                gain_db: 0.0,
                mute: false,
                eq_enabled: true,
                eq_bands: default_eq_bands(),
            });
            restart_needed = true;
        }

        if let Some(m) = open_modal {
            self.modal = Some(m);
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
        let mut layout_dirty = false;
        let mut audio_dirty = false;
        let mut restart_needed = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(tr.settings_title)
                        .size(18.0)
                        .strong()
                        .color(tokens.text_strong),
                );
                ui.add_space(12.0);

                let avail_w = ui.available_width();
                let two_col = avail_w >= 860.0;
                let card_w = if two_col {
                    ((avail_w - 14.0) * 0.5).max(340.0)
                } else {
                    avail_w.min(680.0)
                };

                let draw_audio_card = |ui: &mut egui::Ui,
                                       cfg: &mut AppConfig,
                                       engine: &mut crate::audio::AudioEngine,
                                       audio_dirty: &mut bool,
                                       restart_needed: &mut bool| {
                    settings_card(ui, card_w, tr.card_audio, tokens, |ui| {
                        if ui.checkbox(&mut cfg.auto_start_engine, tr.auto_start).changed() {
                            *audio_dirty = true;
                        }
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr.sample_rate).color(tokens.text_mid));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let cur_sr = match cfg.sample_rate {
                                        0 => tr.sys_default.to_string(),
                                        r => format!("{:.1} kHz", r as f32 / 1000.0),
                                    };
                                    egui::ComboBox::from_id_salt("cfg_sample_rate")
                                        .width(150.0)
                                        .selected_text(cur_sr)
                                        .show_ui(ui, |ui| {
                                            for (val, lbl) in [
                                                (0u32, tr.sys_default),
                                                (44_100, "44.1 kHz"),
                                                (48_000, "48.0 kHz"),
                                                (96_000, "96.0 kHz"),
                                            ] {
                                                if ui
                                                    .selectable_value(
                                                        &mut cfg.sample_rate,
                                                        val,
                                                        lbl,
                                                    )
                                                    .changed()
                                                {
                                                    *restart_needed = true;
                                                }
                                            }
                                        });
                                },
                            );
                        });
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr.buffer_size).color(tokens.text_mid));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let cur_buf = match cfg.buffer_size {
                                        0 => tr.sys_default.to_string(),
                                        b => format!("{b} smp"),
                                    };
                                    egui::ComboBox::from_id_salt("cfg_buffer_size")
                                        .width(150.0)
                                        .selected_text(cur_buf)
                                        .show_ui(ui, |ui| {
                                            for (val, lbl) in [
                                                (0u32, tr.sys_default),
                                                (128, "128 samples"),
                                                (256, "256 samples"),
                                                (512, "512 samples"),
                                                (1024, "1024 samples"),
                                            ] {
                                                if ui
                                                    .selectable_value(
                                                        &mut cfg.buffer_size,
                                                        val,
                                                        lbl,
                                                    )
                                                    .changed()
                                                {
                                                    *restart_needed = true;
                                                }
                                            }
                                        });
                                },
                            );
                        });

                        let sr = engine.active_sample_rate.max(8_000) as f32;
                        let buf = engine.active_buffer_size as f32;
                        let lat_ms = (buf / sr) * 1000.0;
                        ui.label(
                            RichText::new(format!("{}: {lat_ms:.1} ms", tr.est_latency))
                                .monospace()
                                .size(10.5)
                                .color(tokens.text_weak),
                        );
                        ui.add_space(6.0);

                        if ui
                            .checkbox(&mut cfg.limiter_enabled, tr.limiter_enabled)
                            .changed()
                        {
                            *audio_dirty = true;
                        }
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr.meter_decay).color(tokens.text_mid));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    egui::ComboBox::from_id_salt("cfg_meter_decay")
                                        .width(150.0)
                                        .selected_text(tr.decay_label(cfg.meter_decay))
                                        .show_ui(ui, |ui| {
                                            for d in MeterDecay::ALL {
                                                if ui
                                                    .selectable_value(
                                                        &mut cfg.meter_decay,
                                                        d,
                                                        tr.decay_label(d),
                                                    )
                                                    .changed()
                                                {
                                                    *audio_dirty = true;
                                                }
                                            }
                                        });
                                },
                            );
                        });

                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr.refresh_devices).clicked() {
                                engine.refresh_devices();
                            }
                            if ui.button(tr.restart_engine).clicked() {
                                engine.start(cfg);
                            }
                            if ui.button(tr.open_config_dir).clicked() {
                                open_config_directory();
                            }
                        });
                    });
                };

                let draw_perf_card = |ui: &mut egui::Ui,
                                      cfg: &mut AppConfig,
                                      peak_now: f32,
                                      layout_dirty: &mut bool| {
                    settings_card(ui, card_w, tr.card_perf, tokens, |ui| {
                        let is_sleeping = cfg.smart_idle && peak_now <= 0.0004;
                        let badge_text = if is_sleeping {
                            tr.gpu_sleeping.to_string()
                        } else {
                            format!("{} · {} FPS", tr.gpu_live, cfg.effective_meter_fps())
                        };
                        ui.label(
                            RichText::new(badge_text)
                                .monospace()
                                .size(10.5)
                                .color(if is_sleeping {
                                    tokens.accent_mint
                                } else {
                                    Color32::from_rgb(0xf5, 0x9e, 0x0b)
                                }),
                        );
                        ui.add_space(6.0);

                        if ui.checkbox(&mut cfg.smart_idle, tr.smart_idle).changed() {
                            *layout_dirty = true;
                        }
                        ui.label(
                            RichText::new(tr.smart_idle_hint)
                                .size(10.5)
                                .color(tokens.text_weak),
                        );
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr.meter_fps).color(tokens.text_mid));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    egui::ComboBox::from_id_salt("cfg_meter_fps")
                                        .width(120.0)
                                        .selected_text(format!("{} fps", cfg.meter_fps))
                                        .show_ui(ui, |ui| {
                                            for fps in [15u32, 20, 24, 30, 60] {
                                                if ui
                                                    .selectable_value(
                                                        &mut cfg.meter_fps,
                                                        fps,
                                                        format!("{fps} fps"),
                                                    )
                                                    .changed()
                                                {
                                                    *layout_dirty = true;
                                                }
                                            }
                                        });
                                },
                            );
                        });
                        ui.add_space(4.0);

                        if ui.checkbox(&mut cfg.low_gpu_mode, tr.low_gpu_mode).changed() {
                            *layout_dirty = true;
                        }
                    });
                };

                let draw_appearance_card = |ui: &mut egui::Ui,
                                            cfg: &mut AppConfig,
                                            layout_dirty: &mut bool| {
                    settings_card(ui, card_w, tr.card_appearance, tokens, |ui| {
                        // Skin selector with mini live color swatches
                        ui.label(
                            RichText::new(tr.skin)
                                .size(11.0)
                                .strong()
                                .color(tokens.text_mid),
                        );
                        ui.add_space(5.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for skin in Skin::ALL {
                                let (bg, a1, a2) = skin.preview_swatches();
                                if skin_swatch_card(
                                    ui,
                                    tr.skin_label(skin),
                                    bg,
                                    a1,
                                    a2,
                                    cfg.skin == skin,
                                    tokens,
                                )
                                .clicked()
                                {
                                    cfg.skin = skin;
                                    cfg.dark_mode = skin.is_dark();
                                    apply_visuals(ctx, cfg.skin, cfg.glass_opacity);
                                    *layout_dirty = true;
                                }
                            }
                        });

                        ui.add_space(8.0);
                        if cfg.skin.is_glass() {
                            if ui
                                .add(
                                    egui::Slider::new(&mut cfg.glass_opacity, 0.55..=1.0)
                                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                                        .text(tr.glass_opacity),
                                )
                                .changed()
                            {
                                apply_visuals(ctx, cfg.skin, cfg.glass_opacity);
                                *layout_dirty = true;
                            }
                            if ui
                                .checkbox(&mut cfg.ambient_backdrop, tr.ambient_backdrop)
                                .changed()
                            {
                                *layout_dirty = true;
                            }
                            ui.add_space(6.0);
                        }

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr.language).color(tokens.text_mid));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    egui::ComboBox::from_id_salt("cfg_language")
                                        .width(150.0)
                                        .selected_text(cfg.language.label())
                                        .show_ui(ui, |ui| {
                                            for l in Language::ALL {
                                                if ui
                                                    .selectable_value(
                                                        &mut cfg.language,
                                                        l,
                                                        l.label(),
                                                    )
                                                    .changed()
                                                {
                                                    *layout_dirty = true;
                                                }
                                            }
                                        });
                                },
                            );
                        });
                        ui.add_space(6.0);

                        if ui
                            .checkbox(&mut cfg.show_peak_readout, tr.show_peak_readout)
                            .changed()
                        {
                            *layout_dirty = true;
                        }
                        if ui
                            .checkbox(&mut cfg.show_source_badges, tr.show_source_badges)
                            .changed()
                        {
                            *layout_dirty = true;
                        }
                        if ui
                            .checkbox(&mut cfg.show_active_glow, tr.show_active_glow)
                            .changed()
                        {
                            *layout_dirty = true;
                        }
                        if ui
                            .checkbox(&mut cfg.confirm_delete, tr.confirm_delete)
                            .changed()
                        {
                            *layout_dirty = true;
                        }
                    });
                };

                let draw_layout_card = |ui: &mut egui::Ui,
                                        cfg: &mut AppConfig,
                                        layout_dirty: &mut bool,
                                        restart_needed: &mut bool| {
                    settings_card(ui, card_w, tr.card_layout, tokens, |ui| {
                        if ui
                            .add(
                                egui::Slider::new(&mut cfg.input_strip_width, 142.0..=280.0)
                                    .max_decimals(0)
                                    .text(tr.default_in_width),
                            )
                            .changed()
                        {
                            *layout_dirty = true;
                        }
                        ui.add_space(4.0);
                        if ui
                            .add(
                                egui::Slider::new(&mut cfg.out_strip_width, 96.0..=180.0)
                                    .max_decimals(0)
                                    .text(tr.default_out_width),
                            )
                            .changed()
                        {
                            *layout_dirty = true;
                        }
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr.reset_columns).clicked() {
                                cfg.reset_layout();
                                *layout_dirty = true;
                            }
                            if ui.button(tr.reset_mixer).clicked() {
                                let lang = cfg.language;
                                let skin = cfg.skin;
                                let opacity = cfg.glass_opacity;
                                *cfg = AppConfig::default();
                                cfg.language = lang;
                                cfg.skin = skin;
                                cfg.glass_opacity = opacity;
                                cfg.dark_mode = skin.is_dark();
                                apply_visuals(ctx, cfg.skin, cfg.glass_opacity);
                                *restart_needed = true;
                            }
                        });
                    });
                };

                let draw_backup_card = |ui: &mut egui::Ui,
                                        cfg: &mut AppConfig,
                                        layout_dirty: &mut bool,
                                        audio_dirty: &mut bool,
                                        restart_needed: &mut bool| {
                    settings_card(ui, card_w, tr.card_backup, tokens, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} {}  ·  {} {}  ·  {} {}",
                                tr.inputs,
                                cfg.inputs.len(),
                                tr.hardware,
                                cfg.hardware_indices().len(),
                                tr.buses,
                                cfg.virtual_indices().len()
                            ))
                            .monospace()
                            .size(10.5)
                            .color(tokens.text_mid),
                        );
                        ui.add_space(6.0);
                        if let Some(p) = config_path() {
                            ui.label(
                                RichText::new(format!("{}: {}", tr.config_file, p.display()))
                                    .monospace()
                                    .size(10.0)
                                    .color(tokens.text_weak),
                            );
                        }
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(tr.save_now).clicked() {
                                save_config(cfg);
                            }
                            if ui.button(tr.reload_disk).clicked() {
                                *cfg = load_config();
                                cfg.dark_mode = cfg.skin.is_dark();
                                apply_visuals(ctx, cfg.skin, cfg.glass_opacity);
                                *restart_needed = true;
                            }
                            if ui.button(tr.reset_audio_defaults).clicked() {
                                cfg.reset_audio_settings();
                                *audio_dirty = true;
                                *layout_dirty = true;
                                *restart_needed = true;
                            }
                        });
                    });
                };

                let peak_now = self.engine.meters.max_peak();

                if two_col {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            draw_audio_card(
                                ui,
                                &mut self.config,
                                &mut self.engine,
                                &mut audio_dirty,
                                &mut restart_needed,
                            );
                            draw_layout_card(
                                ui,
                                &mut self.config,
                                &mut layout_dirty,
                                &mut restart_needed,
                            );
                            draw_backup_card(
                                ui,
                                &mut self.config,
                                &mut layout_dirty,
                                &mut audio_dirty,
                                &mut restart_needed,
                            );
                        });
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 12.0;
                            draw_perf_card(ui, &mut self.config, peak_now, &mut layout_dirty);
                            draw_appearance_card(ui, &mut self.config, &mut layout_dirty);
                        });
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        draw_audio_card(
                            ui,
                            &mut self.config,
                            &mut self.engine,
                            &mut audio_dirty,
                            &mut restart_needed,
                        );
                        draw_perf_card(ui, &mut self.config, peak_now, &mut layout_dirty);
                        draw_appearance_card(ui, &mut self.config, &mut layout_dirty);
                        draw_layout_card(
                            ui,
                            &mut self.config,
                            &mut layout_dirty,
                            &mut restart_needed,
                        );
                        draw_backup_card(
                            ui,
                            &mut self.config,
                            &mut layout_dirty,
                            &mut audio_dirty,
                            &mut restart_needed,
                        );
                    });
                }
            });

        if restart_needed {
            self.restart_engine_if_running();
        } else if audio_dirty {
            self.mark_dirty();
        } else if layout_dirty {
            self.mark_layout_dirty();
        }
    }

    fn draw_modal(&mut self, ctx: &egui::Context, tr: &Strings, tokens: ThemeTokens) {
        if let Some(target) = self.modal.clone() {
            let mut keep_open = true;
            let mut changed = false;
            let sr = self.engine.active_sample_rate as f32;

            let screen = ctx.screen_rect();
            let max_w = (screen.width() - 48.0).clamp(360.0, 800.0);
            let max_h = (screen.height() - 64.0).clamp(340.0, 620.0);
            let default_w = max_w.min(720.0);
            let win_frame = egui::Frame::window(&ctx.style())
                .fill(tokens.bg_card)
                .stroke(Stroke::new(1.0_f32, tokens.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(14));

            match target {
                ModalTarget::InputFx(in_id) => {
                    if let Some(ch) = self.config.inputs.iter_mut().find(|c| c.id == in_id) {
                        egui::Window::new(format!("{} — {}", tr.fx_rack_title, ch.label))
                            .id(egui::Id::new("modal_input_fx"))
                            .open(&mut keep_open)
                            .collapsible(false)
                            .resizable(true)
                            .default_width(default_w)
                            .max_width(max_w)
                            .max_height(max_h)
                            .default_pos(screen.center())
                            .pivot(egui::Align2::CENTER_CENTER)
                            .frame(win_frame)
                            .show(ctx, |ui| {
                                egui::ScrollArea::vertical()
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        if ui.checkbox(&mut ch.use_fx, tr.fx_enabled).changed() {
                                            changed = true;
                                        }
                                        ui.add_space(6.0);

                                        egui::Frame::new()
                                            .fill(tokens.bg_strip)
                                            .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(10, 8))
                                            .show(ui, |ui| {
                                                ui.horizontal_wrapped(|ui| {
                                                    if ui
                                                        .checkbox(
                                                            &mut ch.fx.gate_enabled,
                                                            tr.noise_gate,
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Slider::new(
                                                                &mut ch.fx.gate_threshold_db,
                                                                -80.0..=-10.0,
                                                            )
                                                            .max_decimals(1)
                                                            .text(tr.thresh_db),
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                });
                                                ui.add_space(4.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    if ui
                                                        .checkbox(
                                                            &mut ch.fx.comp_enabled,
                                                            tr.compressor,
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Slider::new(
                                                                &mut ch.fx.comp_threshold_db,
                                                                -48.0..=0.0,
                                                            )
                                                            .max_decimals(1)
                                                            .text(tr.thresh_db),
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Slider::new(
                                                                &mut ch.fx.comp_ratio,
                                                                1.0..=12.0,
                                                            )
                                                            .max_decimals(1)
                                                            .text(tr.ratio),
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Slider::new(
                                                                &mut ch.fx.comp_makeup_db,
                                                                0.0..=18.0,
                                                            )
                                                            .max_decimals(1)
                                                            .text(tr.makeup_db),
                                                        )
                                                        .changed()
                                                    {
                                                        changed = true;
                                                    }
                                                });
                                            });

                                        ui.add_space(10.0);
                                        if eq_editor_ui(
                                            ui,
                                            &mut ch.fx.eq_bands,
                                            &mut ch.fx.eq_enabled,
                                            sr,
                                            tr,
                                            tokens,
                                        ) {
                                            changed = true;
                                        }
                                    });
                            });
                    } else {
                        keep_open = false;
                    }
                }
                ModalTarget::BusEq(bus_id) => {
                    if let Some(bus) = self.config.outputs.iter_mut().find(|b| b.id == bus_id) {
                        egui::Window::new(format!("{}: {}", tr.eq_output_title, bus.label))
                            .id(egui::Id::new("modal_bus_eq"))
                            .open(&mut keep_open)
                            .collapsible(false)
                            .resizable(true)
                            .default_width(default_w)
                            .max_width(max_w)
                            .max_height(max_h)
                            .default_pos(screen.center())
                            .pivot(egui::Align2::CENTER_CENTER)
                            .frame(win_frame)
                            .show(ctx, |ui| {
                                egui::ScrollArea::vertical()
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        if eq_editor_ui(
                                            ui,
                                            &mut bus.eq_bands,
                                            &mut bus.eq_enabled,
                                            sr,
                                            tr,
                                            tokens,
                                        ) {
                                            changed = true;
                                        }
                                    });
                            });
                    } else {
                        keep_open = false;
                    }
                }
            }

            if !keep_open {
                self.modal = None;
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
}

fn settings_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    tokens: ThemeTokens,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let resp = egui::Frame::new()
        .fill(tokens.bg_card)
        .stroke(Stroke::new(1.0_f32, tokens.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(260.0));
            ui.label(
                RichText::new(title)
                    .size(10.0)
                    .strong()
                    .color(tokens.accent_mint),
            );
            ui.add_space(8.0);
            add_contents(ui);
        });
    paint_glass_sheen(ui.painter(), resp.response.rect, 11, tokens);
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
    allow_glow: bool,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
    restart_needed: &mut bool,
    delete_bus_req: &mut Option<(String, String)>,
) -> bool {
    let mut open_eq = false;
    let accent = rgb(color_rgb);
    let inner_w = strip_w - 14.0;
    let inner_h = strip_h - 14.0;

    let src_h = if show_source_badges { 13.0 } else { 0.0 };
    let fader_h = (inner_h - 95.0 - src_h).clamp(130.0, 680.0);

    let border_alpha = if allow_glow && peak > 0.025 && !bus.mute {
        245
    } else if tokens.dark {
        162
    } else {
        198
    };

    let frame_resp = egui::Frame::new()
        .fill(blend(
            tokens.bg_strip,
            accent,
            if tokens.dark { 0.06 } else { 0.06 },
        ))
        .stroke(Stroke::new(
            if allow_glow && peak > 0.025 && !bus.mute {
                1.4_f32
            } else {
                1.1_f32
            },
            rgba(color_rgb, border_alpha),
        ))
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
                        blend(accent, Color32::from_rgb(0x0f, 0x17, 0x2a), 0.30)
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
                                .color(rgba(color_rgb, if tokens.dark { 190 } else { 220 })),
                        );
                    }

                    ui.add_space(4.0);

                    if bus.is_virtual {
                        if eq_stats_button(ui, inner_w - 4.0, bus.eq_enabled, color_rgb, tokens)
                            .clicked()
                        {
                            open_eq = true;
                        }
                    } else {
                        let combo_w = (inner_w - 4.0).max(58.0);
                        let max_chars = ((combo_w - 20.0) / 6.3).floor().max(5.0) as usize;
                        let cur_label = output_devices
                            .iter()
                            .find(|d| d.id == bus.device_id)
                            .map(|d| d.label.as_str())
                            .unwrap_or("Default Speaker");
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
                    }

                    ui.add_space(6.0);

                    if studio_fader(
                        ui,
                        ("out_fader", &bus.id),
                        &mut bus.gain_db,
                        peak,
                        inner_w,
                        fader_h,
                        Some(color_rgb),
                        false,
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

    paint_glass_sheen(ui.painter(), frame_resp.response.rect, 11, tokens);
    open_eq
}

fn open_config_directory() {
    let Some(path) = config_path() else {
        return;
    };
    let Some(dir) = path.parent() else {
        return;
    };
    let _ = std::fs::create_dir_all(dir);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(dir).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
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

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.scroll.bar_width = 7.0;
    ctx.set_style(style);
}

impl eframe::App for MixerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let tokens = ThemeTokens::from_skin(self.config.skin, self.config.glass_opacity);
        let tr = Strings::for_lang(self.config.language);
        self.maybe_flush_save();

        self.draw_top_bar(ctx, tr, tokens);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg_window)
                    .inner_margin(Margin::symmetric(12, 10)),
            )
            .show(ctx, |ui| {
                // Soft blurred ambient backdrop painted behind frosted-glass strips & cards
                paint_glass_backdrop(
                    ui.painter(),
                    ui.max_rect(),
                    tokens,
                    self.config.ambient_backdrop && !self.config.low_gpu_mode,
                );

                match self.tab {
                    ActiveTab::Mixer => self.draw_mixer(ui, tr, tokens),
                    ActiveTab::Settings => self.draw_settings(ctx, ui, tr, tokens),
                }
            });

        self.draw_modal(ctx, tr, tokens);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.watcher_stop.store(true, Ordering::Relaxed);
        self.engine.stop();
        save_config(&self.config);
    }
}
