//! dB skálás szintmérő/fader és az EQ szerkesztő.
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke};
use windows_audio_mixer::{eq, DbExt};

/// (dB, relatív magasság): a 0 dB körüli tartomány nagyobb helyet kap.
const SCALE: [(f32, f32); 7] = [(-60.0, 0.0), (-40.0, 0.21), (-20.0, 0.42), (-6.0, 0.67), (0.0, 0.78), (6.0, 0.89), (12.0, 1.0)];

fn lerp_table(x: f32, from: impl Fn(&(f32, f32)) -> f32, to: impl Fn(&(f32, f32)) -> f32) -> f32 {
    for w in SCALE.windows(2) {
        if x <= from(&w[1]) {
            let t = ((x - from(&w[0])) / (from(&w[1]) - from(&w[0]))).max(0.0);
            return to(&w[0]) + t * (to(&w[1]) - to(&w[0]));
        }
    }
    to(&SCALE[6])
}

/// Szintmérő dB vonalakkal; ha van `fader`, ugyanezen a skálán húzható (dupla kattintás: 0 dB).
pub fn db_strip(ui: &mut egui::Ui, peak: f32, fader: Option<&mut f32>, height: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(70.0, height), Sense::click_and_drag());
    let track = Rect::from_min_max(pos2(rect.left() + 8.0, rect.top() + 8.0), pos2(rect.left() + 24.0, rect.bottom() - 8.0));
    let y = |db: f32| track.bottom() - lerp_table(db, |p| p.0, |p| p.1) * track.height();
    let painter = ui.painter();
    painter.rect_filled(track, 3.0, Color32::from_gray(35));
    if peak > 0.001 {
        let color = if peak >= 0.98 { Color32::RED } else if peak > 0.5 { Color32::GOLD } else { Color32::from_rgb(45, 170, 120) };
        painter.rect_filled(Rect::from_min_max(pos2(track.left(), y(peak.to_db())), track.max), 3.0, color);
    }
    for (db, _) in SCALE {
        let line = y(db);
        painter.line_segment([pos2(track.right() + 3.0, line), pos2(track.right() + 9.0, line)], Stroke::new(1.0_f32, Color32::GRAY));
        let text = if db > 0.0 { format!("+{db}") } else { format!("{db}") };
        painter.text(pos2(track.right() + 13.0, line), Align2::LEFT_CENTER, text, FontId::monospace(10.0), Color32::GRAY);
    }
    if let Some(value) = fader {
        if let Some(p) = response.interact_pointer_pos() {
            *value = lerp_table((track.bottom() - p.y) / track.height(), |p| p.1, |p| p.0);
        }
        if response.double_clicked() { *value = 0.0; }
        painter.rect_filled(Rect::from_center_size(pos2(track.center().x, y(*value)), vec2(24.0, 10.0)), 3.0, Color32::WHITE);
    }
}

const COLORS: [Color32; 8] = [Color32::from_rgb(96, 165, 250), Color32::from_rgb(168, 85, 247), Color32::from_rgb(236, 72, 153),
    Color32::from_rgb(239, 68, 68), Color32::from_rgb(245, 158, 11), Color32::from_rgb(163, 230, 53),
    Color32::from_rgb(45, 212, 191), Color32::from_rgb(34, 211, 238)];
const NAMES: [&str; 6] = ["PEAK", "LOW SHELF", "HIGH SHELF", "LOW PASS", "HIGH PASS", "NOTCH"];

pub fn eq_editor(ui: &mut egui::Ui, value: &mut eq::Eq) {
    ui.horizontal(|ui| {
        ui.toggle_value(&mut value.bypass, "BYPASS");
        if ui.add_enabled(value.bands.len() < 24, egui::Button::new("+ Sáv")).clicked() {
            value.bands.push(eq::Band { kind: eq::Kind::Peak, freq: 1000.0, gain: 0.0, q: 1.0 });
        }
        if ui.button("Alaphelyzet").clicked() { *value = Default::default(); }
        ui.weak("Pont húzása: frekvencia és erősítés, görgő a ponton: Q");
    });

    // Görbe: 20 Hz - 20 kHz logaritmikusan, +-18 dB.
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, Color32::from_gray(14));
    let x = |f: f32| rect.left() + (f / 20.0).ln() / 1000f32.ln() * rect.width();
    let y = |db: f32| rect.center().y - db / 18.0 * rect.height() / 2.0;
    let grid = Stroke::new(1.0_f32, Color32::from_gray(40));
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        painter.line_segment([pos2(x(f), rect.top()), pos2(x(f), rect.bottom())], grid);
        painter.text(pos2(x(f), rect.bottom() - 2.0), Align2::CENTER_BOTTOM, format!("{f}"), FontId::monospace(10.0), Color32::GRAY);
    }
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        painter.line_segment([pos2(rect.left(), y(db)), pos2(rect.right(), y(db))], grid);
        painter.text(pos2(rect.left() + 3.0, y(db)), Align2::LEFT_CENTER, format!("{db:+}"), FontId::monospace(10.0), Color32::GRAY);
    }
    let filters: Vec<_> = value.bands.iter().map(|b| b.filter(48000.0)).collect();
    let curve = (0..=300).map(|i| {
        let f = 20.0 * 1000f32.powf(i as f32 / 300.0);
        let db: f32 = if value.bypass { 0.0 } else { filters.iter().map(|b| b.response_db(f, 48000.0)).sum() };
        pos2(x(f), y(db))
    }).collect();
    painter.add(egui::Shape::line(curve, Stroke::new(2.0_f32, Color32::from_rgb(34, 211, 238))));
    for (i, band) in value.bands.iter_mut().enumerate() {
        let center = pos2(x(band.freq), y(band.gain));
        let dot = ui.interact(Rect::from_center_size(center, vec2(16.0, 16.0)), ui.id().with(("dot", i)), Sense::drag());
        if let (true, Some(p)) = (dot.dragged(), dot.interact_pointer_pos()) {
            band.freq = (20.0 * 1000f32.powf((p.x - rect.left()) / rect.width())).clamp(20.0, 20000.0);
            band.gain = ((rect.center().y - p.y) / (rect.height() / 2.0) * 18.0).clamp(-15.0, 15.0);
        }
        if dot.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            band.q = (band.q * (scroll * 0.005).exp()).clamp(0.1, 12.0);
        }
        painter.circle_filled(center, 7.0, COLORS[i % 8]);
    }

    // Sávkártyák.
    let mut remove = None;
    egui::ScrollArea::horizontal().show(ui, |ui| {
        ui.horizontal(|ui| {
            for (i, band) in value.bands.iter_mut().enumerate() {
                ui.push_id(i, |ui| ui.group(|ui| ui.vertical(|ui| {
                    ui.set_width(150.0);
                    ui.horizontal(|ui| {
                        ui.colored_label(COLORS[i % 8], format!("SÁV {}", i + 1));
                        if ui.small_button("x").clicked() { remove = Some(i); }
                    });
                    ui.columns(3, |c| {
                        for (col, (label, v, min, max)) in c.iter_mut().zip([("FREQ", &mut band.freq, 20.0, 20000.0),
                            ("GAIN", &mut band.gain, -15.0, 15.0), ("Q", &mut band.q, 0.1, 12.0)]) {
                            col.label(label);
                            col.spacing_mut().slider_width = 130.0;
                            col.add(egui::Slider::new(v, min..=max).vertical().show_value(false).logarithmic(min > 0.0));
                            col.add(egui::DragValue::new(v).range(min..=max).max_decimals(1).speed(if max > 100.0 { 10.0 } else { 0.1 }));
                        }
                    });
                    egui::ComboBox::from_id_salt("kind").selected_text(NAMES[band.kind as usize]).show_ui(ui, |ui| {
                        for kind in eq::Kind::ALL { ui.selectable_value(&mut band.kind, kind, NAMES[kind as usize]); }
                    });
                })));
            }
        });
    });
    if let Some(i) = remove { value.bands.remove(i); }
}
