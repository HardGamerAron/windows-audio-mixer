//! The DSP window, restyled as a two-pane studio chain editor.
//!
//! Left rail: the ordered node list with per-node bypass (BYP) and remove (X).
//! Right pane: the selected node's parameters, grouped into collapsible
//! BEGINNER / INTERMEDIATE tiers, with thin studio sliders and a parameter-driven
//! visual panel on the far right (dial, meters, gain curve, frequency band…).
use crate::i18n::Strings;
use crate::model::InputChannel;
use crate::nodes::{DspNode, NodeKind, Param};
use crate::ui_widgets::{blend, eq_editor_ui, ThemeTokens, truncate_chars};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Painter, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

const ORANGE: Color32 = Color32::from_rgb(0xE6, 0x9A, 0x3C);
const VIOLET: Color32 = Color32::from_rgb(0xB0, 0x7A, 0xF2);
const HANDLE: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEC);
const TICKS: [f32; 9] = [0.0, -3.0, -6.0, -12.0, -20.0, -30.0, -40.0, -50.0, -60.0];

#[derive(Default)]
pub struct DspUi {
    pub adding: bool,
    pub search: String,
    /// Id of the node shown in the right pane.
    pub selected: Option<u64>,
    /// Collapse state of the [BEGINNER, INTERMEDIATE, ADVANCED] tiers.
    pub open: [bool; 3],
}

pub struct DspResponse {
    pub changed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn dsp_rack(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut Vec<DspNode>,
    next_id: &mut u64,
    // (id, label) of the channels a sidechain node may listen to.
    sidechains: &[(String, String)],
    sample_rate: f32,
    tr: &Strings,
    tokens: ThemeTokens,
) -> DspResponse {
    if state.adding {
        return DspResponse { changed: picker(ui, state, nodes, next_id, tr, tokens) };
    }

    let mut changed = false;
    let mut remove = None;
    let mut swap = None;

    let avail = ui.available_size();
    let rail_w = (avail.x * 0.34).clamp(150.0, 220.0);
    let pane_w = (avail.x - rail_w - 14.0).max(200.0);

    ui.allocate_ui(Vec2::new(rail_w, avail.y), |ui| {
        rail_ui(ui, state, nodes, tr, tokens, &mut changed, &mut remove, &mut swap);
    });
    ui.add_space(14.0);
    ui.allocate_ui(Vec2::new(pane_w, avail.y), |ui| {
        pane_ui(ui, state, nodes, sidechains, sample_rate, tr, tokens, &mut changed);
    });

    if let Some((a, b)) = swap {
        nodes.swap(a, b);
        changed = true;
    }
    if let Some(i) = remove {
        nodes.remove(i);
        changed = true;
    }
    DspResponse { changed }
}

// ---------------------------------------------------------------- left rail

#[allow(clippy::too_many_arguments)]
fn rail_ui(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut Vec<DspNode>,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
    remove: &mut Option<usize>,
    swap: &mut Option<(usize, usize)>,
) {
    let h = ui.available_height();
    egui::ScrollArea::vertical()
        .id_salt("dsp_rail")
        .auto_shrink([false, true])
        .max_height((h - 40.0).max(80.0))
        .show(ui, |ui| {
            let count = nodes.len();
            for (i, node) in nodes.iter_mut().enumerate() {
                let selected = state.selected == Some(node.id);
                rail_row(
                    ui,
                    i,
                    count,
                    node,
                    selected,
                    tr,
                    tokens,
                    changed,
                    remove,
                    swap,
                    &mut state.selected,
                );
                ui.add_space(4.0);
            }
            if nodes.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr.dsp_no_fx_rail)
                        .monospace()
                        .size(9.5)
                        .color(tokens.text_weak),
                );
            }
        });
    ui.add_space(8.0);
    if add_node_button(ui, tr, tokens).clicked() {
        state.adding = true;
        state.search.clear();
    }
}

#[allow(clippy::too_many_arguments)]
fn rail_row(
    ui: &mut Ui,
    i: usize,
    count: usize,
    node: &mut DspNode,
    selected: bool,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
    remove: &mut Option<usize>,
    swap: &mut Option<(usize, usize)>,
    selected_out: &mut Option<u64>,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter_at(rect);
    if selected {
        p.rect(
            rect,
            CornerRadius::same(4),
            tokens.bg_inset,
            Stroke::new(1.0_f32, tokens.accent_mint),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        p.rect(
            rect,
            CornerRadius::same(4),
            blend(tokens.bg_strip, tokens.bg_inset, 0.5),
            Stroke::NONE,
            StrokeKind::Inside,
        );
    }
    let cy = rect.center().y;
    // Drag-handle grip: two short lines.
    let gx = rect.left() + 9.0;
    p.line_segment(
        [Pos2::new(gx - 3.0, cy - 2.0), Pos2::new(gx + 3.0, cy - 2.0)],
        Stroke::new(1.0_f32, tokens.text_weak),
    );
    p.line_segment(
        [Pos2::new(gx - 3.0, cy + 2.0), Pos2::new(gx + 3.0, cy + 2.0)],
        Stroke::new(1.0_f32, tokens.text_weak),
    );
    // Name.
    let name = truncate_chars(node.kind.name(), 10);
    p.text(
        Pos2::new(rect.left() + 20.0, cy),
        Align2::LEFT_CENTER,
        name,
        FontId::monospace(10.5),
        if selected { tokens.text_strong } else { tokens.text_mid },
    );

    // Reorder chevrons (only on the selected row, if there is room).
    if selected && rect.width() >= 190.0 {
        let up = Rect::from_min_size(Pos2::new(rect.right() - 98.0, cy - 7.0), Vec2::new(15.0, 14.0));
        let dn = Rect::from_min_size(Pos2::new(rect.right() - 81.0, cy - 7.0), Vec2::new(15.0, 14.0));
        let up_r = ui.allocate_rect(up, Sense::click());
        let dn_r = ui.allocate_rect(dn, Sense::click());
        let can_up = i > 0;
        let can_dn = i + 1 < count;
        let dim = blend(tokens.bg_inset, tokens.text_weak, 0.35);
        p.text(
            up.center(),
            Align2::CENTER_CENTER,
            "^",
            FontId::monospace(9.0),
            if can_up { tokens.text_weak } else { dim },
        );
        p.text(
            dn.center(),
            Align2::CENTER_CENTER,
            "v",
            FontId::monospace(9.0),
            if can_dn { tokens.text_weak } else { dim },
        );
        if up_r.clicked() && can_up {
            *swap = Some((i, i - 1));
        }
        if dn_r.clicked() && can_dn {
            *swap = Some((i, i + 1));
        }
        up_r.on_hover_text(tr.dsp_move_up);
        dn_r.on_hover_text(tr.dsp_move_dn);
    }

    // BYP pill toggles the node's bypass.
    let byp = Rect::from_min_size(Pos2::new(rect.right() - 60.0, cy - 7.0), Vec2::new(30.0, 14.0));
    let byp_r = ui.allocate_rect(byp, Sense::click());
    let byp_fill = if !node.enabled {
        blend(tokens.bg_inset, tokens.accent_mint, 0.20)
    } else {
        blend(tokens.bg_inset, tokens.text_weak, 0.12)
    };
    p.rect(byp, CornerRadius::same(3), byp_fill, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    p.text(
        byp.center(),
        Align2::CENTER_CENTER,
        tr.dsp_byp,
        FontId::monospace(8.0),
        if !node.enabled { tokens.accent_mint } else { tokens.text_weak },
    );
    if byp_r.clicked() {
        node.enabled = !node.enabled;
        *changed = true;
    }
    byp_r.on_hover_text(if node.enabled {
        tr.dsp_byp_tip
    } else {
        tr.dsp_byp_off_tip
    });

    // X removes the node.
    let xr = Rect::from_min_size(Pos2::new(rect.right() - 25.0, cy - 7.0), Vec2::new(16.0, 14.0));
    let x_r = ui.allocate_rect(xr, Sense::click());
    p.text(
        xr.center(),
        Align2::CENTER_CENTER,
        "X",
        FontId::monospace(9.0),
        if x_r.hovered() { tokens.text_strong } else { tokens.text_weak },
    );
    if x_r.clicked() {
        *remove = Some(i);
    }
    x_r.on_hover_text(tr.dsp_remove_tip);

    if resp.clicked() {
        *selected_out = Some(node.id);
    }
}

// --------------------------------------------------------------- right pane

fn pane_ui(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut Vec<DspNode>,
    sidechains: &[(String, String)],
    sample_rate: f32,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
) {
    if state.selected.is_none() || !nodes.iter().any(|n| Some(n.id) == state.selected) {
        state.selected = nodes.first().map(|n| n.id);
    }
    let Some(idx) = nodes.iter().position(|n| Some(n.id) == state.selected) else {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.32);
            ui.label(RichText::new(tr.dsp_no_fx_pane).color(tokens.text_weak));
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr.dsp_no_fx_hint)
                    .size(10.5)
                    .color(tokens.text_weak),
            );
        });
        return;
    };

    let node = &mut nodes[idx];
    let kind = node.kind;

    // Header.
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(kind.name().to_uppercase())
                .size(15.0)
                .strong()
                .color(tokens.text_strong),
        );
        if !node.enabled {
            ui.label(RichText::new(tr.dsp_bypassed).monospace().size(9.0).color(ORANGE));
        }
    });
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(6.0);

    let specs = kind.params();
    node.params.resize_with(specs.len(), Default::default);

    if kind == NodeKind::Eq {
        let mut enabled = node.enabled;
        *changed |= eq_editor_ui(ui, &mut node.eq_bands, &mut enabled, sample_rate, tr, tokens);
        node.enabled = enabled;
        return;
    }

    let full_w = ui.available_width();
    let body_h = ui.available_height().max(160.0);
    let compact = full_w < 330.0;
    let vis_w = 216.0_f32.min(full_w * 0.34).max(140.0);
    let params_w = if compact { full_w } else { (full_w - vis_w - 12.0).max(180.0) };

    ui.horizontal(|ui| {
        // NOTE: `allocate_ui` inherits the parent's (horizontal) layout direction,
        // which stacked the parameter rows side-by-side and collapsed the sliders.
        // Use `vertical` + `set_width` so the params column really flows top-down.
        ui.vertical(|ui| {
            ui.set_width(params_w);
            ui.set_min_height(body_h);
            ui.add_enabled_ui(node.enabled, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("dsp_params")
                    .auto_shrink([false, false])
                    .max_height(body_h - 6.0)
                    .show(ui, |ui| {
                        if kind.needs_sidechain() {
                            sidechain_row(ui, node, sidechains, tr, tokens, changed);
                        }
                        match tier_groups(kind) {
                            Some((beginner, intermediate)) => {
                                group_rows(ui, node, beginner, 0, state, tr, tokens, changed);
                                group_rows(ui, node, intermediate, 1, state, tr, tokens, changed);
                            }
                            None => {
                                let all: Vec<usize> = (0..specs.len()).collect();
                                *changed |= param_rows(ui, node, &all, tokens);
                            }
                        }
                    });
            });
        });
        if !compact {
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(vis_w);
                visual_panel(ui, node, tokens, body_h);
            });
        }
    });
}

/// (BEGINNER indices, INTERMEDIATE indices) for the vocal-chain nodes that
/// deserve tiered controls; `None` renders one flat group without a header.
fn tier_groups(kind: NodeKind) -> Option<(&'static [usize], &'static [usize])> {
    match kind {
        NodeKind::Gain => Some((&[0, 1], &[2])),
        NodeKind::Compressor => Some((&[0, 1], &[2])),
        NodeKind::SidechainCompressor => Some((&[0, 1], &[2])),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn group_rows(
    ui: &mut Ui,
    node: &mut DspNode,
    indices: &'static [usize],
    tier: usize,
    state: &mut DspUi,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
) {
    let (title, sub, dot) = match tier {
        0 => (tr.dsp_tier_beg, tr.dsp_tier_beg_sub, tokens.accent_mint),
        1 => (tr.dsp_tier_int, tr.dsp_tier_int_sub, ORANGE),
        _ => (tr.dsp_tier_adv, tr.dsp_tier_adv_sub, VIOLET),
    };
    group_header(ui, &mut state.open[tier], title, sub, dot, tr, tokens);
    if state.open[tier] {
        *changed |= param_rows(ui, node, indices, tokens);
        ui.add_space(4.0);
    }
    ui.add_space(4.0);
}

fn group_header(
    ui: &mut Ui,
    open: &mut bool,
    title: &str,
    sub: &str,
    dot: Color32,
    tr: &Strings,
    tokens: ThemeTokens,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    let p = ui.painter_at(rect);
    let cy = rect.center().y;
    p.text(
        Pos2::new(rect.left() + 2.0, cy),
        Align2::LEFT_CENTER,
        if *open { "v" } else { ">" },
        FontId::monospace(9.0),
        tokens.text_weak,
    );
    p.circle_filled(Pos2::new(rect.left() + 20.0, cy), 2.5, dot);
    let tw = p.layout(title.to_string(), FontId::monospace(10.5), tokens.text_strong, f32::INFINITY).size().x;
    p.text(Pos2::new(rect.left() + 30.0, cy), Align2::LEFT_CENTER, title, FontId::monospace(10.5), tokens.text_strong);
    p.text(
        Pos2::new(rect.left() + 34.0 + tw, cy),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(10.5),
        tokens.text_weak,
    );
    if resp.clicked() {
        *open = !*open;
    }
    resp.on_hover_text(if *open { tr.dsp_hide_tip } else { tr.dsp_show_tip });
}

fn sidechain_row(
    ui: &mut Ui,
    node: &mut DspNode,
    sidechains: &[(String, String)],
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
) {
    ui.label(RichText::new(tr.dsp_sidechain).monospace().size(10.5).color(tokens.text_mid));
    let shown = sidechains
        .iter()
        .find(|(id, _)| Some(id) == node.sidechain.as_ref())
        .map_or(tr.dsp_pick_ch, |(_, label)| label.as_str());
    egui::ComboBox::from_id_salt(egui::Id::new(("sidechain", node.id)))
        .selected_text(shown)
        .width(ui.available_width().min(220.0))
        .show_ui(ui, |ui| {
            for (id, label) in sidechains {
                if ui.selectable_value(&mut node.sidechain, Some(id.clone()), label).changed() {
                    *changed = true;
                }
            }
        });
    ui.add_space(8.0);
}

fn param_rows(ui: &mut Ui, node: &mut DspNode, indices: &[usize], tokens: ThemeTokens) -> bool {
    let mut changed = false;
    let specs = node.kind.params();
    for &idx in indices {
        let spec = &specs[idx];
        let shown = fmt_value(spec, node.params[idx]);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(disp_label(spec.label))
                    .monospace()
                    .size(10.5)
                    .color(tokens.text_mid),
            );
            info_badge(ui, spec, tokens);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(shown)
                        .monospace()
                        .size(10.5)
                        .strong()
                        .color(tokens.text_strong),
                );
            });
        });
        ui.add_space(2.0);
        let value = &mut node.params[idx];
        if spec.choices.is_empty() {
            let span = spec.max - spec.min;
            let log = spec.label.ends_with("Hz") && span > 500.0;
            changed |= thin_slider(ui, value, spec.min, spec.max, log, tokens);
        } else if spec.choices.len() == 2 && spec.choices[0] == "Off" && spec.choices[1] == "On" {
            let mut on = value.round() as usize == 1;
            if toggle_switch(ui, &mut on, tokens) {
                changed = true;
            }
            *value = if on { 1.0 } else { 0.0 };
        } else {
            let cur = value.round() as usize;
            ui.horizontal_wrapped(|ui| {
                for (ci, choice) in spec.choices.iter().enumerate() {
                    if ui
                        .selectable_label(cur == ci, RichText::new(*choice).monospace().size(10.5))
                        .clicked()
                    {
                        *value = ci as f32;
                        changed = true;
                    }
                }
            });
        }
        ui.add_space(8.0);
    }
    changed
}

fn info_badge(ui: &mut Ui, spec: &Param, tokens: ThemeTokens) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(16.0, 14.0), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    p.circle_stroke(c, 5.5, Stroke::new(1.0_f32, tokens.text_weak));
    p.text(c, Align2::CENTER_CENTER, "i", FontId::monospace(7.5), tokens.text_weak);
    resp.on_hover_text(format!(
        "{} — from {} to {}",
        spec.label,
        fmt_value(spec, spec.min),
        fmt_value(spec, spec.max)
    ));
}

// ------------------------------------------------------------------ widgets

fn thin_slider(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    log: bool,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
    let p = ui.painter_at(rect);
    let cy = rect.center().y;
    let x0 = rect.left() + 2.0;
    let x1 = rect.right() - 2.0;
    p.line_segment([Pos2::new(x0, cy), Pos2::new(x1, cy)], Stroke::new(2.0_f32, tokens.border_soft));

    let t = if log && *value > 0.0 && min > 0.0 {
        ((*value / min).ln() / (max / min).ln()).clamp(0.0, 1.0)
    } else if max > min {
        ((*value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let hx = x0 + t * (x1 - x0);
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    p.rect(
        Rect::from_center_size(Pos2::new(hx, cy), Vec2::new(10.0, 10.0)),
        CornerRadius::same(2),
        HANDLE,
        Stroke::new(1.0_f32, if hot { tokens.accent_mint } else { tokens.border_soft }),
        StrokeKind::Inside,
    );

    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let raw = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            let span = max - min;
            let v = if log && min > 0.0 {
                let mn = min.max(1e-3);
                mn * (max / mn).powf(raw)
            } else {
                min + raw * span
            };
            let v = if span > 40.0 { v.round() } else { (v * 10.0).round() / 10.0 };
            if (v - *value).abs() > f32::EPSILON {
                *value = v;
                changed = true;
            }
        }
    }
    changed
}

fn toggle_switch(ui: &mut Ui, on: &mut bool, tokens: ThemeTokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 16.0), Sense::click());
    let p = ui.painter_at(rect);
    let bg = if *on { tokens.accent_mint } else { blend(tokens.bg_inset, tokens.text_weak, 0.25) };
    p.rect(rect, CornerRadius::same(8), bg, Stroke::NONE, StrokeKind::Inside);
    let kx = if *on { rect.right() - 8.0 } else { rect.left() + 8.0 };
    p.circle_filled(Pos2::new(kx, rect.center().y), 6.0, HANDLE);
    if resp.clicked() {
        *on = !*on;
        true
    } else {
        false
    }
}

// ------------------------------------------------------------- visual panel

fn db_y(db: f32, top: f32, bottom: f32) -> f32 {
    top + ((-db) / 60.0).clamp(0.0, 1.0) * (bottom - top)
}

fn visual_panel(ui: &mut Ui, node: &DspNode, tokens: ThemeTokens, body_h: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w.max(120.0), (body_h - 4.0).max(120.0)), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(6), tokens.bg_inset, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    let inner = rect.shrink(12.0);
    match node.kind {
        NodeKind::NoiseSuppression => noise_dial(&p, inner, node.param(0), tokens),
        NodeKind::Gain => {
            gain_panel(&p, inner, node.param(0), node.param(1), node.param(2).round() as usize == 1, tokens)
        }
        NodeKind::Compressor => dynamics_panel(&p, inner, node.param(0), Some(node.param(1)), "PASSING", "THR", tokens, true),
        NodeKind::Limiter => dynamics_panel(&p, inner, node.param(0), None, "CLEAR", "CEIL", tokens, false),
        NodeKind::Gate => gate_panel(&p, inner, node.param(0), tokens),
        NodeKind::DeEsser => de_esser_panel(&p, inner, node, tokens),
        NodeKind::Transient => transient_panel(&p, inner, node.param(0), node.param(1), tokens),
        _ => about_panel(&p, inner, node.kind.description(), tokens),
    }
}

fn noise_dial(p: &Painter, r: Rect, amount: f32, tokens: ThemeTokens) {
    let cx = r.center().x;
    p.circle_filled(Pos2::new(cx, r.top() + 8.0), 2.5, tokens.accent_mint);
    let center = Pos2::new(cx, r.top() + 78.0);
    p.circle_stroke(center, 44.0, Stroke::new(4.0_f32, blend(tokens.bg_inset, tokens.text_weak, 0.18)));
    p.text(center, Align2::CENTER_CENTER, format!("{:.0}%", amount), FontId::monospace(13.0), tokens.text_strong);
    let y = r.top() + 140.0;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "V O I C E", FontId::monospace(10.0), tokens.text_mid);
    let y2 = y + 28.0;
    p.text(Pos2::new(r.left(), y2), Align2::LEFT_CENTER, "NOISE REMOVED", FontId::monospace(9.0), ORANGE);
    p.text(Pos2::new(r.right(), y2), Align2::RIGHT_CENTER, "0 dB", FontId::monospace(9.0), ORANGE);
    let ly = y2 + 16.0;
    p.line_segment(
        [Pos2::new(r.left(), ly), Pos2::new(r.right(), ly)],
        Stroke::new(2.0_f32, blend(tokens.bg_inset, tokens.text_weak, 0.2)),
    );
    p.text(
        Pos2::new(cx, ly + 22.0),
        Align2::CENTER_CENTER,
        "+30 ms latency",
        FontId::proportional(10.0),
        tokens.text_weak,
    );
}

#[allow(clippy::too_many_arguments)]
fn dynamics_panel(
    p: &Painter,
    r: Rect,
    thr: f32,
    ratio: Option<f32>,
    status: &str,
    thr_label: &str,
    tokens: ThemeTokens,
    with_curve: bool,
) {
    let cx = r.center().x;
    p.circle_filled(Pos2::new(cx, r.top() + 6.0), 2.5, blend(tokens.bg_inset, tokens.text_weak, 0.4));
    p.text(Pos2::new(cx, r.top() + 20.0), Align2::CENTER_CENTER, status, FontId::monospace(10.0), tokens.text_weak);
    let bar_top = r.top() + 40.0;
    let bar_bot = r.bottom() - if with_curve { 100.0 } else { 30.0 };
    let bw = 14.0;
    let gap = 10.0;
    let total = bw * 3.0 + gap * 2.0;
    let x0 = cx - total / 2.0;
    for (k, label) in ["L", "R", "GR"].iter().enumerate() {
        let x = x0 + k as f32 * (bw + gap);
        let rr = Rect::from_min_size(Pos2::new(x, bar_top), Vec2::new(bw, bar_bot - bar_top));
        let gr = k == 2;
        p.rect(
            rr,
            CornerRadius::same(3),
            blend(tokens.bg_inset, tokens.text_weak, if gr { 0.08 } else { 0.14 }),
            Stroke::new(1.0_f32, tokens.border_soft),
            StrokeKind::Inside,
        );
        p.line_segment(
            [Pos2::new(x, bar_bot - 1.5), Pos2::new(x + bw, bar_bot - 1.5)],
            Stroke::new(2.0_f32, if gr { ORANGE } else { tokens.accent_mint }),
        );
        p.text(
            Pos2::new(x + bw / 2.0, bar_bot + 10.0),
            Align2::CENTER_CENTER,
            *label,
            FontId::monospace(9.0),
            if gr { ORANGE } else { tokens.text_weak },
        );
    }
    let ty = db_y(thr, bar_top, bar_bot);
    let line_end = x0 + bw * 2.0 + gap;
    p.line_segment([Pos2::new(x0, ty), Pos2::new(line_end, ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    p.text(
        Pos2::new(line_end + 3.0, ty),
        Align2::LEFT_CENTER,
        thr_label,
        FontId::monospace(8.5),
        tokens.accent_mint,
    );
    if let Some(ratio) = ratio {
        knee_curve(p, Rect::from_min_size(Pos2::new(r.left() + 6.0, bar_bot + 24.0), Vec2::new(r.width() - 12.0, 62.0)), thr, ratio, tokens);
    }
}

fn knee_curve(p: &Painter, g: Rect, thr: f32, ratio: f32, tokens: ThemeTokens) {
    p.rect(g, CornerRadius::same(3), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    const LO: f32 = -60.0;
    const HI: f32 = 6.0;
    let map = |db: f32| -> (f32, f32) {
        let t = (db - LO) / (HI - LO);
        let out = if db > thr { thr + (db - thr) / ratio.max(1.0) } else { db };
        let ty = ((out - LO) / (HI - LO)).clamp(0.0, 1.0);
        (g.left() + t * g.width(), g.bottom() - ty * g.height())
    };
    let n = 24;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let db = LO + (HI - LO) * i as f32 / n as f32;
        let (x, y) = map(db);
        pts.push(Pos2::new(x, y));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.5_f32, tokens.accent_mint)));
    let thr_y = map(thr).1;
    p.text(Pos2::new(g.left() + 4.0, thr_y - 3.0), Align2::LEFT_BOTTOM, format!("{:.1}", thr), FontId::monospace(8.0), tokens.accent_mint);
}

fn gain_panel(p: &Painter, r: Rect, gain: f32, pan: f32, mono: bool, tokens: ThemeTokens) {
    let cx = r.center().x;
    p.text(
        Pos2::new(cx, r.top() + 10.0),
        Align2::CENTER_CENTER,
        format!("{:+.1} dB", gain),
        FontId::monospace(11.0),
        tokens.text_strong,
    );
    let bar_top = r.top() + 28.0;
    let bar_bot = r.bottom() - 58.0;
    let bw = 16.0;
    let gap = 12.0;
    let x0 = cx - (bw * 2.0 + gap) / 2.0;
    for db in TICKS {
        let y = db_y(db, bar_top, bar_bot);
        let label = if db == 0.0 { "0".to_string() } else { format!("{:.0}", db) };
        p.text(Pos2::new(x0 - 6.0, y), Align2::RIGHT_CENTER, label, FontId::monospace(8.0), tokens.text_weak);
    }
    for (k, label) in ["L", "R"].iter().enumerate() {
        let x = x0 + k as f32 * (bw + gap);
        let rr = Rect::from_min_size(Pos2::new(x, bar_top), Vec2::new(bw, bar_bot - bar_top));
        p.rect(rr, CornerRadius::same(3), blend(tokens.bg_inset, tokens.text_weak, 0.14), Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
        p.line_segment(
            [Pos2::new(x, bar_bot - 1.5), Pos2::new(x + bw, bar_bot - 1.5)],
            Stroke::new(2.0_f32, tokens.accent_mint),
        );
        p.text(Pos2::new(x + bw / 2.0, bar_bot + 10.0), Align2::CENTER_CENTER, *label, FontId::monospace(9.0), tokens.text_weak);
    }
    // Pan strip.
    let py = r.bottom() - 24.0;
    let px0 = r.left() + 16.0;
    let px1 = r.right() - 16.0;
    p.text(Pos2::new(r.left() + 8.0, py), Align2::LEFT_CENTER, "L", FontId::monospace(8.5), tokens.text_weak);
    p.text(Pos2::new(r.right() - 8.0, py), Align2::RIGHT_CENTER, "R", FontId::monospace(8.5), tokens.text_weak);
    p.line_segment([Pos2::new(px0, py), Pos2::new(px1, py)], Stroke::new(2.0_f32, tokens.border_soft));
    let dot_x = cx + (pan.clamp(-1.0, 1.0)) * (px1 - px0) / 2.0;
    p.circle_filled(Pos2::new(dot_x, py), 5.0, if mono { ORANGE } else { tokens.accent_mint });
    if mono {
        p.text(Pos2::new(cx, py - 12.0), Align2::CENTER_CENTER, "MONO", FontId::monospace(8.0), ORANGE);
    }
}

fn gate_panel(p: &Painter, r: Rect, thr: f32, tokens: ThemeTokens) {
    let cx = r.center().x;
    p.text(Pos2::new(cx, r.top() + 10.0), Align2::CENTER_CENTER, "GATE", FontId::monospace(10.0), tokens.text_weak);
    let bar_top = r.top() + 30.0;
    let bar_bot = r.bottom() - 24.0;
    let bw = 26.0;
    let rr = Rect::from_min_size(Pos2::new(cx - bw / 2.0, bar_top), Vec2::new(bw, bar_bot - bar_top));
    p.rect(rr, CornerRadius::same(3), blend(tokens.bg_inset, tokens.text_weak, 0.14), Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    p.line_segment(
        [Pos2::new(cx - bw / 2.0, bar_bot - 1.5), Pos2::new(cx + bw / 2.0, bar_bot - 1.5)],
        Stroke::new(2.0_f32, tokens.accent_mint),
    );
    let ty = db_y(thr, bar_top, bar_bot);
    p.line_segment([Pos2::new(cx - bw / 2.0, ty), Pos2::new(cx + bw / 2.0, ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    p.text(Pos2::new(cx + bw / 2.0 + 4.0, ty), Align2::LEFT_CENTER, "THR", FontId::monospace(8.5), tokens.accent_mint);
}

fn de_esser_panel(p: &Painter, r: Rect, node: &DspNode, tokens: ThemeTokens) {
    let thr = node.param(0);
    let freq = node.param(1);
    let range = node.param(2);
    let strip = Rect::from_min_size(Pos2::new(r.left(), r.top() + 10.0), Vec2::new(r.width(), 66.0));
    p.rect(strip, CornerRadius::same(3), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    let fx = |hz: f32| -> f32 {
        strip.left() + ((hz / 2000.0).ln() / (8.0_f32).ln()).clamp(0.0, 1.0) * strip.width()
    };
    let center = fx(freq);
    let half = strip.width() * 0.14;
    let band = Rect::from_min_size(Pos2::new(center - half, strip.top() + 2.0), Vec2::new(half * 2.0, strip.height() - 4.0));
    p.rect(band, CornerRadius::same(3), blend(tokens.bg_strip, tokens.accent_mint, 0.35), Stroke::new(1.0_f32, tokens.accent_mint), StrokeKind::Inside);
    p.extend(egui::Shape::dashed_line(
        &[Pos2::new(center, strip.top() + 2.0), Pos2::new(center, strip.bottom() - 2.0)],
        Stroke::new(1.5_f32, tokens.accent_mint),
        4.0,
        3.0,
    ));
    for (hz, label) in
        [(2000.0, "2k"), (3000.0, "3k"), (5000.0, "5k"), (7500.0, "7.5k"), (10000.0, "10k"), (15000.0, "15k")]
    {
        p.text(Pos2::new(fx(hz), strip.bottom() + 8.0), Align2::CENTER_CENTER, label, FontId::monospace(8.0), tokens.text_weak);
    }
    p.text(
        Pos2::new(center, strip.bottom() + 22.0),
        Align2::CENTER_CENTER,
        fmt_k(freq),
        FontId::monospace(9.5),
        tokens.accent_mint,
    );

    // DETECT / GR mini meters with THR and RANGE markers.
    let bar_top = strip.bottom() + 40.0;
    let bar_bot = r.bottom() - 30.0;
    let bw = 18.0;
    let gap = 22.0;
    let x0 = r.center().x - (bw * 2.0 + gap) / 2.0;
    for (k, label) in ["DETECT", "GR"].iter().enumerate() {
        let x = x0 + k as f32 * (bw + gap);
        let rr = Rect::from_min_size(Pos2::new(x, bar_top), Vec2::new(bw, bar_bot - bar_top));
        p.rect(rr, CornerRadius::same(3), blend(tokens.bg_inset, tokens.text_weak, 0.14), Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
        p.line_segment(
            [Pos2::new(x, bar_bot - 1.5), Pos2::new(x + bw, bar_bot - 1.5)],
            Stroke::new(2.0_f32, if k == 1 { ORANGE } else { tokens.accent_mint }),
        );
        p.text(Pos2::new(x + bw / 2.0, bar_bot + 10.0), Align2::CENTER_CENTER, *label, FontId::monospace(8.0), tokens.text_weak);
    }
    let span = x0 + bw * 2.0 + gap;
    let ty = db_y(thr, bar_top, bar_bot);
    p.line_segment([Pos2::new(x0, ty), Pos2::new(span, ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    p.text(Pos2::new(span + 3.0, ty), Align2::LEFT_CENTER, "THR", FontId::monospace(8.0), tokens.accent_mint);
    let ry = db_y(thr - range, bar_top, bar_bot);
    p.extend(egui::Shape::dashed_line(
        &[Pos2::new(x0, ry), Pos2::new(span, ry)],
        Stroke::new(1.2_f32, ORANGE),
        4.0,
        3.0,
    ));
    p.text(Pos2::new(span + 3.0, ry), Align2::LEFT_CENTER, "RANGE", FontId::monospace(8.0), ORANGE);
    p.circle_filled(Pos2::new(r.center().x - 26.0, r.bottom() - 8.0), 2.5, ORANGE);
    p.text(Pos2::new(r.center().x - 20.0, r.bottom() - 8.0), Align2::LEFT_CENTER, "QUIET", FontId::monospace(8.5), tokens.text_weak);
}

fn transient_panel(p: &Painter, r: Rect, attack: f32, sustain: f32, tokens: ThemeTokens) {
    p.text(Pos2::new(r.center().x, r.top() + 10.0), Align2::CENTER_CENTER, "SHAPE", FontId::monospace(10.0), tokens.text_weak);
    let mut row = r.top() + 34.0;
    for (name, v) in [("ATTACK", attack), ("SUSTAIN", sustain)] {
        p.text(Pos2::new(r.left(), row), Align2::LEFT_CENTER, name, FontId::monospace(9.0), tokens.text_mid);
        p.text(Pos2::new(r.right(), row), Align2::RIGHT_CENTER, format!("{:+.0} %", v), FontId::monospace(9.0), tokens.text_strong);
        let bar = Rect::from_min_size(Pos2::new(r.left(), row + 10.0), Vec2::new(r.width(), 8.0));
        p.rect(bar, CornerRadius::same(4), blend(tokens.bg_inset, tokens.text_weak, 0.15), Stroke::NONE, StrokeKind::Inside);
        let cxm = bar.center().x;
        let half = bar.width() / 2.0 * (v.abs() / 100.0).clamp(0.0, 1.0);
        let color = if v >= 0.0 { tokens.accent_mint } else { ORANGE };
        let fill = if v >= 0.0 {
            Rect::from_min_size(Pos2::new(cxm, bar.top()), Vec2::new(half, bar.height()))
        } else {
            Rect::from_min_size(Pos2::new(cxm - half, bar.top()), Vec2::new(half, bar.height()))
        };
        if half > 1.0 {
            p.rect(fill, CornerRadius::same(4), color, Stroke::NONE, StrokeKind::Inside);
        }
        p.line_segment([Pos2::new(cxm, bar.top() - 2.0), Pos2::new(cxm, bar.bottom() + 2.0)], Stroke::new(1.0_f32, tokens.text_weak));
        row += 48.0;
    }
    p.text(
        Pos2::new(r.center().x, r.bottom() - 6.0),
        Align2::CENTER_CENTER,
        "right = more · left = less",
        FontId::proportional(9.5),
        tokens.text_weak,
    );
}

fn about_panel(p: &Painter, r: Rect, text: &str, tokens: ThemeTokens) {
    p.text(Pos2::new(r.left(), r.top() + 8.0), Align2::LEFT_TOP, "ABOUT THIS NODE", FontId::monospace(9.0), tokens.text_weak);
    let galley = p.layout(text.to_string(), FontId::proportional(11.0), tokens.text_weak, r.width());
    p.galley(Pos2::new(r.left(), r.top() + 26.0), galley, Color32::PLACEHOLDER);
}

// ---------------------------------------------------------------- formatting

fn disp_label(l: &str) -> String {
    let mut s = l;
    for suf in [" dB", " ms", " Hz", " %", " semitones"] {
        if let Some(t) = s.strip_suffix(suf) {
            s = t;
        }
    }
    s.to_uppercase()
}

fn fmt_value(spec: &Param, v: f32) -> String {
    let l = spec.label;
    if l == "Pan" {
        let a = (v.abs() * 100.0).round() as i32;
        if a < 3 {
            "Center".to_string()
        } else if v < 0.0 {
            format!("{}% L", a)
        } else {
            format!("{}% R", a)
        }
    } else if l.contains("Ratio") {
        format!("{:.1}:1", v)
    } else if l.ends_with("dB") {
        if v > 0.0 {
            format!("+{:.1} dB", v)
        } else {
            format!("{:.1} dB", v)
        }
    } else if l.ends_with("ms") {
        if v < 10.0 {
            format!("{:.1} ms", v)
        } else {
            format!("{:.0} ms", v)
        }
    } else if l.ends_with("Hz") {
        format!("{:.0} Hz", v)
    } else if l.ends_with("%") {
        format!("{:.0} %", v)
    } else if l.contains("semitones") {
        format!("{:+.1}", v)
    } else if spec.choices.is_empty() {
        format!("{:.1}", v)
    } else {
        let i = (v.round() as usize).min(spec.choices.len().saturating_sub(1));
        spec.choices[i].to_string()
    }
}

fn fmt_k(hz: f32) -> String {
    if hz >= 1000.0 {
        let k = hz / 1000.0;
        if (k - k.round()).abs() < 0.05 {
            format!("{:.0}k", k)
        } else {
            format!("{:.1}k", k)
        }
    } else {
        format!("{:.0} Hz", hz)
    }
}

// ------------------------------------------------------------------- picker

fn add_node_button(ui: &mut Ui, tr: &Strings, tokens: ThemeTokens) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    let painter = ui.painter_at(rect);
    let col = if response.hovered() { tokens.accent_mint } else { tokens.text_weak };
    let r = rect.shrink(1.0);
    let outline = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&outline, Stroke::new(1.0_f32, col), 4.0, 3.0));
    painter.text(rect.center(), Align2::CENTER_CENTER, tr.dsp_add_node_btn, FontId::monospace(11.5), col);
    response
}

fn picker(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut Vec<DspNode>,
    next_id: &mut u64,
    tr: &Strings,
    tokens: ThemeTokens,
) -> bool {
    let mut added = false;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr.dsp_add_title)
                .monospace()
                .size(11.5)
                .strong()
                .color(tokens.text_strong),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr.dsp_back).clicked() {
                state.adding = false;
            }
        });
    });
    ui.separator();
    ui.add(
        egui::TextEdit::singleline(&mut state.search)
            .hint_text(tr.dsp_search_hint)
            .font(FontId::monospace(12.0))
            .margin(Margin::symmetric(10, 7))
            .desired_width(f32::INFINITY),
    );
    ui.add_space(6.0);

    let found: Vec<NodeKind> =
        NodeKind::ALL.iter().copied().filter(|k| k.matches(&state.search)).collect();

    egui::ScrollArea::vertical()
        .id_salt("dsp_picker")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if found.is_empty() {
                ui.label(RichText::new(tr.dsp_no_match).color(tokens.text_weak));
            }
            let gap = 6.0;
            let card_w = ((ui.available_width() - gap - 6.0) * 0.5).max(150.0);
            let mut i = 0;
            while i < found.len() {
                let category = found[i].category();
                ui.add_space(6.0);
                ui.label(RichText::new(category).monospace().size(10.0).strong().color(tokens.text_weak));
                ui.add_space(2.0);
                while i < found.len() && found[i].category() == category {
                    let pair: Vec<NodeKind> = found[i..]
                        .iter()
                        .take(2)
                        .copied()
                        .take_while(|k| k.category() == category)
                        .collect();
                    i += pair.len();
                    // Both cards in a row share the taller description's height.
                    let galleys: Vec<_> = pair
                        .iter()
                        .map(|k| {
                            ui.painter().layout(
                                k.description().to_string(),
                                FontId::proportional(11.0),
                                tokens.text_weak,
                                card_w - 22.0,
                            )
                        })
                        .collect();
                    let h = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max) + 38.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (kind, galley) in pair.iter().zip(galleys) {
                            let (rect, response) = ui.allocate_exact_size(Vec2::new(card_w, h), Sense::click());
                            let hovered = response.hovered();
                            let painter = ui.painter_at(rect);
                            let fill = if hovered {
                                blend(tokens.bg_inset, tokens.accent_mint, 0.08)
                            } else {
                                tokens.bg_inset
                            };
                            let border = if hovered { tokens.accent_mint } else { tokens.border_soft };
                            painter.rect(
                                rect,
                                CornerRadius::same(5),
                                fill,
                                Stroke::new(1.0_f32, border),
                                StrokeKind::Inside,
                            );
                            painter.text(
                                rect.min + Vec2::new(11.0, 9.0),
                                Align2::LEFT_TOP,
                                kind.name(),
                                FontId::proportional(12.5),
                                tokens.text_strong,
                            );
                            painter.galley(rect.min + Vec2::new(11.0, 28.0), galley, Color32::PLACEHOLDER);
                            if response.clicked() {
                                let mut node = DspNode::new(*next_id, *kind);
                                *next_id += 1;
                                node.enabled = true;
                                nodes.push(node);
                                state.adding = false;
                                added = true;
                            }
                        }
                    });
                    ui.add_space(gap - ui.spacing().item_spacing.y);
                }
            }
        });
    added
}

/// Channels that can drive a sidechain for `own_id` (empty id = a bus, so every input).
pub fn sidechain_sources(inputs: &[InputChannel], own_id: &str) -> Vec<(String, String)> {
    inputs
        .iter()
        .filter(|c| c.id != own_id)
        .map(|c| (c.id.clone(), c.label.clone()))
        .collect()
}
