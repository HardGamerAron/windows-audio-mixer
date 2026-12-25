use crate::dsp::eq_response_db;
use crate::model::{db_to_norm, gain_to_db, norm_to_db, EqBand, FilterKind};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

#[derive(Clone, Copy)]
pub struct ThemeTokens {
    pub dark: bool,
    pub bg_window: Color32,
    pub bg_strip: Color32,
    pub bg_inset: Color32,
    pub border: Color32,
    pub text_strong: Color32,
    pub text_weak: Color32,
    pub knob_fill: Color32,
    pub knob_border: Color32,
}

impl ThemeTokens {
    pub fn from_mode(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg_window: Color32::from_rgb(0x0b, 0x0d, 0x10),
                bg_strip: Color32::from_rgb(0x13, 0x15, 0x1a),
                bg_inset: Color32::from_rgb(0x0c, 0x0e, 0x12),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                text_strong: Color32::from_rgb(0xf4, 0xf6, 0xfa),
                text_weak: Color32::from_rgb(0x8e, 0x96, 0xa3),
                knob_fill: Color32::from_rgb(0xf8, 0xfa, 0xfc),
                knob_border: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
            }
        } else {
            Self {
                dark: false,
                bg_window: Color32::from_rgb(0xe8, 0xec, 0xf2),
                bg_strip: Color32::from_rgb(0xf4, 0xf6, 0xfa),
                bg_inset: Color32::from_rgb(0xe3, 0xe8, 0xf0),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 34),
                text_strong: Color32::from_rgb(0x0f, 0x17, 0x2a),
                text_weak: Color32::from_rgb(0x47, 0x55, 0x69),
                knob_fill: Color32::from_rgb(0x0f, 0x17, 0x2a),
                knob_border: Color32::from_rgb(0xff, 0xff, 0xff),
            }
        }
    }
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn rgba(c: [u8; 3], a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 * (1.0 - t) + y as f32 * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// Slim studio vertical fader with live peak meter bar, dB ticks, white pill thumb,
/// drag + scroll wheel + double-click reset to 0 dB.
pub fn studio_fader(
    ui: &mut Ui,
    id_source: impl std::hash::Hash,
    gain_db: &mut f32,
    peak_linear: f32,
    height: f32,
    accent: Option<[u8; 3]>,
    show_corner_peak: bool,
    tokens: ThemeTokens,
) -> bool {
    let width = if show_corner_peak { 84.0 } else { 62.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let _id = ui.make_persistent_id(id_source);

    let mut changed = false;
    let pad_y = 10.0;
    let track_top = rect.top() + pad_y;
    let track_bottom = rect.bottom() - pad_y;
    let track_h = (track_bottom - track_top).max(20.0);

    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let norm = 1.0 - ((pos.y - track_top) / track_h).clamp(0.0, 1.0);
            *gain_db = norm_to_db(norm);
            changed = true;
        }
    }

    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.1 {
            *gain_db = (*gain_db + scroll_y * 0.06).clamp(-60.0, 12.0);
            changed = true;
        }
    }

    if response.double_clicked() {
        *gain_db = 0.0;
        changed = true;
    }

    let painter = ui.painter_at(rect);
    let track_x = rect.left() + 18.0;
    let track_w = 4.0;
    let track_rect = Rect::from_min_max(
        Pos2::new(track_x - track_w * 0.5, track_top),
        Pos2::new(track_x + track_w * 0.5, track_bottom),
    );

    let track_bg = match accent {
        Some(a) => rgba(a, if tokens.dark { 72 } else { 95 }),
        None => {
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 42)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 48)
            }
        }
    };
    painter.rect_filled(track_rect, CornerRadius::same(2), track_bg);

    // Live audio peak fill
    let peak_db = gain_to_db(peak_linear);
    if peak_linear > 0.0005 {
        let peak_norm = db_to_norm(peak_db);
        let fill_top = track_bottom - peak_norm * track_h;
        let fill_color = if peak_db >= -1.0 {
            Color32::from_rgb(0xef, 0x44, 0x44)
        } else {
            accent.map(rgb).unwrap_or(Color32::from_rgb(0x2e, 0xe6, 0xa6))
        };
        let fill_rect = Rect::from_min_max(
            Pos2::new(track_rect.left(), fill_top),
            Pos2::new(track_rect.right(), track_bottom),
        );
        painter.rect_filled(fill_rect, CornerRadius::same(2), fill_color);
    }

    // dB scale ticks and labels
    let ticks: [(f32, &str); 7] = [
        (12.0, "+12"),
        (6.0, "+6"),
        (0.0, "0"),
        (-6.0, "-6"),
        (-20.0, "-20"),
        (-40.0, "-40"),
        (-60.0, "-60"),
    ];
    let tick_color = tokens.text_weak.linear_multiply(if tokens.dark { 0.45 } else { 0.72 });
    let label_color = tokens.text_weak.linear_multiply(if tokens.dark { 0.72 } else { 0.92 });
    let font = FontId::monospace(9.0);

    for (db, lbl) in ticks {
        let y = track_bottom - db_to_norm(db) * track_h;
        painter.line_segment(
            [Pos2::new(track_x + 7.0, y), Pos2::new(track_x + 11.0, y)],
            Stroke::new(1.0_f32, tick_color),
        );
        painter.text(
            Pos2::new(track_x + 14.0, y),
            Align2::LEFT_CENTER,
            lbl,
            font.clone(),
            label_color,
        );
    }

    if show_corner_peak {
        let peak_txt = if peak_linear > 0.0002 {
            format!("{peak_db:.1}")
        } else {
            "---".to_string()
        };
        painter.text(
            Pos2::new(rect.right() - 2.0, track_bottom),
            Align2::RIGHT_CENTER,
            peak_txt,
            FontId::monospace(8.5),
            label_color,
        );
    }

    // Vertical pill fader thumb
    let norm = db_to_norm(*gain_db);
    let knob_y = track_bottom - norm * track_h;
    let knob_rect = Rect::from_center_size(Pos2::new(track_x, knob_y), Vec2::new(7.5, 20.0));
    painter.rect_filled(knob_rect, CornerRadius::same(4), tokens.knob_fill);
    painter.rect_stroke(
        knob_rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, tokens.knob_border),
        StrokeKind::Inside,
    );

    response.on_hover_text(format!("{:+.1} dB  (scroll to fine-tune, double-click = 0 dB)", *gain_db));
    changed
}

/// Full-width colored HW/BUS routing toggle pill button.
pub fn send_pill_button(
    ui: &mut Ui,
    label: &str,
    active: bool,
    color_rgb: [u8; 3],
    tokens: ThemeTokens,
) -> Response {
    let h = 21.0;
    let w = ui.available_width().max(40.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);

    let accent = rgb(color_rgb);
    let bg = if active {
        accent
    } else if response.hovered() {
        blend(tokens.bg_inset, accent, 0.22)
    } else {
        blend(tokens.bg_inset, accent, 0.08)
    };
    let border_col = if active {
        accent
    } else {
        rgba(color_rgb, if tokens.dark { 115 } else { 150 })
    };
    let text_col = if active {
        Color32::from_rgb(0x06, 0x09, 0x0c)
    } else if tokens.dark {
        blend(tokens.text_strong, accent, 0.72)
    } else {
        blend(Color32::from_rgb(0x0f, 0x17, 0x2a), accent, 0.55)
    };

    painter.rect_filled(rect, CornerRadius::same(5), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Inside,
    );

    let short = truncate_label(label, 14);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        short,
        FontId::proportional(9.5),
        text_col,
    );

    response
}

/// Compact rounded pill button for M / S / FX / EQ.
pub fn pill_action_button(
    ui: &mut Ui,
    label: &str,
    width: f32,
    height: f32,
    active: bool,
    active_bg: Color32,
    active_fg: Color32,
    tokens: ThemeTokens,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if active {
        active_bg
    } else if response.hovered() {
        blend(tokens.bg_inset, tokens.text_strong, 0.1)
    } else {
        tokens.bg_inset
    };
    let border = if active {
        active_bg
    } else {
        tokens.border
    };
    let fg = if active { active_fg } else { tokens.text_weak };

    painter.rect_filled(rect, CornerRadius::same((height * 0.5) as u8), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same((height * 0.5) as u8),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.0),
        fg,
    );

    response
}

/// Bottom purple-tinted `• EQ` quick-open pill button on each input strip.
pub fn bottom_eq_pill(ui: &mut Ui, tokens: ThemeTokens) -> Response {
    let w = ui.available_width().max(40.0);
    let h = 25.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);

    let purple = Color32::from_rgb(0xa7, 0x8b, 0xfa);
    let bg = if response.hovered() {
        Color32::from_rgba_unmultiplied(139, 92, 246, 48)
    } else {
        Color32::from_rgba_unmultiplied(139, 92, 246, 26)
    };
    let border = Color32::from_rgba_unmultiplied(139, 92, 246, if response.hovered() { 180 } else { 105 });
    let fg = if tokens.dark {
        blend(tokens.text_strong, purple, 0.68)
    } else {
        Color32::from_rgb(0x5b, 0x21, 0xb6)
    };

    painter.rect_filled(rect, CornerRadius::same(13), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let cx = rect.center().x;
    let cy = rect.center().y;
    painter.circle_filled(Pos2::new(cx - 12.0, cy), 2.5, purple);
    painter.text(
        Pos2::new(cx + 3.0, cy),
        Align2::CENTER_CENTER,
        "EQ",
        FontId::proportional(9.5),
        fg,
    );

    response
}

/// Compact section header with uppercase title and `- [count] +` stepper.
pub fn section_header_stepper(
    ui: &mut Ui,
    title: &str,
    count: usize,
    can_remove: bool,
    can_add: bool,
    tokens: ThemeTokens,
) -> (bool, bool) {
    let mut remove_clicked = false;
    let mut add_clicked = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            egui::RichText::new(title)
                .size(10.5)
                .strong()
                .color(tokens.text_weak),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let plus = ui
                .add_enabled(
                    can_add,
                    egui::Button::new(egui::RichText::new("+").size(12.0).strong())
                        .min_size(Vec2::new(19.0, 19.0))
                        .corner_radius(CornerRadius::same(4)),
                );
            if plus.clicked() {
                add_clicked = true;
            }
            ui.label(
                egui::RichText::new(format!("{count}"))
                    .size(10.5)
                    .monospace()
                    .strong()
                    .color(tokens.text_strong),
            );
            let minus = ui
                .add_enabled(
                    can_remove,
                    egui::Button::new(egui::RichText::new("−").size(12.0).strong())
                        .min_size(Vec2::new(19.0, 19.0))
                        .corner_radius(CornerRadius::same(4)),
                );
            if minus.clicked() {
                remove_clicked = true;
            }
        });
    });

    (remove_clicked, add_clicked)
}

/// Interactive Parametric EQ graph + band controls. Returns true if any band changed.
pub fn eq_editor_ui(
    ui: &mut Ui,
    bands: &mut Vec<EqBand>,
    enabled: &mut bool,
    sample_rate: f32,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;

    ui.horizontal(|ui| {
        if ui.checkbox(enabled, "EQ Active").changed() {
            changed = true;
        }
        if ui.button("Reset Flat").clicked() {
            for b in bands.iter_mut() {
                b.gain_db = 0.0;
                b.q = 0.7;
                b.enabled = true;
            }
            changed = true;
        }
        ui.weak("Drag nodes · Scroll wheel on node for Q");
    });

    ui.add_space(6.0);

    // Frequency response canvas (log 20 Hz .. 20 kHz, -12 .. +12 dB)
    let plot_w = ui.available_width().max(320.0);
    let plot_h = 190.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(plot_w, plot_h), Sense::drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(8), tokens.bg_inset);
    painter.rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, tokens.border),
        StrokeKind::Inside,
    );

    let min_freq = 20.0_f32;
    let max_freq = 20_000.0_f32;
    let freq_to_x = |f: f32| -> f32 {
        let t = (f.clamp(min_freq, max_freq) / min_freq).ln() / (max_freq / min_freq).ln();
        rect.left() + 34.0 + t * (rect.width() - 48.0)
    };
    let x_to_freq = |x: f32| -> f32 {
        let t = ((x - (rect.left() + 34.0)) / (rect.width() - 48.0).max(1.0)).clamp(0.0, 1.0);
        min_freq * (max_freq / min_freq).powf(t)
    };
    let db_to_y = |db: f32| -> f32 {
        let t = 1.0 - ((db.clamp(-12.0, 12.0) + 12.0) / 24.0);
        rect.top() + 14.0 + t * (rect.height() - 32.0)
    };
    let y_to_db = |y: f32| -> f32 {
        let t = ((y - (rect.top() + 14.0)) / (rect.height() - 32.0).max(1.0)).clamp(0.0, 1.0);
        12.0 - t * 24.0
    };

    // Grid lines
    let grid_col = tokens.border;
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = db_to_y(db);
        painter.line_segment(
            [Pos2::new(rect.left() + 34.0, y), Pos2::new(rect.right() - 14.0, y)],
            Stroke::new(if db == 0.0 { 1.3_f32 } else { 0.8_f32 }, grid_col),
        );
        painter.text(
            Pos2::new(rect.left() + 28.0, y),
            Align2::RIGHT_CENTER,
            format!("{db:+.0}"),
            FontId::monospace(8.5),
            tokens.text_weak,
        );
    }

    for (f, lbl) in [
        (50.0, "50"),
        (100.0, "100"),
        (200.0, "200"),
        (500.0, "500"),
        (1000.0, "1k"),
        (2000.0, "2k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
        (20000.0, "20k"),
    ] {
        let x = freq_to_x(f);
        painter.line_segment(
            [Pos2::new(x, rect.top() + 14.0), Pos2::new(x, rect.bottom() - 18.0)],
            Stroke::new(0.8_f32, grid_col),
        );
        painter.text(
            Pos2::new(x, rect.bottom() - 8.0),
            Align2::CENTER_CENTER,
            lbl,
            FontId::monospace(8.5),
            tokens.text_weak,
        );
    }

    // Combined frequency response curve
    let steps = 96;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let f = min_freq * (max_freq / min_freq).powf(t);
        let db = if *enabled {
            eq_response_db(bands, f, sample_rate)
        } else {
            0.0
        };
        pts.push(Pos2::new(freq_to_x(f), db_to_y(db)));
    }
    let curve_col = if *enabled {
        Color32::from_rgb(0x2e, 0xe6, 0xa6)
    } else {
        tokens.text_weak
    };
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, curve_col)));

    // Drag / scroll interaction on nearest band node
    let drag_id = ui.make_persistent_id("eq_drag_band");
    let mut active_drag: Option<usize> = ui.data_mut(|d| d.get_temp(drag_id));

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            let mut best = None;
            let mut best_d = 22.0_f32;
            for (idx, b) in bands.iter().enumerate() {
                let bp = Pos2::new(freq_to_x(b.freq_hz), db_to_y(b.gain_db));
                let dist = bp.distance(pos);
                if dist < best_d {
                    best_d = dist;
                    best = Some(idx);
                }
            }
            active_drag = best;
            ui.data_mut(|d| d.insert_temp(drag_id, active_drag));
        }
    } else if response.dragged() {
        if let (Some(idx), Some(pos)) = (active_drag, response.interact_pointer_pos()) {
            if let Some(b) = bands.get_mut(idx) {
                b.freq_hz = x_to_freq(pos.x);
                b.gain_db = y_to_db(pos.y);
                changed = true;
            }
        }
    } else if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Option<usize>>(drag_id));
    }

    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1 {
            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                if let Some((idx, _)) = bands
                    .iter()
                    .enumerate()
                    .map(|(i, b)| (i, Pos2::new(freq_to_x(b.freq_hz), db_to_y(b.gain_db)).distance(pos)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    if let Some(b) = bands.get_mut(idx) {
                        b.q = (b.q + scroll * 0.015).clamp(0.15, 12.0);
                        changed = true;
                    }
                }
            }
        }
    }

    // Paint band handles
    let band_colors: [Color32; 6] = [
        Color32::from_rgb(0x22, 0xd3, 0xee),
        Color32::from_rgb(0x2e, 0xe6, 0xa6),
        Color32::from_rgb(0xf5, 0x9e, 0x0b),
        Color32::from_rgb(0xc0, 0x84, 0xfc),
        Color32::from_rgb(0xf4, 0x72, 0xb6),
        Color32::from_rgb(0x60, 0xa5, 0xfa),
    ];
    for (idx, b) in bands.iter().enumerate() {
        let p = Pos2::new(freq_to_x(b.freq_hz), db_to_y(b.gain_db));
        let col = band_colors[idx % band_colors.len()];
        painter.circle_filled(p, 7.0, col);
        painter.circle_stroke(p, 7.0, Stroke::new(1.5_f32, Color32::WHITE));
        painter.text(
            p,
            Align2::CENTER_CENTER,
            format!("{}", idx + 1),
            FontId::monospace(8.5),
            Color32::from_rgb(0x06, 0x09, 0x0c),
        );
    }

    ui.add_space(8.0);

    // Compact horizontal band cards
    ui.horizontal_wrapped(|ui| {
        for (idx, b) in bands.iter_mut().enumerate() {
            egui::Frame::new()
                .fill(tokens.bg_strip)
                .stroke(Stroke::new(1.0_f32, tokens.border))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::same(7))
                .show(ui, |ui| {
                    ui.set_width(118.0);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut b.enabled, format!("B{}", idx + 1)).changed() {
                            changed = true;
                        }
                        egui::ComboBox::from_id_salt(("band_kind", idx))
                            .width(72.0)
                            .selected_text(b.kind.label())
                            .show_ui(ui, |ui| {
                                for k in FilterKind::ALL {
                                    if ui.selectable_value(&mut b.kind, k, k.label()).changed() {
                                        changed = true;
                                    }
                                }
                            });
                    });
                    if ui
                        .add(
                            egui::Slider::new(&mut b.freq_hz, 20.0..=20_000.0)
                                .logarithmic(true)
                                .text("Hz")
                                .max_decimals(0),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .add(egui::Slider::new(&mut b.gain_db, -12.0..=12.0).text("dB").max_decimals(1))
                        .changed()
                    {
                        changed = true;
                    }
                    if ui
                        .add(egui::Slider::new(&mut b.q, 0.2..=10.0).text("Q").max_decimals(2))
                        .changed()
                    {
                        changed = true;
                    }
                });
        }
    });

    changed
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    let upper = s.to_uppercase();
    if upper.chars().count() <= max_chars {
        upper
    } else {
        let mut out: String = upper.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Draggable vertical divider bar between console sections (INPUTS | HARDWARE | BUSES).
/// Returns `(drag_delta_x_if_dragged, double_clicked_to_reset)`.
pub fn section_divider_handle(
    ui: &mut Ui,
    height: f32,
    tooltip: &str,
    tokens: ThemeTokens,
) -> (Option<f32>, bool) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(12.0, height.max(200.0)), Sense::click_and_drag());
    let active = response.hovered() || response.dragged();
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    let painter = ui.painter_at(rect);
    let accent = Color32::from_rgb(0x2e, 0xe6, 0xa6);
    let line_col = if active {
        accent
    } else {
        tokens.border.linear_multiply(0.65)
    };
    let line_rect = Rect::from_center_size(rect.center(), Vec2::new(2.0, rect.height() - 12.0));
    painter.rect_filled(line_rect, CornerRadius::same(1), line_col);

    let grip_h = if active { 64.0 } else { 42.0 };
    let grip_rect = Rect::from_center_size(rect.center(), Vec2::new(4.0, grip_h));
    let grip_col = if active {
        accent
    } else {
        tokens.text_weak.linear_multiply(0.32)
    };
    painter.rect_filled(grip_rect, CornerRadius::same(2), grip_col);

    let resp = response.on_hover_text(tooltip);
    let delta = if resp.dragged() {
        let dx = resp.drag_delta().x;
        if dx.abs() > 0.01 {
            Some(dx)
        } else {
            None
        }
    } else {
        None
    };

    (delta, resp.double_clicked())
}

/// Subtle right-edge resize handle for individual channel strips.
pub fn strip_resize_edge(
    ui: &mut Ui,
    height: f32,
    tokens: ThemeTokens,
) -> (Option<f32>, bool) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(7.0, height.max(160.0)), Sense::click_and_drag());
    let active = response.hovered() || response.dragged();
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    let painter = ui.painter_at(rect);
    let grip_col = if active {
        Color32::from_rgb(0x2e, 0xe6, 0xa6)
    } else {
        tokens.border.linear_multiply(0.18)
    };
    let grip_h = if active { 64.0 } else { 28.0 };
    let grip_rect = Rect::from_center_size(rect.center(), Vec2::new(2.0, grip_h));
    painter.rect_filled(grip_rect, CornerRadius::same(1), grip_col);

    let resp = response.on_hover_text("Drag to resize column · Double-click to reset");
    let delta = if resp.dragged() {
        let dx = resp.drag_delta().x;
        if dx.abs() > 0.01 {
            Some(dx)
        } else {
            None
        }
    } else {
        None
    };

    (delta, resp.double_clicked())
}

/// Minimal empty-section slot shown when HARDWARE or BUSES has 0 channels so headers never crowd together.
pub fn empty_section_placeholder(ui: &mut Ui, width: f32, height: f32, tokens: ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(112.0), height.max(200.0)), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        CornerRadius::same(10),
        tokens.bg_strip.linear_multiply(0.45),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, tokens.border),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "—",
        FontId::proportional(14.0),
        tokens.text_weak.linear_multiply(0.6),
    );
}

