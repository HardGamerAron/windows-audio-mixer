//! The DSP window: two-pane studio chain editor matching the dark slate hardware aesthetic.
//!
//! Left rail: ordered node chain with drag-to-reorder grip, per-node BYP toggle, and remove (X).
//! Right pane: node parameters organized into BEGINNER / INTERMEDIATE / ADVANCED collapsible tiers,
//! dotted numeric readouts, and parameter-driven + live-metered studio visual panels.
use crate::fx::NodeMeterSnap;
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
const RED_CAP: Color32 = Color32::from_rgb(0xE0, 0x4F, 0x5F);
const HANDLE: Color32 = Color32::from_rgb(0xF0, 0xF2, 0xF5);
const TICKS: [f32; 9] = [0.0, -3.0, -6.0, -12.0, -20.0, -30.0, -40.0, -50.0, -60.0];

pub struct DspUi {
    pub adding: bool,
    pub search: String,
    /// Id of the node shown in the right pane.
    pub selected: Option<u64>,
    /// Collapse state of the [BEGINNER, INTERMEDIATE, ADVANCED] tiers.
    pub open: [bool; 3],
    /// Collapse state of the Transient Shaper ONSET SPLIT graph.
    pub transient_display: bool,
    /// Audition monitor mode for the selected node: 0 = normal, 1 = LISTEN, 2 = DELTA.
    pub audition_mode: u8,
}

impl Default for DspUi {
    fn default() -> Self {
        Self {
            adding: false,
            search: String::new(),
            selected: None,
            open: [true, true, true],
            transient_display: true,
            audition_mode: 0,
        }
    }
}

pub struct DspResponse {
    pub changed: bool,
    /// Some((node_id, audition_mode)) when audition toggled cleanly.
    pub audition_update: Option<(u64, u8)>,
    pub selection_changed: bool,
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
    live_meter: Option<NodeMeterSnap>,
    tr: &Strings,
    tokens: ThemeTokens,
) -> DspResponse {
    if state.adding {
        return DspResponse {
            changed: picker(ui, state, nodes, next_id, tr, tokens),
            audition_update: None,
            selection_changed: false,
        };
    }

    let prev_selected = state.selected;
    let mut changed = false;
    let mut remove = None;
    let mut swap = None;
    let mut audition_update = None;

    let avail = ui.available_size();
    if avail.x >= 460.0 {
        let rail_w = (avail.x * 0.27).clamp(165.0, 224.0);
        let pane_w = (avail.x - rail_w - 22.0).max(220.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(rail_w);
                ui.set_max_width(rail_w);
                ui.set_min_height(avail.y.max(140.0));
                rail_ui(
                    ui,
                    state,
                    &mut nodes[..],
                    tr,
                    tokens,
                    &mut changed,
                    &mut remove,
                    &mut swap,
                    avail.y,
                );
            });
            ui.add_space(10.0);
            // Subtle full-height vertical divider between rail and right pane
            let (div_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, avail.y.max(140.0)), Sense::hover());
            ui.painter().line_segment(
                [div_rect.center_top(), div_rect.center_bottom()],
                Stroke::new(1.0_f32, tokens.border_soft),
            );
            ui.add_space(11.0);
            ui.vertical(|ui| {
                ui.set_width(pane_w);
                ui.set_max_width(pane_w);
                ui.set_min_height(avail.y.max(140.0));
                pane_ui(
                    ui,
                    state,
                    &mut nodes[..],
                    sidechains,
                    sample_rate,
                    live_meter,
                    tr,
                    tokens,
                    &mut changed,
                    &mut audition_update,
                );
            });
        });
    } else {
        let rail_h = (avail.y * 0.30).clamp(90.0, 168.0);
        ui.vertical(|ui| {
            ui.set_width(avail.x);
            ui.set_max_width(avail.x);
            rail_ui(
                ui,
                state,
                &mut nodes[..],
                tr,
                tokens,
                &mut changed,
                &mut remove,
                &mut swap,
                rail_h,
            );
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_width(avail.x);
            ui.set_max_width(avail.x);
            pane_ui(
                ui,
                state,
                nodes,
                sidechains,
                sample_rate,
                live_meter,
                tr,
                tokens,
                &mut changed,
                &mut audition_update,
            );
        });
    }

    if let Some((a, b)) = swap {
        nodes.swap(a, b);
        changed = true;
    }
    if let Some(i) = remove {
        nodes.remove(i);
        changed = true;
    }
    let selection_changed = state.selected != prev_selected;
    if selection_changed {
        state.audition_mode = 0;
    }
    DspResponse {
        changed,
        audition_update,
        selection_changed,
    }
}

// ---------------------------------------------------------------- left rail

#[allow(clippy::too_many_arguments)]
fn rail_ui(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut [DspNode],
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
    remove: &mut Option<usize>,
    swap: &mut Option<(usize, usize)>,
    max_total_h: f32,
) {
    let list_h = (max_total_h - 48.0).max(56.0);
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), list_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("dsp_rail")
                .auto_shrink([false, false])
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
        },
    );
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
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 32.0), Sense::click());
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
            blend(tokens.bg_strip, tokens.bg_inset, 0.55),
            Stroke::NONE,
            StrokeKind::Inside,
        );
    }
    let cy = rect.center().y;

    // Interactive drag-to-reorder 3-line grip on left
    let grip_rect = Rect::from_min_size(Pos2::new(rect.left() + 4.0, cy - 9.0), Vec2::new(14.0, 18.0));
    let grip_resp = ui
        .allocate_rect(grip_rect, Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(format!("{} / {}", tr.dsp_move_up, tr.dsp_move_dn));
    let gx = grip_rect.center().x;
    let grip_col = if grip_resp.hovered() || grip_resp.dragged() {
        tokens.text_strong
    } else {
        tokens.text_weak
    };
    for dy in [-3.0_f32, 0.0, 3.0] {
        p.line_segment(
            [Pos2::new(gx - 3.5, cy + dy), Pos2::new(gx + 3.5, cy + dy)],
            Stroke::new(1.0_f32, grip_col),
        );
    }
    if grip_resp.dragged() {
        let drag_id = ui.make_persistent_id(("rail_drag_acc", node.id));
        let mut acc: f32 = ui.data_mut(|d| d.get_temp(drag_id).unwrap_or(0.0));
        acc += grip_resp.drag_delta().y;
        if acc < -24.0 && i > 0 {
            *swap = Some((i, i - 1));
            acc = 0.0;
        } else if acc > 24.0 && i + 1 < count {
            *swap = Some((i, i + 1));
            acc = 0.0;
        }
        ui.data_mut(|d| d.insert_temp(drag_id, acc));
    } else if grip_resp.drag_stopped() {
        let drag_id = ui.make_persistent_id(("rail_drag_acc", node.id));
        ui.data_mut(|d| d.remove::<f32>(drag_id));
    }

    // Uppercase truncated node name dynamically sized before BYP + X
    let label_max_chars = (((row_w - 88.0).max(40.0)) / 7.0).floor() as usize;
    let name = truncate_chars(&node.kind.name().to_uppercase(), label_max_chars.max(6));
    p.text(
        Pos2::new(rect.left() + 22.0, cy),
        Align2::LEFT_CENTER,
        name,
        FontId::monospace(10.0),
        if !node.enabled {
            tokens.text_weak
        } else if selected {
            tokens.text_strong
        } else {
            tokens.text_mid
        },
    );

    // BYP pill toggles per-node bypass
    let byp = Rect::from_min_size(Pos2::new(rect.right() - 56.0, cy - 8.0), Vec2::new(30.0, 16.0));
    let byp_r = ui.allocate_rect(byp, Sense::click());
    let byp_fill = if !node.enabled {
        blend(tokens.bg_inset, ORANGE, 0.22)
    } else {
        blend(tokens.bg_inset, tokens.text_weak, 0.10)
    };
    let byp_border = if !node.enabled { ORANGE } else { tokens.border_soft };
    p.rect(byp, CornerRadius::same(4), byp_fill, Stroke::new(1.0_f32, byp_border), StrokeKind::Inside);
    p.text(
        byp.center(),
        Align2::CENTER_CENTER,
        tr.dsp_byp,
        FontId::monospace(8.0),
        if !node.enabled { ORANGE } else { tokens.text_weak },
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

    // X removes the node
    let xr = Rect::from_min_size(Pos2::new(rect.right() - 22.0, cy - 8.0), Vec2::new(16.0, 16.0));
    let x_r = ui.allocate_rect(xr, Sense::click());
    p.text(
        xr.center(),
        Align2::CENTER_CENTER,
        "×",
        FontId::monospace(10.5),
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

#[allow(clippy::too_many_arguments)]
fn pane_ui(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut [DspNode],
    sidechains: &[(String, String)],
    sample_rate: f32,
    live_meter: Option<NodeMeterSnap>,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
    audition_update: &mut Option<(u64, u8)>,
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
    node.ensure_params();
    let kind = node.kind;
    let header_title = match kind {
        NodeKind::Transient => "TRANSIENT SHAPER".to_string(),
        _ => kind.name().to_uppercase(),
    };

    // Header row
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(header_title)
                .size(14.5)
                .strong()
                .color(tokens.text_strong),
        );
        if !node.enabled {
            ui.label(RichText::new(tr.dsp_bypassed).monospace().size(9.0).color(ORANGE));
        }
        if kind == NodeKind::Transient {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let arrow = if state.transient_display { "v" } else { ">" };
                let btn = ui.add(
                    egui::Button::new(
                        RichText::new(format!("{arrow}  DISPLAY"))
                            .monospace()
                            .size(9.5)
                            .color(tokens.text_weak),
                    )
                    .frame(false),
                );
                if btn.clicked() {
                    state.transient_display = !state.transient_display;
                }
            });
        }
    });
    ui.add_space(6.0);
    // Clean single horizontal hairline rule
    let (hdiv, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [hdiv.left_center(), hdiv.right_center()],
        Stroke::new(1.0_f32, tokens.border_soft),
    );
    ui.add_space(10.0);

    if kind == NodeKind::Eq {
        let mut enabled = node.enabled;
        *changed |= eq_editor_ui(ui, &mut node.eq_bands, &mut enabled, sample_rate, tr, tokens);
        node.enabled = enabled;
        return;
    }

    if kind == NodeKind::Transient {
        transient_full_ui(ui, node, state, tr, tokens, changed);
        return;
    }

    let specs = kind.params();
    let full_w = ui.available_width();
    let body_h = ui.available_height().max(140.0);
    let compact = full_w < 390.0 || body_h < 200.0;
    let vis_w = (full_w * 0.34).clamp(164.0, 232.0);
    let params_w = if compact { full_w } else { (full_w - vis_w - 22.0).max(180.0) };

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(params_w);
            ui.set_max_width(params_w);
            ui.set_min_height(body_h);
            ui.add_enabled_ui(node.enabled, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("dsp_params")
                    .auto_shrink([false, false])
                    .max_height((body_h - 4.0).max(80.0))
                    .show(ui, |ui| {
                        if kind.needs_sidechain() {
                            sidechain_row(ui, node, sidechains, tr, tokens, changed);
                        }
                        match tier_groups(kind) {
                            Some((beg, int, adv)) => {
                                group_rows(ui, node, beg, 0, false, state, tr, tokens, changed);
                                if !int.is_empty() {
                                    group_rows(ui, node, int, 1, true, state, tr, tokens, changed);
                                }
                                if !adv.is_empty() {
                                    group_rows(ui, node, adv, 2, true, state, tr, tokens, changed);
                                }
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
            ui.add_space(10.0);
            let (vdiv, _) = ui.allocate_exact_size(Vec2::new(1.0, body_h), Sense::hover());
            ui.painter().line_segment(
                [vdiv.center_top(), vdiv.center_bottom()],
                Stroke::new(1.0_f32, tokens.border_soft),
            );
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.set_width(vis_w);
                ui.set_max_width(vis_w);
                ui.set_min_height(body_h);
                visual_panel(
                    ui,
                    node,
                    state,
                    live_meter,
                    tokens,
                    body_h,
                    changed,
                    audition_update,
                );
            });
        }
    });
}

/// (BEGINNER, INTERMEDIATE, ADVANCED) parameter index slices.
fn tier_groups(kind: NodeKind) -> Option<(&'static [usize], &'static [usize], &'static [usize])> {
    match kind {
        NodeKind::Gain => Some((&[0, 1], &[2], &[])),
        NodeKind::Compressor => Some((&[0, 1, 2, 3], &[4, 5], &[6, 7])),
        NodeKind::Limiter => Some((&[0, 1], &[2], &[])),
        NodeKind::DeEsser => Some((&[0, 1, 2, 3], &[4, 5], &[6, 7])),
        NodeKind::Transient => Some((&[0, 1, 2], &[3], &[])),
        NodeKind::SidechainCompressor => Some((&[0, 1], &[2], &[])),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn group_rows(
    ui: &mut Ui,
    node: &mut DspNode,
    indices: &'static [usize],
    tier: usize,
    top_divider: bool,
    state: &mut DspUi,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
) {
    if top_divider {
        ui.add_space(2.0);
        let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment(
            [line.left_center(), line.right_center()],
            Stroke::new(1.0_f32, tokens.border_soft),
        );
        ui.add_space(6.0);
    }
    let (title, sub, dot) = match tier {
        0 => (tr.dsp_tier_beg, tr.dsp_tier_beg_sub, tokens.accent_mint),
        1 => (tr.dsp_tier_int, tr.dsp_tier_int_sub, ORANGE),
        _ => (tr.dsp_tier_adv, tr.dsp_tier_adv_sub, VIOLET),
    };
    group_header(ui, &mut state.open[tier], title, sub, dot, tr, tokens);
    if state.open[tier] {
        ui.add_space(4.0);
        *changed |= param_rows(ui, node, indices, tokens);
    }
    ui.add_space(2.0);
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
    let p = ui.painter_at(rect);
    let cy = rect.center().y;
    p.text(
        Pos2::new(rect.left() + 2.0, cy),
        Align2::LEFT_CENTER,
        if *open { "v" } else { ">" },
        FontId::monospace(9.0),
        tokens.text_weak,
    );
    p.circle_filled(Pos2::new(rect.left() + 20.0, cy), 3.0, dot);
    let tw = p
        .layout(title.to_string(), FontId::monospace(10.5), dot, f32::INFINITY)
        .size()
        .x;
    p.text(
        Pos2::new(rect.left() + 30.0, cy),
        Align2::LEFT_CENTER,
        title,
        FontId::monospace(10.5),
        dot,
    );
    p.text(
        Pos2::new(rect.left() + 38.0 + tw, cy),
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
        changed |= single_param_row(ui, node, &specs[idx], idx, tokens);
        ui.add_space(8.0);
    }
    changed
}

fn single_param_row(
    ui: &mut Ui,
    node: &mut DspNode,
    spec: &Param,
    idx: usize,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;
    let shown = fmt_value(spec, node.params[idx]);
    let is_binary_toggle = spec.choices.len() == 2;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(disp_label(spec.label))
                .monospace()
                .size(10.5)
                .color(tokens.text_mid),
        );
        info_badge(ui, spec, tokens);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let lbl = ui.add(
                egui::Label::new(
                    RichText::new(&shown)
                        .monospace()
                        .size(11.0)
                        .strong()
                        .color(tokens.text_strong),
                )
                .sense(Sense::click()),
            );
            // Dotted underline beneath continuous parameter values (matching screenshots)
            if spec.choices.is_empty() {
                let y = lbl.rect.bottom() - 1.0;
                ui.painter().extend(egui::Shape::dashed_line(
                    &[Pos2::new(lbl.rect.left(), y), Pos2::new(lbl.rect.right(), y)],
                    Stroke::new(1.0_f32, tokens.text_weak),
                    2.0,
                    2.0,
                ));
            }
            if lbl.double_clicked() && (node.params[idx] - spec.default).abs() > 1e-4 {
                node.params[idx] = spec.default;
                changed = true;
            }
        });
    });
    ui.add_space(3.0);

    let value = &mut node.params[idx];
    if spec.choices.is_empty() {
        let span = spec.max - spec.min;
        let log = spec.label.ends_with("Hz") && span > 500.0;
        changed |= thin_slider(ui, value, spec.min, spec.max, spec.default, log, tokens);
    } else if is_binary_toggle {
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
    changed
}

fn info_badge(ui: &mut Ui, spec: &Param, tokens: ThemeTokens) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    p.circle_stroke(c, 5.5, Stroke::new(1.0_f32, tokens.text_weak.linear_multiply(0.75)));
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
    default: f32,
    log: bool,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
    let p = ui.painter_at(rect);
    let cy = rect.center().y;
    let x0 = rect.left() + 4.0;
    let x1 = rect.right() - 4.0;
    p.line_segment(
        [Pos2::new(x0, cy), Pos2::new(x1, cy)],
        Stroke::new(2.0_f32, tokens.border_soft.linear_multiply(1.3)),
    );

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
        Rect::from_center_size(Pos2::new(hx, cy), Vec2::new(8.0, 15.0)),
        CornerRadius::same(2),
        if hot { Color32::WHITE } else { HANDLE },
        if hot {
            Stroke::new(1.0_f32, tokens.accent_mint)
        } else {
            Stroke::NONE
        },
        StrokeKind::Inside,
    );

    if resp.double_clicked() {
        if (*value - default).abs() > 1e-4 {
            *value = default;
            changed = true;
        }
    } else if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let raw = ((pos.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
            let span = max - min;
            let v = if log && min > 0.0 {
                let mn = min.max(1e-3);
                mn * (max / mn).powf(raw)
            } else {
                min + raw * span
            };
            let v = if span <= 6.0 {
                (v * 20.0).round() / 20.0
            } else if span > 40.0 {
                v.round()
            } else {
                (v * 10.0).round() / 10.0
            }
            .clamp(min, max);
            if (v - *value).abs() > 1e-4 {
                *value = v;
                changed = true;
            }
        }
    }
    changed
}

fn toggle_switch(ui: &mut Ui, on: &mut bool, tokens: ThemeTokens) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 16.0), Sense::click());
    let p = ui.painter_at(rect);
    let bg = if *on {
        tokens.accent_mint
    } else {
        blend(tokens.bg_inset, tokens.text_weak, 0.25)
    };
    p.rect(rect, CornerRadius::same(8), bg, Stroke::NONE, StrokeKind::Inside);
    let kx = if *on { rect.right() - 8.0 } else { rect.left() + 8.0 };
    p.circle_filled(Pos2::new(kx, rect.center().y), 6.0, Color32::WHITE);
    if resp.clicked() {
        *on = !*on;
        true
    } else {
        false
    }
}

fn studio_pill_btn(
    ui: &mut Ui,
    label: &str,
    active: bool,
    width: f32,
    height: f32,
    accent: Color32,
    tokens: ThemeTokens,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let p = ui.painter_at(rect);
    let bg = if active {
        blend(tokens.bg_inset, accent, 0.22)
    } else if resp.hovered() {
        blend(tokens.bg_inset, tokens.text_weak, 0.14)
    } else {
        tokens.bg_strip
    };
    let border = if active {
        accent
    } else if resp.hovered() {
        tokens.border
    } else {
        tokens.border_soft
    };
    let fg = if active {
        accent
    } else if resp.hovered() {
        tokens.text_strong
    } else {
        tokens.text_weak
    };
    p.rect(rect, CornerRadius::same(4), bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, label, FontId::monospace(9.0), fg);
    resp
}

// ------------------------------------------------------ transient full view

fn transient_full_ui(
    ui: &mut Ui,
    node: &mut DspNode,
    state: &mut DspUi,
    tr: &Strings,
    tokens: ThemeTokens,
    changed: &mut bool,
) {
    let avail_h = ui.available_height().max(160.0);
    egui::ScrollArea::vertical()
        .id_salt("transient_full_scroll")
        .auto_shrink([false, false])
        .max_height(avail_h)
        .show(ui, |ui| {
            ui.add_enabled_ui(node.enabled, |ui| {
                let att = node.param(0);
                let sus = node.param(1);
                let mix = node.param(2);
                let sens = node.param(3);

                let att_db = att * 0.12;
                let sus_db = sus * 0.12;
                let start_db = att_db * (mix * 0.01);
                let body_db = sus_db * (mix * 0.01);
                let start_frac = (0.12 + (sens / 24.0) * 0.14).clamp(0.08, 0.35);
                let start_ms = (start_frac * 1800.0).round() as i32;
                let word_pct = (start_frac * 100.0).round() as i32;

                if state.transient_display {
                    let status = if att.abs() < 0.5 && sus.abs() < 0.5 {
                        "NOTHING SET YET".to_string()
                    } else {
                        format!("STARTS {:+.1} dB  ·  BODY {:+.1} dB", start_db, body_db)
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("ONSET SPLIT")
                                .monospace()
                                .size(9.5)
                                .color(tokens.text_weak),
                        );
                        ui.label(
                            RichText::new("the block at the bottom is the part of each word this node treats as a start")
                                .size(10.0)
                                .color(tokens.text_weak),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(status)
                                    .monospace()
                                    .size(9.5)
                                    .strong()
                                    .color(if att.abs() < 0.5 && sus.abs() < 0.5 {
                                        tokens.text_strong
                                    } else {
                                        tokens.accent_mint
                                    }),
                            );
                        });
                    });
                    ui.add_space(6.0);

                    let plot_w = ui.available_width().max(200.0);
                    let plot_h = (avail_h * 0.36).clamp(130.0, 196.0);
                    let (grect, _) = ui.allocate_exact_size(Vec2::new(plot_w, plot_h), Sense::hover());
                    draw_onset_split_plot(&ui.painter_at(grect), grect, att_db, sus_db, sens, tokens);
                    ui.add_space(8.0);

                    // Summary stats strip
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(22.0, 4.0);
                        for (val, cap) in [
                            (format!("{start_ms} ms"), "counted as a start".to_string()),
                            (format!("{start_db:+.1} dB"), "on the starts".to_string()),
                            (format!("{body_db:+.1} dB"), "on the body".to_string()),
                            (format!("{word_pct}%"), "of the word".to_string()),
                        ] {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(RichText::new(val).monospace().size(12.0).strong().color(tokens.text_strong));
                                ui.label(RichText::new(cap).size(9.5).color(tokens.text_weak));
                            });
                        }
                    });
                    ui.add_space(6.0);

                    let sens_desc = if sens < 4.0 {
                        "gentle"
                    } else if sens < 12.0 {
                        "middling"
                    } else {
                        "sharp"
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "SENSITIVITY {:.0} dB {}    ATTACK {:.0}% {:+.1} dB    SUSTAIN {:.0}% {:+.1} dB",
                                sens, sens_desc, att, att_db, sus, sus_db
                            ))
                            .monospace()
                            .size(9.5)
                            .color(tokens.text_mid),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}% mix", mix))
                                    .monospace()
                                    .size(9.5)
                                    .color(tokens.text_weak),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("these come from the settings, worked out with the same sums the engine uses, over one example word: three syllables from a voice peaking at −6 dB, ref 150 Hz.")
                            .size(9.5)
                            .color(tokens.text_weak),
                    );
                    ui.add_space(10.0);
                }

                // BEGINNER: 3-column horizontal layout for Attack, Sustain, Mix
                let specs = node.kind.params();
                let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                ui.painter().line_segment([line.left_center(), line.right_center()], Stroke::new(1.0_f32, tokens.border_soft));
                ui.add_space(6.0);
                group_header(ui, &mut state.open[0], tr.dsp_tier_beg, tr.dsp_tier_beg_sub, tokens.accent_mint, tr, tokens);
                if state.open[0] {
                    ui.add_space(4.0);
                    let w = ui.available_width();
                    let cols = if w >= 460.0 { 3 } else if w >= 290.0 { 2 } else { 1 };
                    let gap = 14.0;
                    let col_w = ((w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
                    for chunk in [0usize, 1, 2].chunks(cols) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for &idx in chunk {
                                ui.vertical(|ui| {
                                    ui.set_width(col_w);
                                    ui.set_max_width(col_w);
                                    *changed |= single_param_row(ui, node, &specs[idx], idx, tokens);
                                });
                            }
                        });
                        ui.add_space(6.0);
                    }
                }

                group_rows(ui, node, &[3], 1, true, state, tr, tokens, changed);
            });
        });
}

fn draw_onset_split_plot(
    p: &Painter,
    rect: Rect,
    att_db: f32,
    sus_db: f32,
    sens_db: f32,
    tokens: ThemeTokens,
) {
    p.rect(rect, CornerRadius::same(4), tokens.bg_inset, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);

    let gl = rect.left() + 48.0;
    let gr = rect.right() - 10.0;
    let gt = rect.top() + 10.0;
    let gb = rect.bottom() - 20.0;
    let gw = (gr - gl).max(40.0);
    let gh = (gb - gt).max(40.0);

    // Subtle vertical time grid lines
    for (i, lbl) in ["0s", "300", "600", "900", "1.2s", "1.5s", "1.8s"].iter().enumerate() {
        let x = gl + gw * (i as f32 / 6.0);
        p.line_segment([Pos2::new(x, gt), Pos2::new(x, gb)], Stroke::new(0.7_f32, tokens.border_soft.linear_multiply(0.55)));
        p.text(
            Pos2::new(x, rect.bottom() - 9.0),
            Align2::CENTER_CENTER,
            *lbl,
            FontId::monospace(8.0),
            tokens.text_weak,
        );
    }
    p.text(Pos2::new(rect.left() + 8.0, rect.bottom() - 9.0), Align2::LEFT_CENTER, "time,", FontId::monospace(8.0), tokens.text_weak);

    // Y-axis sections: top envelope (0..0.34), center gain delta (0.34..0.72), bottom onset pulses (0.72..1.0)
    let y_same = gt + gh * 0.50;
    let y_split_top = gt + gh * 0.72;
    let y_split_bot = gb - 2.0;

    for (y, lbl) in [
        (gt + gh * 0.06, "loudest"),
        (gt + gh * 0.24, "-48"),
        (gt + gh * 0.34, "+12"),
        (gt + gh * 0.42, "+6"),
        (y_same, "same"),
        (gt + gh * 0.58, "-6"),
        (gt + gh * 0.66, "-12"),
        (y_split_top + 4.0, "all start"),
        (y_split_bot - 4.0, "all body"),
    ] {
        p.line_segment([Pos2::new(gl, y), Pos2::new(gr, y)], Stroke::new(0.7_f32, tokens.border_soft.linear_multiply(0.5)));
        p.text(
            Pos2::new(gl - 6.0, y),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::monospace(8.0),
            if lbl == "same" { tokens.text_mid } else { tokens.text_weak },
        );
    }

    // Example 3-syllable word envelope near top
    let env_at = |t: f32| -> f32 {
        let pulse = |c: f32, r: f32, h: f32| {
            if t < c {
                0.0
            } else {
                let d = t - c;
                h * (1.0 - (-d / 0.015).exp()) * (-d / r).exp()
            }
        };
        (pulse(0.06, 0.26, 0.92) + pulse(0.32, 0.16, 0.72) + pulse(0.56, 0.34, 0.95)).clamp(0.0, 1.0)
    };
    let n = 120;
    let mut env_pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let e = env_at(t);
        let y = gt + gh * (0.24 - e * 0.19);
        env_pts.push(Pos2::new(gl + t * gw, y));
    }
    p.add(egui::Shape::line(env_pts, Stroke::new(1.2_f32, tokens.text_weak)));
    p.text(
        Pos2::new(gl + 12.0, gt + gh * 0.06),
        Align2::LEFT_CENTER,
        "an example word, ref 150 Hz",
        FontId::monospace(8.0),
        tokens.text_weak,
    );

    // Center "same" horizontal mint line + reactive target curve for starts & body
    p.line_segment([Pos2::new(gl, y_same), Pos2::new(gr, y_same)], Stroke::new(1.8_f32, tokens.accent_mint));
    let sens_scale = 0.75 + (sens_db / 24.0) * 0.5;
    let onset_mask = |t: f32| -> f32 {
        let s = |c: f32, w: f32| {
            if t >= c && t <= c + w * sens_scale {
                let u = (t - c) / (w * sens_scale).max(0.02);
                (1.0 - u).powf(1.3)
            } else {
                0.0
            }
        };
        (s(0.06, 0.13) * 0.95 + s(0.32, 0.11) * 0.8 + s(0.56, 0.14) * 0.98).clamp(0.0, 1.0)
    };

    if att_db.abs() > 0.05 || sus_db.abs() > 0.05 {
        let mut gain_pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let m = onset_mask(t);
            let db = m * att_db + (1.0 - m) * sus_db;
            let y = (y_same - (db / 12.0).clamp(-1.0, 1.0) * (gh * 0.16)).clamp(gt + gh * 0.32, y_split_top - 2.0);
            gain_pts.push(Pos2::new(gl + t * gw, y));
        }
        p.add(egui::Shape::line(gain_pts, Stroke::new(1.8_f32, ORANGE)));
    }
    p.text(Pos2::new(gr - 6.0, y_same - 8.0), Align2::RIGHT_CENTER, "set for starts", FontId::monospace(7.5), tokens.text_weak);
    p.text(Pos2::new(gr - 6.0, y_same + 9.0), Align2::RIGHT_CENTER, "set for the body", FontId::monospace(7.5), tokens.text_weak);

    // Bottom onset pulses (filled translucent mint matching screenshot)
    let mut split_pts = Vec::with_capacity(n + 1);
    let mut mesh = egui::Mesh::default();
    let fill_col = tokens.accent_mint.linear_multiply(0.26);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let m = onset_mask(t);
        let y = y_split_bot - m * (y_split_bot - y_split_top);
        split_pts.push(Pos2::new(gl + t * gw, y));
    }
    for w in split_pts.windows(2) {
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(w[0], fill_col);
        mesh.colored_vertex(w[1], fill_col);
        mesh.colored_vertex(Pos2::new(w[0].x, y_split_bot), fill_col.linear_multiply(0.4));
        mesh.colored_vertex(Pos2::new(w[1].x, y_split_bot), fill_col.linear_multiply(0.4));
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::line(split_pts, Stroke::new(1.5_f32, tokens.accent_mint)));
}

// ------------------------------------------------------------- visual panel

fn db_y(db: f32, top: f32, bottom: f32) -> f32 {
    top + ((-db) / 60.0).clamp(0.0, 1.0) * (bottom - top)
}

#[allow(clippy::too_many_arguments)]
fn visual_panel(
    ui: &mut Ui,
    node: &mut DspNode,
    state: &mut DspUi,
    meter: Option<NodeMeterSnap>,
    tokens: ThemeTokens,
    body_h: f32,
    changed: &mut bool,
    audition_update: &mut Option<(u64, u8)>,
) {
    let w = ui.available_width().max(130.0);
    let inner = Rect::from_min_size(ui.cursor().min, Vec2::new(w, (body_h - 4.0).max(140.0)));
    match node.kind {
        NodeKind::NoiseSuppression => {
            let (rect, _) = ui.allocate_exact_size(inner.size(), Sense::hover());
            noise_dial(&ui.painter_at(rect), rect, node.param(0), meter, tokens);
        }
        NodeKind::Gain => {
            gain_panel(ui, inner.size(), node, meter, tokens, changed);
        }
        NodeKind::Compressor => {
            compressor_panel(ui, inner.size(), node, state, meter, tokens, audition_update);
        }
        NodeKind::Limiter => {
            let (rect, _) = ui.allocate_exact_size(inner.size(), Sense::hover());
            limiter_panel(&ui.painter_at(rect), rect, node.param(0), meter, tokens);
        }
        NodeKind::Gate => {
            let (rect, _) = ui.allocate_exact_size(inner.size(), Sense::hover());
            gate_panel(&ui.painter_at(rect), rect, node.param(0), meter, tokens);
        }
        NodeKind::DeEsser => {
            de_esser_panel(ui, inner.size(), node, state, meter, tokens, changed, audition_update);
        }
        _ => {
            let (rect, _) = ui.allocate_exact_size(inner.size(), Sense::hover());
            about_panel(&ui.painter_at(rect), rect, node.kind.description(), tokens);
        }
    }
}

fn noise_dial(p: &Painter, r: Rect, mix_pct: f32, meter: Option<NodeMeterSnap>, tokens: ThemeTokens) {
    let cx = r.center().x;
    let center = Pos2::new(cx, r.top() + 72.0);
    let radius = 46.0_f32;
    let (voice_pct, removed_db) = match meter {
        Some(m) => (m.aux_a, m.aux_b),
        None => (4.0, -16.7 * (mix_pct * 0.01)),
    };

    // Dark recessed circular gauge + glowing mint top arc
    p.circle_stroke(center, radius, Stroke::new(7.0_f32, blend(tokens.bg_inset, tokens.text_weak, 0.16)));
    let arc_half = (0.14 + (voice_pct / 100.0) * 1.1).clamp(0.14, 1.4);
    let steps = 20;
    let mut arc = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = -std::f32::consts::FRAC_PI_2 - arc_half + (2.0 * arc_half) * (i as f32 / steps as f32);
        arc.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    p.add(egui::Shape::line(arc.clone(), Stroke::new(9.0_f32, tokens.accent_mint.linear_multiply(0.24))));
    p.add(egui::Shape::line(arc, Stroke::new(5.5_f32, tokens.accent_mint)));

    p.circle_filled(center, 18.0, tokens.accent_mint.linear_multiply(0.12));
    p.text(
        center,
        Align2::CENTER_CENTER,
        format!("{:.0}%", voice_pct.clamp(0.0, 100.0)),
        FontId::monospace(12.5),
        tokens.text_strong,
    );

    let y = center.y + radius + 24.0;
    p.text(Pos2::new(cx, y), Align2::CENTER_CENTER, "V O I C E", FontId::monospace(10.0), tokens.text_mid);

    let y2 = y + 26.0;
    let bx0 = (cx - 86.0).max(r.left() + 4.0);
    let bx1 = (cx + 86.0).min(r.right() - 4.0);
    p.text(Pos2::new(bx0, y2), Align2::LEFT_CENTER, "NOISE REMOVED", FontId::monospace(8.8), ORANGE);
    p.text(
        Pos2::new(bx1, y2),
        Align2::RIGHT_CENTER,
        format!("{:.1} dB", removed_db.clamp(-60.0, 0.0)),
        FontId::monospace(9.5),
        ORANGE,
    );
    let bar = Rect::from_min_size(Pos2::new(bx0, y2 + 12.0), Vec2::new((bx1 - bx0).max(40.0), 7.0));
    p.rect(bar, CornerRadius::same(3), blend(tokens.bg_inset, tokens.text_weak, 0.14), Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    let fill_frac = ((removed_db.abs() / 36.0) * (mix_pct * 0.01).max(0.1)).clamp(0.05, 1.0);
    p.rect_filled(
        Rect::from_min_size(bar.min, Vec2::new(bar.width() * fill_frac, bar.height())),
        CornerRadius::same(3),
        ORANGE,
    );
    p.text(
        Pos2::new(cx, bar.bottom() + 18.0),
        Align2::CENTER_CENTER,
        "+30 ms latency",
        FontId::monospace(9.0),
        tokens.text_weak,
    );
}

fn gain_panel(
    ui: &mut Ui,
    size: Vec2,
    node: &mut DspNode,
    meter: Option<NodeMeterSnap>,
    tokens: ThemeTokens,
    changed: &mut bool,
) {
    let gain = node.param(0);
    let pan = node.param(1);
    let inv = node.param(2) >= 0.5;
    let (l_db, r_db) = meter.map(|m| (m.l_db, m.r_db)).unwrap_or((-60.0, -60.0));

    let (r, _) = ui.allocate_exact_size(Vec2::new(size.x, (size.y - 60.0).max(90.0)), Sense::hover());
    let p = ui.painter_at(r);
    let cx = r.center().x;

    p.text(
        Pos2::new(cx, r.top() + 8.0),
        Align2::CENTER_CENTER,
        format!("{:+.1} dB", gain),
        FontId::monospace(11.5),
        tokens.text_strong,
    );

    let bar_top = r.top() + 26.0;
    let bar_bot = r.bottom() - 20.0;
    let bw = 26.0_f32;
    let gap = 6.0_f32;
    let x0 = cx - (bw * 2.0 + gap) / 2.0;

    for db in TICKS {
        let y = db_y(db, bar_top, bar_bot);
        let label = if db == 0.0 { "0".to_string() } else { format!("{:.0}", db) };
        p.text(Pos2::new(x0 - 8.0, y), Align2::RIGHT_CENTER, label, FontId::monospace(8.0), tokens.text_weak);
    }

    for (k, (label, lvl)) in [("L", l_db), ("R", r_db)].iter().enumerate() {
        let x = x0 + k as f32 * (bw + gap);
        let rr = Rect::from_min_size(Pos2::new(x, bar_top), Vec2::new(bw, bar_bot - bar_top));
        p.rect(rr, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
        let fy = db_y(*lvl, bar_top, bar_bot);
        if fy < bar_bot - 2.0 {
            let fill = Rect::from_min_max(Pos2::new(x + 1.0, fy), Pos2::new(x + bw - 1.0, bar_bot - 1.0));
            p.rect_filled(fill, CornerRadius::same(1), tokens.accent_mint);
        }
        p.line_segment(
            [Pos2::new(x + 1.0, bar_bot - 1.5), Pos2::new(x + bw - 1.0, bar_bot - 1.5)],
            Stroke::new(2.0_f32, tokens.accent_mint),
        );
        p.text(Pos2::new(x + bw / 2.0, bar_bot + 10.0), Align2::CENTER_CENTER, *label, FontId::monospace(8.5), tokens.text_weak);
    }

    // Interactive L --●-- R pan strip
    let pan_w = (size.x - 16.0).clamp(80.0, 150.0);
    ui.horizontal(|ui| {
        ui.add_space(((size.x - pan_w) * 0.5).max(0.0));
        let (pr, pan_resp) = ui.allocate_exact_size(Vec2::new(pan_w, 22.0), Sense::click_and_drag());
        let pan_resp = pan_resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let pp = ui.painter_at(pr);
        let py = pr.top() + 6.0;
        let px0 = pr.left() + 8.0;
        let px1 = pr.right() - 8.0;
        pp.line_segment([Pos2::new(px0, py), Pos2::new(px1, py)], Stroke::new(2.5_f32, tokens.border_soft));
        let dot_x = pr.center().x + pan.clamp(-1.0, 1.0) * (px1 - px0) * 0.5;
        pp.circle_filled(Pos2::new(dot_x, py), 6.5, tokens.accent_mint.linear_multiply(0.28));
        pp.circle_filled(Pos2::new(dot_x, py), 4.5, tokens.accent_mint);
        pp.text(Pos2::new(pr.left() + 4.0, pr.bottom() - 3.0), Align2::LEFT_CENTER, "L", FontId::monospace(8.0), tokens.text_weak);
        pp.text(Pos2::new(pr.right() - 4.0, pr.bottom() - 3.0), Align2::RIGHT_CENTER, "R", FontId::monospace(8.0), tokens.text_weak);

        if pan_resp.double_clicked() {
            node.params[1] = 0.0;
            *changed = true;
        } else if pan_resp.dragged() || pan_resp.clicked() {
            if let Some(pos) = pan_resp.interact_pointer_pos() {
                let v = (((pos.x - pr.center().x) / ((px1 - px0) * 0.5).max(1.0)) * 20.0).round() / 20.0;
                node.params[1] = v.clamp(-1.0, 1.0);
                *changed = true;
            }
        }
    });
    ui.add_space(6.0);

    // Interactive ø INV button
    ui.horizontal(|ui| {
        ui.add_space(((size.x - 56.0) * 0.5).max(0.0));
        if studio_pill_btn(ui, "ø INV", inv, 56.0, 22.0, tokens.accent_mint, tokens).clicked() {
            node.params[2] = if inv { 0.0 } else { 1.0 };
            *changed = true;
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn compressor_panel(
    ui: &mut Ui,
    size: Vec2,
    node: &DspNode,
    state: &mut DspUi,
    meter: Option<NodeMeterSnap>,
    tokens: ThemeTokens,
    audition_update: &mut Option<(u64, u8)>,
) {
    let thr = node.param(0);
    let ratio = node.param(1);
    let knee = node.param(4);
    let sc_hp = node.param(6);
    let sc_lp = node.param(7);
    let (l_db, r_db, gr_db) = meter.map(|m| (m.l_db, m.r_db, m.gr_db)).unwrap_or((-60.0, -60.0, 0.0));
    let active = gr_db > 0.25;

    let upper_h = (size.y - 210.0).clamp(110.0, 260.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(size.x, upper_h), Sense::hover());
    let p = ui.painter_at(r);
    let cx = r.center().x;

    // Status pill header
    p.circle_filled(
        Pos2::new(cx, r.top() + 6.0),
        3.0,
        if active { tokens.accent_mint } else { blend(tokens.bg_inset, tokens.text_weak, 0.4) },
    );
    p.text(
        Pos2::new(cx, r.top() + 20.0),
        Align2::CENTER_CENTER,
        if active { "COMPRESSING" } else { "PASSING" },
        FontId::monospace(9.5),
        if active { tokens.accent_mint } else { tokens.text_mid },
    );

    let bar_top = r.top() + 36.0;
    let bar_bot = r.bottom() - 18.0;
    let bw = 22.0_f32;
    let gw = 9.0_f32;
    let gap = 5.0_f32;
    let total = bw * 2.0 + gw + gap * 2.0;
    let x0 = cx - total * 0.5;

    for db in TICKS {
        let y = db_y(db, bar_top, bar_bot);
        let label = if db == 0.0 { "0".to_string() } else { format!("{:.0}", db) };
        p.text(Pos2::new(x0 - 6.0, y), Align2::RIGHT_CENTER, label, FontId::monospace(7.5), tokens.text_weak);
    }

    let y_cap = db_y(-3.0, bar_top, bar_bot);
    for (k, (label, lvl)) in [("L", l_db), ("R", r_db)].iter().enumerate() {
        let x = x0 + k as f32 * (bw + gap);
        let rr = Rect::from_min_size(Pos2::new(x, bar_top), Vec2::new(bw, bar_bot - bar_top));
        p.rect(rr, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
        // -3..0 dB red headroom cap
        let cap = Rect::from_min_max(Pos2::new(x + 1.0, bar_top + 1.0), Pos2::new(x + bw - 1.0, y_cap));
        p.rect_filled(cap, CornerRadius::ZERO, RED_CAP.linear_multiply(0.14));
        p.line_segment([Pos2::new(x + 1.0, y_cap), Pos2::new(x + bw - 1.0, y_cap)], Stroke::new(1.0_f32, RED_CAP.linear_multiply(0.75)));

        let fy = db_y(*lvl, bar_top, bar_bot);
        if fy < bar_bot - 2.0 {
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x + 1.0, fy), Pos2::new(x + bw - 1.0, bar_bot - 1.0)),
                CornerRadius::same(1),
                tokens.accent_mint,
            );
        }
        p.line_segment([Pos2::new(x + 1.0, bar_bot - 1.5), Pos2::new(x + bw - 1.0, bar_bot - 1.5)], Stroke::new(2.0_f32, tokens.accent_mint));
        p.text(Pos2::new(x + bw * 0.5, bar_bot + 10.0), Align2::CENTER_CENTER, *label, FontId::monospace(8.0), tokens.text_weak);
    }

    // GR meter column (top-down orange fill)
    let gx = x0 + (bw + gap) * 2.0;
    let grr = Rect::from_min_size(Pos2::new(gx, bar_top), Vec2::new(gw, bar_bot - bar_top));
    p.rect(grr, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    if gr_db > 0.1 {
        let g_bot = db_y(-gr_db, bar_top, bar_bot).min(bar_bot - 1.0);
        p.rect_filled(Rect::from_min_max(Pos2::new(gx + 1.0, bar_top + 1.0), Pos2::new(gx + gw - 1.0, g_bot)), CornerRadius::same(1), ORANGE);
    }
    p.text(Pos2::new(gx + gw * 0.5, bar_top - 6.0), Align2::CENTER_CENTER, format!("{:.1}", gr_db), FontId::monospace(7.5), ORANGE);
    p.text(Pos2::new(gx + gw * 0.5, bar_bot + 10.0), Align2::CENTER_CENTER, "GR", FontId::monospace(8.0), ORANGE);
    p.text(Pos2::new(gx + gw + 4.0, bar_bot - 2.0), Align2::LEFT_CENTER, "-∞", FontId::monospace(7.5), tokens.text_weak);

    // KNEE translucent band + THR mint line across L and R meters
    let span_end = x0 + bw * 2.0 + gap;
    let k_top = db_y((thr + knee * 0.5).min(0.0), bar_top, bar_bot);
    let k_bot = db_y((thr - knee * 0.5).max(-60.0), bar_top, bar_bot);
    if k_bot > k_top + 2.0 {
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x0, k_top), Pos2::new(span_end, k_bot)),
            CornerRadius::ZERO,
            tokens.accent_mint.linear_multiply(0.14),
        );
        p.text(Pos2::new(gx + gw + 6.0, k_top + 3.0), Align2::LEFT_CENTER, "KNEE", FontId::monospace(7.5), tokens.accent_mint.linear_multiply(0.8));
    }
    let ty = db_y(thr, bar_top, bar_bot);
    p.line_segment([Pos2::new(x0, ty), Pos2::new(span_end, ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    p.text(Pos2::new(gx + gw + 6.0, ty), Align2::LEFT_CENTER, "THR", FontId::monospace(8.0), tokens.accent_mint);

    ui.add_space(6.0);

    // Transfer Knee Curve box
    let curve_sz = (size.x - 24.0).clamp(90.0, 126.0);
    let (cr, _) = ui.allocate_exact_size(Vec2::new(size.x, curve_sz), Sense::hover());
    let g = Rect::from_center_size(cr.center(), Vec2::splat(curve_sz));
    draw_knee_curve(&ui.painter_at(cr), g, thr, ratio, knee, tokens);

    ui.add_space(8.0);

    // DETECTION BAND (SC HP .. SC LP) + LISTEN pill
    let band_w = (size.x - 16.0).clamp(110.0, 176.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("DETECTION BAND").monospace().size(8.5).color(tokens.text_weak));
        let (br, _) = ui.allocate_exact_size(Vec2::new(band_w, 30.0), Sense::hover());
        let bp = ui.painter_at(br);
        let track = Rect::from_min_size(br.min, Vec2::new(br.width(), 16.0));
        bp.rect(track, CornerRadius::same(3), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
        let fx = |hz: f32| -> f32 {
            track.left() + ((hz.clamp(20.0, 20000.0) / 20.0).ln() / (1000.0_f32).ln()).clamp(0.0, 1.0) * track.width()
        };
        let x0 = fx(sc_hp);
        let x1 = fx(sc_lp.max(sc_hp + 20.0));
        let active_band = Rect::from_min_max(Pos2::new(x0, track.top() + 1.0), Pos2::new(x1, track.bottom() - 1.0));
        bp.rect_filled(active_band, CornerRadius::same(2), tokens.accent_mint.linear_multiply(0.24));
        bp.line_segment([Pos2::new(x0, track.top() + 1.0), Pos2::new(x0, track.bottom() - 1.0)], Stroke::new(1.5_f32, tokens.accent_mint));
        bp.line_segment([Pos2::new(x1, track.top() + 1.0), Pos2::new(x1, track.bottom() - 1.0)], Stroke::new(1.5_f32, tokens.accent_mint));
        for (hz, lbl) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
            bp.text(Pos2::new(fx(hz), br.bottom() - 5.0), Align2::CENTER_CENTER, lbl, FontId::monospace(7.5), tokens.text_weak);
        }

        ui.add_space(4.0);
        let is_listen = state.audition_mode == 1;
        if studio_pill_btn(ui, "LISTEN", is_listen, 68.0, 22.0, tokens.accent_mint, tokens).clicked() {
            state.audition_mode = if is_listen { 0 } else { 1 };
            *audition_update = Some((node.id, state.audition_mode));
        }
    });
}

fn draw_knee_curve(p: &Painter, g: Rect, thr: f32, ratio: f32, knee: f32, tokens: ThemeTokens) {
    p.rect(g, CornerRadius::same(3), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    const LO: f32 = -60.0;
    const HI: f32 = 0.0;

    let to_xy = |in_db: f32, out_db: f32| -> Pos2 {
        let tx = ((in_db - LO) / (HI - LO)).clamp(0.0, 1.0);
        let ty = ((out_db - LO) / (HI - LO)).clamp(0.0, 1.0);
        Pos2::new(g.left() + tx * g.width(), g.bottom() - ty * g.height())
    };
    let transfer = |db: f32| -> f32 {
        let r = ratio.max(1.0);
        let diff = db - thr;
        let over = if knee <= 0.01 {
            diff.max(0.0)
        } else if 2.0 * diff <= -knee {
            0.0
        } else if 2.0 * diff >= knee {
            diff
        } else {
            let x = diff + knee * 0.5;
            (x * x) / (2.0 * knee)
        };
        db - over * (1.0 - 1.0 / r)
    };

    for db in [-40.0_f32, -20.0] {
        let p_in = to_xy(db, LO);
        let p_out = to_xy(LO, db);
        p.line_segment([Pos2::new(p_in.x, g.top()), Pos2::new(p_in.x, g.bottom())], Stroke::new(0.7_f32, tokens.border_soft.linear_multiply(0.5)));
        p.line_segment([Pos2::new(g.left(), p_out.y), Pos2::new(g.right(), p_out.y)], Stroke::new(0.7_f32, tokens.border_soft.linear_multiply(0.5)));
        p.text(Pos2::new(p_in.x, g.bottom() - 7.0), Align2::CENTER_CENTER, format!("{:.0}", db), FontId::monospace(7.0), tokens.text_weak);
        p.text(Pos2::new(g.left() + 4.0, p_out.y), Align2::LEFT_CENTER, format!("{:.0}", db), FontId::monospace(7.0), tokens.text_weak);
    }

    // Unity diagonal
    p.line_segment([to_xy(LO, LO), to_xy(HI, HI)], Stroke::new(0.8_f32, tokens.border_soft));

    // Soft-knee curve
    let n = 36;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let db = LO + (HI - LO) * (i as f32 / n as f32);
        pts.push(to_xy(db, transfer(db)));
    }
    p.add(egui::Shape::line(pts, Stroke::new(1.8_f32, tokens.accent_mint)));

    // Threshold crosshairs + coordinate badges
    let pt = to_xy(thr, transfer(thr));
    p.extend(egui::Shape::dashed_line(&[Pos2::new(pt.x, g.top()), Pos2::new(pt.x, g.bottom())], Stroke::new(0.9_f32, tokens.accent_mint.linear_multiply(0.6)), 3.0, 3.0));
    p.extend(egui::Shape::dashed_line(&[Pos2::new(g.left(), pt.y), Pos2::new(g.right(), pt.y)], Stroke::new(0.9_f32, tokens.accent_mint.linear_multiply(0.6)), 3.0, 3.0));
    p.circle_filled(pt, 2.5, tokens.accent_mint);

    let thr_lbl = format!("{:.1}", thr);
    let badge_y = Rect::from_min_size(Pos2::new(g.left() + 3.0, (pt.y - 6.0).clamp(g.top() + 2.0, g.bottom() - 14.0)), Vec2::new(32.0, 12.0));
    p.rect_filled(badge_y, CornerRadius::same(2), blend(tokens.bg_inset, Color32::BLACK, 0.4));
    p.text(badge_y.center(), Align2::CENTER_CENTER, &thr_lbl, FontId::monospace(7.5), tokens.accent_mint);

    let badge_x = Rect::from_min_size(Pos2::new((pt.x - 16.0).clamp(g.left() + 2.0, g.right() - 34.0), g.bottom() - 14.0), Vec2::new(32.0, 12.0));
    p.rect_filled(badge_x, CornerRadius::same(2), blend(tokens.bg_inset, Color32::BLACK, 0.4));
    p.text(badge_x.center(), Align2::CENTER_CENTER, &thr_lbl, FontId::monospace(7.5), tokens.accent_mint);
}

fn limiter_panel(
    p: &Painter,
    r: Rect,
    ceil: f32,
    meter: Option<NodeMeterSnap>,
    tokens: ThemeTokens,
) {
    let (l_db, r_db, gr_db) = meter.map(|m| (m.l_db, m.r_db, m.gr_db)).unwrap_or((-60.0, -60.0, 0.0));
    let limiting = gr_db > 0.1;
    let cx = r.center().x;

    p.circle_filled(Pos2::new(cx, r.top() + 8.0), 3.0, if limiting { ORANGE } else { blend(tokens.bg_inset, tokens.text_weak, 0.4) });
    p.text(
        Pos2::new(cx, r.top() + 22.0),
        Align2::CENTER_CENTER,
        if limiting { "LIMITING" } else { "CLEAR" },
        FontId::monospace(9.5),
        if limiting { ORANGE } else { tokens.text_mid },
    );

    let bar_top = r.top() + 42.0;
    let bar_bot = r.bottom() - 22.0;
    let bw = 26.0_f32;
    let gw = 9.0_f32;
    let gap = 5.0_f32;
    let total = bw * 2.0 + gw + gap * 2.0;
    let x0 = cx - total * 0.5;

    for db in TICKS {
        let y = db_y(db, bar_top, bar_bot);
        let label = if db == 0.0 { "0".to_string() } else { format!("{:.0}", db) };
        p.text(Pos2::new(x0 - 8.0, y), Align2::RIGHT_CENTER, label, FontId::monospace(8.0), tokens.text_weak);
    }

    let y_cap = db_y(-3.0, bar_top, bar_bot);
    for (k, (label, lvl)) in [("L", l_db), ("R", r_db)].iter().enumerate() {
        let x = x0 + k as f32 * (bw + gap);
        let rr = Rect::from_min_size(Pos2::new(x, bar_top), Vec2::new(bw, bar_bot - bar_top));
        p.rect(rr, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
        let cap = Rect::from_min_max(Pos2::new(x + 1.0, bar_top + 1.0), Pos2::new(x + bw - 1.0, y_cap));
        p.rect_filled(cap, CornerRadius::ZERO, RED_CAP.linear_multiply(0.14));
        p.line_segment([Pos2::new(x + 1.0, y_cap), Pos2::new(x + bw - 1.0, y_cap)], Stroke::new(1.0_f32, RED_CAP.linear_multiply(0.75)));

        let fy = db_y(*lvl, bar_top, bar_bot);
        if fy < bar_bot - 2.0 {
            p.rect_filled(
                Rect::from_min_max(Pos2::new(x + 1.0, fy), Pos2::new(x + bw - 1.0, bar_bot - 1.0)),
                CornerRadius::same(1),
                tokens.accent_mint,
            );
        }
        p.line_segment([Pos2::new(x + 1.0, bar_bot - 1.5), Pos2::new(x + bw - 1.0, bar_bot - 1.5)], Stroke::new(2.0_f32, tokens.accent_mint));
        p.text(Pos2::new(x + bw * 0.5, bar_bot + 10.0), Align2::CENTER_CENTER, *label, FontId::monospace(8.5), tokens.text_weak);
    }

    let gx = x0 + (bw + gap) * 2.0;
    let grr = Rect::from_min_size(Pos2::new(gx, bar_top), Vec2::new(gw, bar_bot - bar_top));
    p.rect(grr, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    if gr_db > 0.05 {
        let g_bot = db_y(-gr_db, bar_top, bar_bot).min(bar_bot - 1.0);
        p.rect_filled(Rect::from_min_max(Pos2::new(gx + 1.0, bar_top + 1.0), Pos2::new(gx + gw - 1.0, g_bot)), CornerRadius::same(1), ORANGE);
    }
    p.text(Pos2::new(gx + gw * 0.5, bar_top - 7.0), Align2::CENTER_CENTER, format!("{:.1}", gr_db), FontId::monospace(8.0), ORANGE);
    p.text(Pos2::new(gx + gw * 0.5, bar_bot + 10.0), Align2::CENTER_CENTER, "GR", FontId::monospace(8.5), ORANGE);
    p.text(Pos2::new(gx + gw + 4.0, bar_bot - 2.0), Align2::LEFT_CENTER, "-∞", FontId::monospace(8.0), tokens.text_weak);

    // Mint CEIL line across L & R bars
    let ty = db_y(ceil, bar_top, bar_bot);
    p.line_segment([Pos2::new(x0, ty), Pos2::new(x0 + bw * 2.0 + gap, ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    p.text(Pos2::new(gx + gw + 6.0, ty), Align2::LEFT_CENTER, "CEIL", FontId::monospace(8.5), tokens.accent_mint);
}

fn gate_panel(p: &Painter, r: Rect, thr: f32, meter: Option<NodeMeterSnap>, tokens: ThemeTokens) {
    let cx = r.center().x;
    let open = meter.map(|m| m.aux_a > 0.5).unwrap_or(false);
    let lvl = meter.map(|m| m.l_db).unwrap_or(-60.0);
    p.circle_filled(Pos2::new(cx, r.top() + 8.0), 3.0, if open { tokens.accent_mint } else { ORANGE });
    p.text(
        Pos2::new(cx, r.top() + 22.0),
        Align2::CENTER_CENTER,
        if open { "OPEN" } else { "CLOSED" },
        FontId::monospace(9.5),
        if open { tokens.accent_mint } else { tokens.text_weak },
    );
    let bar_top = r.top() + 40.0;
    let bar_bot = r.bottom() - 22.0;
    let bw = 28.0;
    let rr = Rect::from_min_size(Pos2::new(cx - bw * 0.5, bar_top), Vec2::new(bw, bar_bot - bar_top));
    p.rect(rr, CornerRadius::same(3), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    let fy = db_y(lvl, bar_top, bar_bot);
    if fy < bar_bot - 2.0 {
        p.rect_filled(Rect::from_min_max(Pos2::new(rr.left() + 1.0, fy), Pos2::new(rr.right() - 1.0, bar_bot - 1.0)), CornerRadius::same(2), tokens.accent_mint);
    }
    let ty = db_y(thr, bar_top, bar_bot);
    p.line_segment([Pos2::new(rr.left(), ty), Pos2::new(rr.right(), ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    p.text(Pos2::new(rr.right() + 5.0, ty), Align2::LEFT_CENTER, "THR", FontId::monospace(8.5), tokens.accent_mint);
}

#[allow(clippy::too_many_arguments)]
fn de_esser_panel(
    ui: &mut Ui,
    size: Vec2,
    node: &mut DspNode,
    state: &mut DspUi,
    meter: Option<NodeMeterSnap>,
    tokens: ThemeTokens,
    changed: &mut bool,
    audition_update: &mut Option<(u64, u8)>,
) {
    let thr = node.param(0);
    let range = node.param(1);
    let freq = node.param(2);
    let bw_x = node.param(3);
    let (det_db, gr_db) = meter.map(|m| (m.aux_a, m.gr_db)).unwrap_or((-60.0, 0.0));
    let active = gr_db > 0.25;

    // 1. Interactive bandpass frequency plot
    let strip_h = (size.y * 0.28).clamp(80.0, 128.0);
    let (plot_r, plot_resp) = ui.allocate_exact_size(Vec2::new(size.x, strip_h + 30.0), Sense::click_and_drag());
    let plot_resp = plot_resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let p = ui.painter_at(plot_r);
    let strip = Rect::from_min_size(Pos2::new(plot_r.left() + 8.0, plot_r.top() + 4.0), Vec2::new((plot_r.width() - 16.0).max(60.0), strip_h));
    p.rect(strip, CornerRadius::same(3), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);

    let fx = |hz: f32| -> f32 {
        strip.left() + ((hz.clamp(2000.0, 16000.0) / 2000.0).ln() / (8.0_f32).ln()).clamp(0.0, 1.0) * strip.width()
    };
    let center_x = fx(freq);
    let half = (strip.width() * 0.065 * bw_x.clamp(0.4, 4.0)).clamp(6.0, strip.width() * 0.45);
    let band = Rect::from_min_max(
        Pos2::new((center_x - half).max(strip.left() + 1.0), strip.top() + 1.0),
        Pos2::new((center_x + half).min(strip.right() - 1.0), strip.bottom() - 1.0),
    );
    p.rect(band, CornerRadius::same(2), tokens.accent_mint.linear_multiply(0.18), Stroke::new(1.0_f32, tokens.accent_mint.linear_multiply(0.75)), StrokeKind::Inside);
    p.extend(egui::Shape::dashed_line(
        &[Pos2::new(center_x, strip.top() + 2.0), Pos2::new(center_x, strip.bottom() - 2.0)],
        Stroke::new(1.5_f32, tokens.accent_mint),
        3.0,
        3.0,
    ));

    for (hz, label) in [(2000.0, "2k"), (3000.0, "3k"), (5000.0, "5k"), (10000.0, "10k"), (15000.0, "15k")] {
        p.text(Pos2::new(fx(hz), strip.bottom() + 8.0), Align2::CENTER_CENTER, label, FontId::monospace(8.0), tokens.text_weak);
    }
    p.text(Pos2::new(center_x, strip.bottom() + 21.0), Align2::CENTER_CENTER, fmt_k(freq), FontId::monospace(9.5), tokens.accent_mint);

    if plot_resp.dragged() || plot_resp.clicked() {
        if let Some(pos) = plot_resp.interact_pointer_pos() {
            let t = ((pos.x - strip.left()) / strip.width().max(1.0)).clamp(0.0, 1.0);
            let hz = (2000.0 * 7.5_f32.powf(t)).clamp(2000.0, 15000.0);
            node.params[2] = (hz / 50.0).round() * 50.0;
            *changed = true;
        }
    }

    // 2. DETECT / GR meters
    let meter_h = (size.y - strip_h - 86.0).clamp(90.0, 260.0);
    let (mr, _) = ui.allocate_exact_size(Vec2::new(size.x, meter_h), Sense::hover());
    let mp = ui.painter_at(mr);
    let bar_top = mr.top() + 8.0;
    let bar_bot = mr.bottom() - 18.0;
    let bw = 26.0_f32;
    let gap = 8.0_f32;
    let x0 = mr.center().x - (bw * 2.0 + gap) * 0.5;

    for db in TICKS {
        let y = db_y(db, bar_top, bar_bot);
        let label = if db == 0.0 { "0".to_string() } else { format!("{:.0}", db) };
        mp.text(Pos2::new(x0 - 6.0, y), Align2::RIGHT_CENTER, label, FontId::monospace(8.0), tokens.text_weak);
    }

    let x_det = x0;
    let x_gr = x0 + bw + gap;
    let r_det = Rect::from_min_size(Pos2::new(x_det, bar_top), Vec2::new(bw, bar_bot - bar_top));
    let r_gr = Rect::from_min_size(Pos2::new(x_gr, bar_top), Vec2::new(bw, bar_bot - bar_top));
    mp.rect(r_det, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);
    mp.rect(r_gr, CornerRadius::same(2), tokens.bg_strip, Stroke::new(1.0_f32, tokens.border_soft), StrokeKind::Inside);

    // -3..0 dB red headroom zone on DETECT
    let y_cap = db_y(-3.0, bar_top, bar_bot);
    mp.rect_filled(Rect::from_min_max(Pos2::new(x_det + 1.0, bar_top + 1.0), Pos2::new(x_det + bw - 1.0, y_cap)), CornerRadius::ZERO, RED_CAP.linear_multiply(0.14));
    mp.line_segment([Pos2::new(x_det + 1.0, y_cap), Pos2::new(x_det + bw - 1.0, y_cap)], Stroke::new(1.0_f32, RED_CAP.linear_multiply(0.75)));

    // Live DETECT and GR bars
    let fy = db_y(det_db, bar_top, bar_bot);
    if fy < bar_bot - 2.0 {
        mp.rect_filled(Rect::from_min_max(Pos2::new(x_det + 1.0, fy), Pos2::new(x_det + bw - 1.0, bar_bot - 1.0)), CornerRadius::same(1), tokens.accent_mint);
    }
    if gr_db > 0.05 {
        let gy = db_y(-gr_db, bar_top, bar_bot).min(bar_bot - 1.0);
        mp.rect_filled(Rect::from_min_max(Pos2::new(x_gr + 1.0, bar_top + 1.0), Pos2::new(x_gr + bw - 1.0, gy)), CornerRadius::same(1), ORANGE);
    }
    mp.text(Pos2::new(x_det + bw * 0.5, bar_bot + 10.0), Align2::CENTER_CENTER, "DETECT", FontId::monospace(8.0), tokens.text_weak);
    mp.text(Pos2::new(x_gr + bw * 0.5, bar_bot + 10.0), Align2::CENTER_CENTER, "GR", FontId::monospace(8.0), tokens.text_weak);

    // THR solid mint line on DETECT; RANGE dashed orange line on GR
    let ty = db_y(thr, bar_top, bar_bot);
    mp.line_segment([Pos2::new(x_det, ty), Pos2::new(x_det + bw, ty)], Stroke::new(1.5_f32, tokens.accent_mint));
    mp.text(Pos2::new(x_gr + bw + 5.0, ty), Align2::LEFT_CENTER, "THR", FontId::monospace(8.0), tokens.accent_mint);

    let ry = db_y(-range, bar_top, bar_bot);
    mp.extend(egui::Shape::dashed_line(&[Pos2::new(x_gr, ry), Pos2::new(x_gr + bw, ry)], Stroke::new(1.2_f32, ORANGE), 3.0, 2.0));
    mp.text(Pos2::new(x_gr + bw + 5.0, ry), Align2::LEFT_CENTER, "RANGE", FontId::monospace(8.0), ORANGE);

    // 3. Status + interactive LISTEN / DELTA buttons
    ui.vertical_centered(|ui| {
        ui.horizontal(|ui| {
            let total_w = 54.0;
            ui.add_space(((ui.available_width() - total_w) * 0.5).max(0.0));
            let (dot_r, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
            ui.painter().circle_filled(dot_r.center(), 3.0, if active { tokens.accent_mint } else { ORANGE.linear_multiply(0.5) });
            ui.label(
                RichText::new(if active { "ACTIVE" } else { "QUIET" })
                    .monospace()
                    .size(9.0)
                    .color(if active { tokens.accent_mint } else { tokens.text_weak }),
            );
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let btn_w = 58.0;
            let row_w = btn_w * 2.0 + 6.0;
            ui.add_space(((ui.available_width() - row_w) * 0.5).max(0.0));
            ui.spacing_mut().item_spacing.x = 6.0;
            let is_listen = state.audition_mode == 1;
            if studio_pill_btn(ui, "LISTEN", is_listen, btn_w, 22.0, tokens.accent_mint, tokens).clicked() {
                state.audition_mode = if is_listen { 0 } else { 1 };
                *audition_update = Some((node.id, state.audition_mode));
            }
            let is_delta = state.audition_mode == 2;
            if studio_pill_btn(ui, "DELTA", is_delta, btn_w, 22.0, ORANGE, tokens).clicked() {
                state.audition_mode = if is_delta { 0 } else { 2 };
                *audition_update = Some((node.id, state.audition_mode));
            }
        });
    });
}

fn about_panel(p: &Painter, r: Rect, text: &str, tokens: ThemeTokens) {
    p.text(Pos2::new(r.left() + 6.0, r.top() + 8.0), Align2::LEFT_TOP, "ABOUT THIS NODE", FontId::monospace(9.0), tokens.text_weak);
    let galley = p.layout(text.to_string(), FontId::proportional(11.0), tokens.text_weak, (r.width() - 12.0).max(40.0));
    p.galley(Pos2::new(r.left() + 6.0, r.top() + 26.0), galley, Color32::PLACEHOLDER);
}

// ---------------------------------------------------------------- formatting

fn disp_label(l: &str) -> String {
    let mut s = l;
    for suf in [" dB", " ms", " Hz", " %", " x", " semitones"] {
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
    } else if l.ends_with(" dB") {
        format!("{:.1} dB", v)
    } else if l.ends_with(" ms") {
        if v < 10.0 {
            format!("{:.1} ms", v)
        } else {
            format!("{:.0} ms", v)
        }
    } else if l.ends_with(" Hz") {
        if v < 100.0 {
            format!("{:.1} Hz", v)
        } else {
            format!("{:.0} Hz", v)
        }
    } else if l.ends_with(" %") {
        format!("{:.2} %", v)
    } else if l.ends_with(" x") {
        format!("{:.2} x", v)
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
    painter.text(rect.center(), Align2::CENTER_CENTER, tr.dsp_add_node_btn, FontId::monospace(10.5), col);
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
            let avail_w = ui.available_width();
            let cols = if avail_w >= 340.0 { 2 } else { 1 };
            let card_w = ((avail_w - gap * (cols as f32 - 1.0) - 6.0) / cols as f32).max(140.0);
            let mut i = 0;
            while i < found.len() {
                let category = found[i].category();
                ui.add_space(6.0);
                ui.label(RichText::new(category).monospace().size(10.0).strong().color(tokens.text_weak));
                ui.add_space(2.0);
                while i < found.len() && found[i].category() == category {
                    let pair: Vec<NodeKind> = found[i..]
                        .iter()
                        .take(cols)
                        .copied()
                        .take_while(|k| k.category() == category)
                        .collect();
                    i += pair.len();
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
                                state.selected = Some(node.id);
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
