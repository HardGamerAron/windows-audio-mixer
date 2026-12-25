//! The DSP window: a channel's node chain and the "Add DSP node" picker.
use crate::i18n::Strings;
use crate::model::InputChannel;
use crate::nodes::{DspNode, NodeKind};
use crate::ui_widgets::{blend, eq_editor_ui, ThemeTokens};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};

#[derive(Default)]
pub struct DspUi {
    pub adding: bool,
    pub search: String,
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
        return DspResponse { changed: picker(ui, state, nodes, next_id, tokens) };
    }

    let mut changed = false;
    let mut remove = None;
    let mut swap = None;
    let count = nodes.len();

    egui::ScrollArea::vertical()
        .id_salt("dsp_chain")
        .auto_shrink([false, true])
        .max_height(ui.available_height() - 46.0)
        .show(ui, |ui| {
            if nodes.is_empty() {
                ui.add_space(14.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No effects on this channel yet.").color(tokens.text_weak));
                });
                ui.add_space(14.0);
            }
            for (i, node) in nodes.iter_mut().enumerate() {
                ui.push_id(node.id, |ui| {
                    egui::Frame::new()
                        .fill(tokens.bg_strip)
                        .stroke(Stroke::new(1.0_f32, tokens.border_soft))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                changed |= ui.checkbox(&mut node.enabled, "").changed();
                                ui.label(RichText::new(node.kind.name()).strong().color(tokens.text_strong))
                                    .on_hover_text(node.kind.description());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(i);
                                    }
                                    if ui.add_enabled(i + 1 < count, egui::Button::new("Down").small()).clicked() {
                                        swap = Some((i, i + 1));
                                    }
                                    if ui.add_enabled(i > 0, egui::Button::new("Up").small()).clicked() {
                                        swap = Some((i, i - 1));
                                    }
                                });
                            });
                            ui.add_enabled_ui(node.enabled, |ui| {
                                changed |= node_controls(ui, node, sidechains, sample_rate, tr, tokens);
                            });
                        });
                });
                ui.add_space(6.0);
            }
        });

    if let Some((a, b)) = swap {
        nodes.swap(a, b);
        changed = true;
    }
    if let Some(i) = remove {
        nodes.remove(i);
        changed = true;
    }

    ui.add_space(6.0);
    if add_node_button(ui, tokens).clicked() {
        state.adding = true;
        state.search.clear();
    }
    DspResponse { changed }
}

fn node_controls(
    ui: &mut Ui,
    node: &mut DspNode,
    sidechains: &[(String, String)],
    sample_rate: f32,
    tr: &Strings,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;
    if node.kind == NodeKind::Eq {
        let mut enabled = node.enabled;
        changed |= eq_editor_ui(ui, &mut node.eq_bands, &mut enabled, sample_rate, tr, tokens);
        node.enabled = enabled;
        return changed;
    }

    if node.kind.needs_sidechain() {
        ui.horizontal(|ui| {
            ui.label("Listen to");
            let shown = sidechains
                .iter()
                .find(|(id, _)| Some(id) == node.sidechain.as_ref())
                .map_or("Pick a channel", |(_, label)| label.as_str());
            egui::ComboBox::from_id_salt("sidechain")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (id, label) in sidechains {
                        changed |= ui
                            .selectable_value(&mut node.sidechain, Some(id.clone()), label)
                            .changed();
                    }
                });
        });
    }

    let specs = node.kind.params();
    node.params.resize_with(specs.len(), Default::default);
    for (value, spec) in node.params.iter_mut().zip(specs) {
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(130.0, 18.0),
                egui::Label::new(RichText::new(spec.label).color(tokens.text_mid)).halign(egui::Align::LEFT),
            );
            if spec.choices.is_empty() {
                let span = spec.max - spec.min;
                let mut slider = egui::Slider::new(value, spec.min..=spec.max)
                    .max_decimals(if span > 40.0 { 0 } else { 1 });
                if spec.label.ends_with("Hz") && span > 500.0 {
                    slider = slider.logarithmic(true);
                }
                changed |= ui.add(slider).changed();
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (i, choice) in spec.choices.iter().enumerate() {
                        if ui.selectable_label(value.round() as usize == i, *choice).clicked() {
                            *value = i as f32;
                            changed = true;
                        }
                    }
                });
            }
        });
    }
    changed
}

fn add_node_button(ui: &mut Ui, tokens: ThemeTokens) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    let painter = ui.painter_at(rect);
    let col = if response.hovered() { tokens.accent_mint } else { tokens.text_weak };
    let r = rect.shrink(1.0);
    let outline = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&outline, Stroke::new(1.0_f32, col), 4.0, 3.0));
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, "+  ADD NODE", FontId::monospace(11.5), col);
    response
}

fn picker(
    ui: &mut Ui,
    state: &mut DspUi,
    nodes: &mut Vec<DspNode>,
    next_id: &mut u64,
    tokens: ThemeTokens,
) -> bool {
    let mut added = false;
    ui.set_min_height(520.0_f32.min(ui.ctx().screen_rect().height() - 150.0));
    ui.horizontal(|ui| {
        ui.label(RichText::new("ADD DSP NODE").monospace().size(11.5).strong().color(tokens.text_strong));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Back").clicked() {
                state.adding = false;
            }
        });
    });
    ui.separator();
    ui.add(
        egui::TextEdit::singleline(&mut state.search)
            .hint_text("Search nodes…  (e.g. reverb, telephone, robot)")
            .font(FontId::monospace(12.0))
            .margin(Margin::symmetric(10, 7))
            .desired_width(f32::INFINITY),
    );
    ui.add_space(6.0);

    let found: Vec<NodeKind> = NodeKind::ALL.iter().copied().filter(|k| k.matches(&state.search)).collect();

    egui::ScrollArea::vertical()
        .id_salt("dsp_picker")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if found.is_empty() {
                ui.label(RichText::new("No node matches that search.").color(tokens.text_weak));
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
                                egui::Align2::LEFT_TOP,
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
