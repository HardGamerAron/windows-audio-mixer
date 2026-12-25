use crate::audio::AudioEngine;
use crate::model::{
    bus_rgb, default_eq_bands, hardware_rgb, load_config, save_config, AppConfig, InputChannel,
    InputFx, OutputBus, DEFAULT_DEVICE_ID, VIRTUAL_SILENT_ID,
};
use crate::ui_widgets::{
    bottom_eq_pill, empty_section_placeholder, eq_editor_ui, pill_action_button, rgb, rgba,
    section_divider_handle, section_header_stepper, send_pill_button, strip_resize_edge,
    studio_fader, ThemeTokens,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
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

pub struct MixerApp {
    config: AppConfig,
    engine: AudioEngine,
    tab: ActiveTab,
    modal: Option<ModalTarget>,
    dirty_since: Option<Instant>,
}

impl MixerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = load_config();
        let mut engine = AudioEngine::new();
        if config.auto_start_engine {
            engine.start(&config);
        }
        apply_visuals(&cc.egui_ctx, config.dark_mode);
        Self {
            config,
            engine,
            tab: ActiveTab::Mixer,
            modal: None,
            dirty_since: None,
        }
    }

    fn mark_dirty(&mut self) {
        self.engine.sync_params(&self.config);
        self.dirty_since = Some(Instant::now());
    }

    fn mark_layout_dirty(&mut self) {
        self.dirty_since = Some(Instant::now());
    }

    fn restart_engine_if_running(&mut self) {
        if self.engine.running {
            self.engine.start(&self.config);
        } else {
            self.engine.sync_params(&self.config);
        }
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

    fn draw_top_bar(&mut self, ctx: &egui::Context, tokens: ThemeTokens) {
        egui::TopBottomPanel::top("top_nav")
            .exact_height(46.0)
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg_strip)
                    .stroke(Stroke::new(1.0_f32, tokens.border))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    if ui
                        .selectable_label(
                            self.tab == ActiveTab::Mixer,
                            RichText::new("Mixer & EQ").strong(),
                        )
                        .clicked()
                    {
                        self.tab = ActiveTab::Mixer;
                    }
                    if ui
                        .selectable_label(
                            self.tab == ActiveTab::Settings,
                            RichText::new("Settings").strong(),
                        )
                        .clicked()
                    {
                        self.tab = ActiveTab::Settings;
                    }

                    ui.separator();

                    let status_col = if self.engine.running {
                        Color32::from_rgb(0x2e, 0xe6, 0xa6)
                    } else {
                        tokens.text_weak
                    };
                    let status_text = if self.engine.running {
                        format!(
                            "{:.1} kHz · RUNNING",
                            self.engine.active_sample_rate as f32 / 1000.0
                        )
                    } else {
                        "STOPPED".to_string()
                    };
                    ui.label(
                        RichText::new(status_text)
                            .monospace()
                            .size(11.0)
                            .color(status_col),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_label = if self.config.dark_mode {
                            "Light"
                        } else {
                            "Dark"
                        };
                        if ui.button(theme_label).clicked() {
                            self.config.dark_mode = !self.config.dark_mode;
                            apply_visuals(ctx, self.config.dark_mode);
                            self.mark_layout_dirty();
                        }

                        let engine_btn = if self.engine.running { "Stop" } else { "Start" };
                        if ui.button(RichText::new(engine_btn).strong()).clicked() {
                            if self.engine.running {
                                self.engine.stop();
                            } else {
                                self.engine.start(&self.config);
                            }
                        }
                    });
                });
            });
    }

    fn draw_mixer(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        if let Some(err) = &self.engine.last_error {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 36))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xef, 0x44, 0x44)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(err).color(Color32::from_rgb(0xfc, 0xa5, 0xa5)));
                });
            ui.add_space(6.0);
        }

        let total_h = ui.available_height().max(380.0);
        let strip_h = (total_h - 46.0).max(330.0);

        let hw_indices = self.config.hardware_indices();
        let bus_indices = self.config.virtual_indices();
        let hw_count = hw_indices.len();
        let bus_count = bus_indices.len();
        let any_solo = self.config.has_any_solo();

        let default_in_w = self.config.input_strip_width;
        let default_out_w = self.config.out_strip_width;

        let mut add_input = false;
        let mut remove_last_input = false;
        let mut remove_input_id: Option<String> = None;

        let mut add_hw = false;
        let mut remove_last_hw = false;
        let mut add_bus = false;
        let mut remove_last_bus = false;
        let mut remove_bus_id: Option<String> = None;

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

        let input_devices = self.engine.input_devices.clone();
        let output_devices = self.engine.output_devices.clone();

        // Compute natural section widths so headers never crowd together even with 0 outputs
        let auto_inputs_w = ((self.config.inputs.len().max(1) as f32) * (default_in_w + 10.0))
            .max(240.0);
        let inputs_w = self.config.inputs_section_width.unwrap_or(auto_inputs_w).max(220.0);

        let auto_hw_w = ((hw_count.max(1) as f32) * (default_out_w + 10.0)).max(156.0);
        let hw_w = self.config.hardware_section_width.unwrap_or(auto_hw_w).max(156.0);

        let bus_w = ((bus_count.max(1) as f32) * (default_out_w + 10.0)).max(156.0);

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
                                "INPUTS",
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
                                        let send_rows = hw_count + bus_count;
                                        let send_overhead = (send_rows as f32) * 24.0
                                            + if hw_count > 0 { 16.0 } else { 0.0 }
                                            + if bus_count > 0 { 16.0 } else { 0.0 };
                                        let fader_h =
                                            (total_h - 196.0 - send_overhead).clamp(110.0, 460.0);

                                        if self.config.inputs.is_empty() {
                                            empty_section_placeholder(ui, 180.0, strip_h, tokens);
                                        }

                                        for ch in &mut self.config.inputs {
                                            let key = format!("in:{}", ch.id);
                                            let strip_w = self
                                                .config
                                                .strip_widths
                                                .get(&key)
                                                .copied()
                                                .unwrap_or(default_in_w)
                                                .clamp(148.0, 460.0);
                                            let peak = self.engine.meters.read_input_peak(&ch.id);
                                            let muted = ch.mute;
                                            let soloed = ch.solo;
                                            let dimmed = any_solo && !soloed;

                                            egui::Frame::new()
                                                .fill(tokens.bg_strip)
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    if peak > 0.02 && !muted && !dimmed {
                                                        rgba([0x2e, 0xe6, 0xa6], 115)
                                                    } else {
                                                        tokens.border
                                                    },
                                                ))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::symmetric(9, 7))
                                                .show(ui, |ui| {
                                                    ui.set_width(strip_w - 18.0);
                                                    ui.set_min_height(strip_h - 16.0);

                                                    // Dedicated top row so delete button never overlaps title
                                                    ui.horizontal(|ui| {
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                if ui
                                                                    .small_button(
                                                                        RichText::new("×")
                                                                            .color(tokens.text_weak),
                                                                    )
                                                                    .on_hover_text(
                                                                        "Delete input channel",
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    remove_input_id =
                                                                        Some(ch.id.clone());
                                                                }
                                                            },
                                                        );
                                                    });

                                                    // Editable uppercase name on its own row
                                                    let name_resp = ui.add(
                                                        egui::TextEdit::singleline(&mut ch.label)
                                                            .horizontal_align(egui::Align::Center)
                                                            .font(egui::FontId::proportional(12.5))
                                                            .frame(false),
                                                    );
                                                    if name_resp.changed() {
                                                        ch.label = ch.label.to_uppercase();
                                                        changed = true;
                                                    }

                                                    ui.add_space(4.0);

                                                    // Device dropdown + FX patch button
                                                    ui.horizontal(|ui| {
                                                        let cur_label = input_devices
                                                            .iter()
                                                            .find(|d| d.id == ch.device_id)
                                                            .map(|d| d.label.as_str())
                                                            .unwrap_or("Default Microphone");
                                                        egui::ComboBox::from_id_salt((
                                                            "in_dev", &ch.id,
                                                        ))
                                                        .width((strip_w - 54.0).max(76.0))
                                                        .selected_text(cur_label)
                                                        .show_ui(ui, |ui| {
                                                            for d in &input_devices {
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

                                                        let fx_btn = pill_action_button(
                                                            ui,
                                                            "FX",
                                                            26.0,
                                                            22.0,
                                                            ch.use_fx,
                                                            Color32::from_rgb(0x22, 0xd3, 0xee),
                                                            Color32::from_rgb(0x06, 0x13, 0x17),
                                                            tokens,
                                                        );
                                                        if fx_btn.clicked() {
                                                            open_modal = Some(
                                                                ModalTarget::InputFx(ch.id.clone()),
                                                            );
                                                        }
                                                    });

                                                    ui.add_space(4.0);

                                                    // Centered vertical fader
                                                    ui.vertical_centered(|ui| {
                                                        if studio_fader(
                                                            ui,
                                                            ("in_fader", &ch.id),
                                                            &mut ch.gain_db,
                                                            peak,
                                                            fader_h,
                                                            None,
                                                            true,
                                                            tokens,
                                                        ) {
                                                            changed = true;
                                                        }
                                                    });

                                                    // HW Send Matrix
                                                    if !hw_meta.is_empty() {
                                                        ui.add_space(4.0);
                                                        ui.label(
                                                            RichText::new("HW")
                                                                .size(8.5)
                                                                .strong()
                                                                .color(tokens.text_weak),
                                                        );
                                                        ui.spacing_mut().item_spacing.y = 3.0;
                                                        for (hw_id, hw_label, col) in &hw_meta {
                                                            let active = ch
                                                                .output_ids
                                                                .iter()
                                                                .any(|x| x == hw_id);
                                                            if send_pill_button(
                                                                ui, hw_label, active, *col, tokens,
                                                            )
                                                            .clicked()
                                                            {
                                                                toggle_sends.push((
                                                                    ch.id.clone(),
                                                                    hw_id.clone(),
                                                                ));
                                                            }
                                                        }
                                                    }

                                                    // BUS Send Matrix
                                                    if !bus_meta.is_empty() {
                                                        ui.add_space(5.0);
                                                        ui.label(
                                                            RichText::new("BUS")
                                                                .size(8.5)
                                                                .strong()
                                                                .color(tokens.text_weak),
                                                        );
                                                        ui.spacing_mut().item_spacing.y = 3.0;
                                                        for (bus_id, bus_label, col) in &bus_meta {
                                                            let active = ch
                                                                .output_ids
                                                                .iter()
                                                                .any(|x| x == bus_id);
                                                            if send_pill_button(
                                                                ui, bus_label, active, *col, tokens,
                                                            )
                                                            .clicked()
                                                            {
                                                                toggle_sends.push((
                                                                    ch.id.clone(),
                                                                    bus_id.clone(),
                                                                ));
                                                            }
                                                        }
                                                    }

                                                    ui.add_space(6.0);

                                                    // M / S / FX row
                                                    let btn_w =
                                                        ((ui.available_width() - 8.0) / 3.0)
                                                            .max(28.0);
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 4.0;
                                                        if pill_action_button(
                                                            ui,
                                                            "M",
                                                            btn_w,
                                                            23.0,
                                                            ch.mute,
                                                            Color32::from_rgb(0xef, 0x44, 0x44),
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
                                                            Color32::from_rgb(0xf5, 0x9e, 0x0b),
                                                            Color32::from_rgb(0x0b, 0x09, 0x04),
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
                                                            Color32::from_rgb(0x2e, 0xe6, 0xa6),
                                                            Color32::from_rgb(0x04, 0x13, 0x0d),
                                                            tokens,
                                                        )
                                                        .clicked()
                                                        {
                                                            ch.use_fx = !ch.use_fx;
                                                            changed = true;
                                                        }
                                                    });

                                                    ui.add_space(4.0);
                                                    if bottom_eq_pill(ui, tokens).clicked() {
                                                        open_modal = Some(ModalTarget::InputFx(
                                                            ch.id.clone(),
                                                        ));
                                                    }
                                                });

                                            let (dx, reset) =
                                                strip_resize_edge(ui, strip_h, tokens);
                                            if let Some(d) = dx {
                                                strip_resizes.push((
                                                    key.clone(),
                                                    (strip_w + d).clamp(148.0, 460.0),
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
                    let (dx_in, reset_in) = section_divider_handle(
                        ui,
                        total_h,
                        "Drag to resize between Inputs and Hardware · Double-click to reset",
                        tokens,
                    );
                    if let Some(d) = dx_in {
                        self.config.inputs_section_width =
                            Some((inputs_w + d).clamp(220.0, 1400.0));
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
                                "HARDWARE",
                                hw_count,
                                hw_count > 0,
                                self.config.outputs.len() < 12,
                                tokens,
                            );
                            remove_last_hw = rem;
                            add_hw = add;
                            ui.add_space(6.0);

                            let src_counts: Vec<usize> = hw_indices
                                .iter()
                                .map(|&idx| {
                                    self.config
                                        .count_sources_for_bus(&self.config.outputs[idx].id)
                                })
                                .collect();

                            egui::ScrollArea::horizontal()
                                .id_salt("hw_section_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        let out_fader_h = (total_h - 196.0).clamp(180.0, 620.0);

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
                                            let src_n = src_counts[pos];
                                            let bus = &mut self.config.outputs[idx];
                                            let key = format!("out:{}", bus.id);
                                            let strip_w = self
                                                .config
                                                .strip_widths
                                                .get(&key)
                                                .copied()
                                                .unwrap_or(default_out_w)
                                                .clamp(92.0, 260.0);
                                            let peak = self.engine.meters.read_output_peak(&bus.id);
                                            if draw_output_strip(
                                                ui,
                                                bus,
                                                col,
                                                src_n,
                                                peak,
                                                out_fader_h,
                                                strip_w,
                                                &output_devices,
                                                tokens,
                                                &mut changed,
                                                &mut restart_needed,
                                                &mut remove_bus_id,
                                            ) {
                                                open_modal =
                                                    Some(ModalTarget::BusEq(bus.id.clone()));
                                            }
                                            let (dx, reset) =
                                                strip_resize_edge(ui, strip_h, tokens);
                                            if let Some(d) = dx {
                                                strip_resizes.push((
                                                    key.clone(),
                                                    (strip_w + d).clamp(92.0, 260.0),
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
                    let (dx_hw, reset_hw) = section_divider_handle(
                        ui,
                        total_h,
                        "Drag to resize between Hardware and Buses · Double-click to reset",
                        tokens,
                    );
                    if let Some(d) = dx_hw {
                        self.config.hardware_section_width =
                            Some((hw_w + d).clamp(156.0, 900.0));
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
                                "BUSES",
                                bus_count,
                                bus_count > 0,
                                self.config.outputs.len() < 12,
                                tokens,
                            );
                            remove_last_bus = rem;
                            add_bus = add;
                            ui.add_space(6.0);

                            let src_counts: Vec<usize> = bus_indices
                                .iter()
                                .map(|&idx| {
                                    self.config
                                        .count_sources_for_bus(&self.config.outputs[idx].id)
                                })
                                .collect();

                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let out_fader_h = (total_h - 196.0).clamp(180.0, 620.0);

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
                                    let src_n = src_counts[pos];
                                    let bus = &mut self.config.outputs[idx];
                                    let key = format!("out:{}", bus.id);
                                    let strip_w = self
                                        .config
                                        .strip_widths
                                        .get(&key)
                                        .copied()
                                        .unwrap_or(default_out_w)
                                        .clamp(92.0, 260.0);
                                    let peak = self.engine.meters.read_output_peak(&bus.id);
                                    if draw_output_strip(
                                        ui,
                                        bus,
                                        col,
                                        src_n,
                                        peak,
                                        out_fader_h,
                                        strip_w,
                                        &output_devices,
                                        tokens,
                                        &mut changed,
                                        &mut restart_needed,
                                        &mut remove_bus_id,
                                    ) {
                                        open_modal = Some(ModalTarget::BusEq(bus.id.clone()));
                                    }
                                    let (dx, reset) = strip_resize_edge(ui, strip_h, tokens);
                                    if let Some(d) = dx {
                                        strip_resizes.push((
                                            key.clone(),
                                            (strip_w + d).clamp(92.0, 260.0),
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

        // Apply deferred layout changes
        for (k, w) in strip_resizes {
            self.config.strip_widths.insert(k, w);
            layout_changed = true;
        }
        for k in strip_resets {
            self.config.strip_widths.remove(&k);
            layout_changed = true;
        }

        // Apply deferred audio/routing mutations
        for (in_id, out_id) in toggle_sends {
            self.config.toggle_input_output(&in_id, &out_id);
            changed = true;
        }
        if let Some(id) = remove_input_id {
            self.config.inputs.retain(|c| c.id != id);
            restart_needed = true;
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
        if let Some(id) = remove_bus_id {
            self.config.remove_output_bus(&id);
            restart_needed = true;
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

    fn draw_settings(&mut self, ui: &mut egui::Ui, tokens: ThemeTokens) {
        let mut save_now = false;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Native Audio & Console Settings");
            ui.add_space(10.0);

            egui::Frame::new()
                .fill(tokens.bg_strip)
                .stroke(Stroke::new(1.0_f32, tokens.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_max_width(580.0);
                    if ui
                        .checkbox(
                            &mut self.config.auto_start_engine,
                            "Auto-start audio engine on launch",
                        )
                        .changed()
                    {
                        save_now = true;
                    }
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Slider::new(&mut self.config.input_strip_width, 150.0..=320.0)
                                .text("Default input strip width (px)"),
                        )
                        .changed()
                    {
                        save_now = true;
                    }
                    if ui
                        .add(
                            egui::Slider::new(&mut self.config.out_strip_width, 96.0..=200.0)
                                .text("Default output / bus strip width (px)"),
                        )
                        .changed()
                    {
                        save_now = true;
                    }
                    ui.add_space(6.0);
                    if ui.button("Reset All Resized Columns & Dividers").clicked() {
                        self.config.inputs_section_width = None;
                        self.config.hardware_section_width = None;
                        self.config.strip_widths.clear();
                        save_now = true;
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Refresh Audio Devices").clicked() {
                            self.engine.refresh_devices();
                        }
                        if ui.button("Restart Audio Engine").clicked() {
                            self.engine.start(&self.config);
                        }
                    });
                    ui.add_space(8.0);
                    if let Some(p) = crate::model::config_path() {
                        ui.label(
                            RichText::new(format!("Config file: {}", p.display()))
                                .monospace()
                                .size(11.0)
                                .color(tokens.text_weak),
                        );
                    }
                    ui.add_space(4.0);
                    ui.weak("Runs natively via eframe/egui + cpal (WASAPI) with no WebView2 or Chromium overhead.");
                });
        });

        if save_now {
            self.mark_layout_dirty();
        }
    }

    fn draw_modal(&mut self, ctx: &egui::Context, tokens: ThemeTokens) {
        let Some(target) = self.modal.clone() else {
            return;
        };
        let mut keep_open = true;
        let mut changed = false;
        let sr = self.engine.active_sample_rate as f32;

        match target {
            ModalTarget::InputFx(in_id) => {
                if let Some(ch) = self.config.inputs.iter_mut().find(|c| c.id == in_id) {
                    egui::Window::new(format!("FX Rack & EQ — {}", ch.label))
                        .open(&mut keep_open)
                        .default_width(680.0)
                        .resizable(true)
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut ch.use_fx, "FX Enabled").changed() {
                                    changed = true;
                                }
                            });
                            ui.separator();
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut ch.fx.gate_enabled, "Noise Gate").changed() {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut ch.fx.gate_threshold_db,
                                            -80.0..=-10.0,
                                        )
                                        .text("Thresh dB"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut ch.fx.comp_enabled, "Compressor").changed() {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut ch.fx.comp_threshold_db,
                                            -48.0..=0.0,
                                        )
                                        .text("Thresh dB"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        egui::Slider::new(&mut ch.fx.comp_ratio, 1.0..=12.0)
                                            .text("Ratio"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        egui::Slider::new(&mut ch.fx.comp_makeup_db, 0.0..=18.0)
                                            .text("Makeup dB"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.separator();
                            if eq_editor_ui(
                                ui,
                                &mut ch.fx.eq_bands,
                                &mut ch.fx.eq_enabled,
                                sr,
                                tokens,
                            ) {
                                changed = true;
                            }
                        });
                } else {
                    keep_open = false;
                }
            }
            ModalTarget::BusEq(bus_id) => {
                if let Some(bus) = self.config.outputs.iter_mut().find(|b| b.id == bus_id) {
                    egui::Window::new(format!("EQ — OUTPUT: {}", bus.label))
                        .open(&mut keep_open)
                        .default_width(680.0)
                        .resizable(true)
                        .show(ctx, |ui| {
                            if eq_editor_ui(ui, &mut bus.eq_bands, &mut bus.eq_enabled, sr, tokens)
                            {
                                changed = true;
                            }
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
}

#[allow(clippy::too_many_arguments)]
fn draw_output_strip(
    ui: &mut egui::Ui,
    bus: &mut OutputBus,
    color_rgb: [u8; 3],
    src_count: usize,
    peak: f32,
    fader_h: f32,
    strip_w: f32,
    output_devices: &[crate::audio::DeviceEntry],
    tokens: ThemeTokens,
    changed: &mut bool,
    restart_needed: &mut bool,
    remove_bus_id: &mut Option<String>,
) -> bool {
    let mut open_eq = false;
    let accent = rgb(color_rgb);

    egui::Frame::new()
        .fill(crate::ui_widgets::blend(tokens.bg_strip, accent, 0.05))
        .stroke(Stroke::new(
            1.0_f32,
            rgba(
                color_rgb,
                if peak > 0.02 && !bus.mute { 235 } else { 155 },
            ),
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(7, 7))
        .show(ui, |ui| {
            ui.set_width(strip_w - 14.0);
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(RichText::new("×").size(10.0).color(tokens.text_weak))
                            .on_hover_text("Delete output bus")
                            .clicked()
                        {
                            *remove_bus_id = Some(bus.id.clone());
                        }
                    });
                });

                let name_col = if tokens.dark {
                    accent
                } else {
                    crate::ui_widgets::blend(accent, Color32::from_rgb(0x0f, 0x17, 0x2a), 0.28)
                };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut bus.label)
                        .horizontal_align(egui::Align::Center)
                        .text_color(name_col)
                        .font(egui::FontId::proportional(11.0))
                        .frame(false),
                );
                if resp.changed() {
                    bus.label = bus.label.to_uppercase();
                    *changed = true;
                }

                ui.label(
                    RichText::new(format!("{src_count} SRC"))
                        .monospace()
                        .size(9.0)
                        .color(rgba(color_rgb, 190)),
                );

                ui.add_space(3.0);

                if bus.is_virtual {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("EQ").size(9.5).strong())
                                .min_size(Vec2::new(strip_w - 20.0, 22.0))
                                .corner_radius(CornerRadius::same(5)),
                        )
                        .clicked()
                    {
                        open_eq = true;
                    }
                } else {
                    let cur_label = output_devices
                        .iter()
                        .find(|d| d.id == bus.device_id)
                        .map(|d| d.label.as_str())
                        .unwrap_or("Default Speaker");
                    egui::ComboBox::from_id_salt(("out_dev", &bus.id))
                        .width((strip_w - 22.0).max(66.0))
                        .selected_text(cur_label)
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

                ui.add_space(4.0);

                if studio_fader(
                    ui,
                    ("out_fader", &bus.id),
                    &mut bus.gain_db,
                    peak,
                    fader_h,
                    Some(color_rgb),
                    false,
                    tokens,
                ) {
                    *changed = true;
                }

                ui.add_space(4.0);

                if pill_action_button(
                    ui,
                    "M",
                    strip_w - 20.0,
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

                ui.add_space(5.0);
                let (dot_rect, _) =
                    ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    dot_rect.center(),
                    4.5,
                    if bus.mute {
                        rgba(color_rgb, 110)
                    } else {
                        accent
                    },
                );
            });
        });

    open_eq
}

fn apply_visuals(ctx: &egui::Context, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let tokens = ThemeTokens::from_mode(dark);
    visuals.window_fill = tokens.bg_window;
    visuals.panel_fill = tokens.bg_window;
    visuals.extreme_bg_color = tokens.bg_inset;
    ctx.set_visuals(visuals);
}

impl eframe::App for MixerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let tokens = ThemeTokens::from_mode(self.config.dark_mode);
        self.maybe_flush_save();

        self.draw_top_bar(ctx, tokens);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg_window)
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| match self.tab {
                ActiveTab::Mixer => self.draw_mixer(ui, tokens),
                ActiveTab::Settings => self.draw_settings(ui, tokens),
            });

        self.draw_modal(ctx, tokens);

        // Keep CPU near 0% when audio engine is stopped; smooth ~30fps meters when active
        if self.engine.running {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.stop();
        save_config(&self.config);
    }
}
