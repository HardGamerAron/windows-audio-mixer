//! Reusable UI widgets and layout helpers for the windows-audio-mixer studio interface.
use crate::dsp::eq_response_db;
use crate::i18n::Strings;
use crate::model::{db_to_norm, gain_to_db, norm_to_db, EqBand, FilterKind, Skin};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub struct ThemeTokens {
    pub dark: bool,
    pub is_glass: bool,
    pub bg_window: Color32,
    pub bg_topbar: Color32,
    pub bg_strip: Color32,
    pub bg_inset: Color32,
    pub bg_card: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub specular_top: Color32,
    pub glass_sheen: Color32,
    pub text_strong: Color32,
    pub text_mid: Color32,
    pub text_weak: Color32,
    pub knob_fill: Color32,
    pub knob_border: Color32,
    pub accent_mint: Color32,
    pub accent_secondary: Color32,
    pub accent_purple: Color32,
    pub ambient_a: [u8; 3],
    pub ambient_b: [u8; 3],
    pub ambient_c: [u8; 3],
}

impl ThemeTokens {
    pub fn from_skin(skin: Skin, glass_opacity: f32) -> Self {
        let frost = glass_opacity.clamp(0.55, 1.0);
        let glass_alpha = |base: f32| -> u8 { (base * frost).round().clamp(110.0, 255.0) as u8 };

        match skin {
            Skin::StudioGlass => Self {
                dark: true,
                is_glass: true,
                bg_window: Color32::from_rgb(0x07, 0x0a, 0x0f),
                bg_topbar: Color32::from_rgba_unmultiplied(15, 20, 28, glass_alpha(228.0)),
                bg_strip: Color32::from_rgba_unmultiplied(19, 24, 33, glass_alpha(210.0)),
                bg_inset: Color32::from_rgba_unmultiplied(10, 13, 18, glass_alpha(225.0)),
                bg_card: Color32::from_rgba_unmultiplied(18, 23, 31, glass_alpha(212.0)),
                border: Color32::from_rgba_unmultiplied(180, 200, 230, 42),
                border_soft: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                glass_sheen: Color32::from_rgba_premultiplied(9, 9, 9, 9),
                text_strong: Color32::from_rgb(0xf4, 0xf7, 0xfb),
                text_mid: Color32::from_rgb(0xc8, 0xd0, 0xdc),
                text_weak: Color32::from_rgb(0x82, 0x8d, 0x9f),
                knob_fill: Color32::from_rgb(0xfb, 0xfd, 0xff),
                knob_border: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                accent_mint: Color32::from_rgb(0x2e, 0xe6, 0xa6),
                accent_secondary: Color32::from_rgb(0x22, 0xd3, 0xee),
                accent_purple: Color32::from_rgb(0x8b, 0x5c, 0xf6),
                ambient_a: [0x2e, 0xe6, 0xa6],
                ambient_b: [0x22, 0xd3, 0xee],
                ambient_c: [0x8b, 0x5c, 0xf6],
            },
            Skin::Obsidian => Self {
                dark: true,
                is_glass: false,
                bg_window: Color32::from_rgb(0x06, 0x08, 0x0a),
                bg_topbar: Color32::from_rgb(0x0c, 0x0f, 0x13),
                bg_strip: Color32::from_rgb(0x11, 0x13, 0x17),
                bg_inset: Color32::from_rgb(0x0a, 0x0c, 0x0f),
                bg_card: Color32::from_rgb(0x10, 0x13, 0x18),
                border: Color32::from_rgb(0x25, 0x2a, 0x33),
                border_soft: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                specular_top: Color32::TRANSPARENT,
                glass_sheen: Color32::TRANSPARENT,
                text_strong: Color32::from_rgb(0xf4, 0xf6, 0xfa),
                text_mid: Color32::from_rgb(0xc6, 0xcc, 0xd6),
                text_weak: Color32::from_rgb(0x7c, 0x85, 0x94),
                knob_fill: Color32::from_rgb(0xfb, 0xfc, 0xfe),
                knob_border: Color32::from_rgba_unmultiplied(0, 0, 0, 110),
                accent_mint: Color32::from_rgb(0x2e, 0xe6, 0xa6),
                accent_secondary: Color32::from_rgb(0x22, 0xd3, 0xee),
                accent_purple: Color32::from_rgb(0x8b, 0x5c, 0xf6),
                ambient_a: [0x2e, 0xe6, 0xa6],
                ambient_b: [0x22, 0xd3, 0xee],
                ambient_c: [0x60, 0xa5, 0xfa],
            },
            Skin::AuroraGlass => Self {
                dark: true,
                is_glass: true,
                bg_window: Color32::from_rgb(0x05, 0x0e, 0x13),
                bg_topbar: Color32::from_rgba_unmultiplied(10, 26, 33, glass_alpha(224.0)),
                bg_strip: Color32::from_rgba_unmultiplied(13, 30, 38, glass_alpha(205.0)),
                bg_inset: Color32::from_rgba_unmultiplied(7, 17, 22, glass_alpha(222.0)),
                bg_card: Color32::from_rgba_unmultiplied(12, 28, 36, glass_alpha(208.0)),
                border: Color32::from_rgba_unmultiplied(100, 210, 225, 48),
                border_soft: Color32::from_rgba_unmultiplied(180, 240, 250, 26),
                specular_top: Color32::from_rgba_unmultiplied(210, 250, 255, 48),
                glass_sheen: Color32::from_rgba_premultiplied(5, 10, 11, 11),
                text_strong: Color32::from_rgb(0xf0, 0xfb, 0xfd),
                text_mid: Color32::from_rgb(0xb8, 0xd9, 0xdf),
                text_weak: Color32::from_rgb(0x6e, 0x97, 0xa3),
                knob_fill: Color32::from_rgb(0xf2, 0xfe, 0xff),
                knob_border: Color32::from_rgba_unmultiplied(0, 12, 18, 120),
                accent_mint: Color32::from_rgb(0x34, 0xd3, 0x99),
                accent_secondary: Color32::from_rgb(0x38, 0xbd, 0xf8),
                accent_purple: Color32::from_rgb(0x8b, 0x5c, 0xf6),
                ambient_a: [0x10, 0xb9, 0x81],
                ambient_b: [0x0e, 0xa5, 0xe9],
                ambient_c: [0x14, 0xb8, 0xa6],
            },
            Skin::MidnightViolet => Self {
                dark: true,
                is_glass: true,
                bg_window: Color32::from_rgb(0x09, 0x0b, 0x11),
                bg_topbar: Color32::from_rgba_unmultiplied(15, 18, 28, glass_alpha(230.0)),
                bg_strip: Color32::from_rgba_unmultiplied(19, 22, 33, glass_alpha(214.0)),
                bg_inset: Color32::from_rgba_unmultiplied(11, 13, 20, glass_alpha(228.0)),
                bg_card: Color32::from_rgba_unmultiplied(18, 21, 32, glass_alpha(218.0)),
                border: Color32::from_rgba_unmultiplied(150, 160, 220, 44),
                border_soft: Color32::from_rgba_unmultiplied(220, 220, 255, 24),
                specular_top: Color32::from_rgba_unmultiplied(220, 220, 255, 42),
                glass_sheen: Color32::from_rgba_premultiplied(8, 8, 14, 10),
                text_strong: Color32::from_rgb(0xf4, 0xf5, 0xfc),
                text_mid: Color32::from_rgb(0xc5, 0xc8, 0xde),
                text_weak: Color32::from_rgb(0x83, 0x87, 0xa8),
                knob_fill: Color32::from_rgb(0xfc, 0xfd, 0xff),
                knob_border: Color32::from_rgba_unmultiplied(12, 10, 25, 120),
                accent_mint: Color32::from_rgb(0x2e, 0xe6, 0xa6),
                accent_secondary: Color32::from_rgb(0xc0, 0x84, 0xfc),
                accent_purple: Color32::from_rgb(0xa8, 0x55, 0xf7),
                ambient_a: [0x8b, 0x5c, 0xf6],
                ambient_b: [0x63, 0x66, 0xf1],
                ambient_c: [0xec, 0x48, 0x99],
            },
            Skin::DaylightGlass => Self {
                dark: false,
                is_glass: true,
                bg_window: Color32::from_rgb(0xee, 0xf2, 0xf6),
                bg_topbar: Color32::from_rgba_unmultiplied(235, 240, 248, glass_alpha(230.0)),
                bg_strip: Color32::from_rgba_unmultiplied(242, 246, 250, glass_alpha(216.0)),
                bg_inset: Color32::from_rgba_unmultiplied(222, 229, 238, glass_alpha(225.0)),
                bg_card: Color32::from_rgba_unmultiplied(246, 249, 252, glass_alpha(220.0)),
                border: Color32::from_rgba_unmultiplied(120, 140, 170, 52),
                border_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
                specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 160),
                glass_sheen: Color32::from_rgba_premultiplied(255, 255, 255, 32),
                text_strong: Color32::from_rgb(0x11, 0x18, 0x27),
                text_mid: Color32::from_rgb(0x37, 0x41, 0x51),
                text_weak: Color32::from_rgb(0x6b, 0x72, 0x80),
                knob_fill: Color32::from_rgb(0xff, 0xff, 0xff),
                knob_border: Color32::from_rgba_unmultiplied(0, 0, 0, 45),
                accent_mint: Color32::from_rgb(0x05, 0x96, 0x69),
                accent_secondary: Color32::from_rgb(0x02, 0x84, 0xc7),
                accent_purple: Color32::from_rgb(0x7c, 0x3a, 0xed),
                ambient_a: [0x10, 0xb9, 0x81],
                ambient_b: [0x3b, 0x82, 0xf6],
                ambient_c: [0x8b, 0x5c, 0xf6],
            },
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
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * (1.0 - t) + b.r() as f32 * t) as u8,
        (a.g() as f32 * (1.0 - t) + b.g() as f32 * t) as u8,
        (a.b() as f32 * (1.0 - t) + b.b() as f32 * t) as u8,
        (a.a() as f32 * (1.0 - t) + b.a() as f32 * t) as u8,
    )
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i + 1 >= max_chars {
                out.push('…');
                break;
            }
            out.push(c);
        }
        out
    }
}

pub fn top_tab_pill(ui: &mut Ui, label: &str, active: bool, tokens: ThemeTokens) -> Response {
    let font = FontId::monospace(10.5);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x;
    let width = (text_w + 24.0).max(74.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    let bg = if active {
        blend(tokens.bg_topbar, tokens.accent_mint, 0.20)
    } else if hovered {
        blend(tokens.bg_topbar, tokens.text_strong, 0.12)
    } else {
        tokens.bg_topbar
    };
    let border = if active {
        tokens.accent_mint
    } else if hovered {
        tokens.text_weak
    } else {
        tokens.border_soft
    };
    let fg = if active {
        tokens.accent_mint
    } else if hovered {
        tokens.text_strong
    } else {
        tokens.text_mid
    };

    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    response
}

pub fn purple_tab_pill(ui: &mut Ui, label: &str, active: bool, height: f32, tokens: ThemeTokens) -> Response {
    let font = FontId::monospace(10.5);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x;
    let width = (text_w + 26.0).max(66.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height.max(24.0)), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    let bg = if active {
        blend(tokens.bg_topbar, tokens.accent_purple, 0.24)
    } else if hovered {
        blend(tokens.bg_topbar, tokens.text_strong, 0.12)
    } else {
        tokens.bg_topbar
    };
    let border = if active {
        tokens.accent_purple
    } else if hovered {
        tokens.text_weak
    } else {
        tokens.border_soft
    };
    let fg = if active || hovered {
        tokens.text_strong
    } else {
        tokens.text_mid
    };

    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    response
}

pub fn status_badge_pill(ui: &mut Ui, label: &str, color: Color32, active: bool, tokens: ThemeTokens) -> Response {
    let font = FontId::monospace(8.5);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), color).size().x;
    let width = (text_w + 16.0).max(40.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let bg = if active {
        blend(tokens.bg_topbar, color, 0.22)
    } else {
        tokens.bg_inset.linear_multiply(0.65)
    };
    let border = if active {
        color.linear_multiply(0.55)
    } else {
        tokens.border_soft
    };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    response
}

pub fn subtle_close_button(ui: &mut Ui, tooltip: &str, tokens: ThemeTokens) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();
    if hovered {
        painter.rect_filled(rect, CornerRadius::same(3), tokens.text_weak.linear_multiply(0.25));
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "×",
        FontId::monospace(11.0),
        if hovered { tokens.text_strong } else { tokens.text_weak },
    );
    response.on_hover_text(tooltip)
}

pub fn fx_patch_button(ui: &mut Ui, active: bool, tokens: ThemeTokens) -> Response {
    let font = FontId::monospace(9.5);
    let text_w = ui.painter().layout_no_wrap("FX".to_string(), font.clone(), Color32::WHITE).size().x;
    let width = (text_w + 18.0).max(34.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click());
    let painter = ui.painter_at(rect);
    let fg = if active {
        tokens.accent_mint
    } else {
        tokens.text_weak
    };
    painter.rect_filled(
        rect,
        CornerRadius::same(4),
        if active {
            blend(tokens.bg_strip, tokens.accent_mint, 0.22)
        } else {
            tokens.bg_strip
        },
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, if active { tokens.accent_mint } else { tokens.border_soft }),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, "FX", font, fg);
    response
}

pub fn app_lasso_button(
    ui: &mut Ui,
    count: usize,
    tokens: ThemeTokens,
) -> Response {
    let active = count > 0;
    let accent = Color32::from_rgb(0x22, 0xd3, 0xee);
    let label = if active {
        format!("{count}")
    } else {
        "APP".to_string()
    };
    let font = FontId::monospace(8.5);
    let w = if active { 22.0_f32 } else { 26.0_f32 };
    let h = 22.0_f32;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if active {
        if response.hovered() {
            blend(accent, Color32::WHITE, 0.16)
        } else {
            accent.linear_multiply(if tokens.dark { 0.24 } else { 0.20 })
        }
    } else if response.hovered() {
        blend(tokens.bg_inset, tokens.text_strong, 0.10)
    } else {
        tokens.bg_inset
    };
    let border = if active {
        accent
    } else if response.hovered() {
        tokens.text_weak
    } else {
        tokens.border
    };
    let fg = if active {
        if tokens.dark {
            Color32::from_rgb(0x67, 0xe8, 0xf9)
        } else {
            Color32::from_rgb(0x0e, 0x74, 0x90)
        }
    } else {
        tokens.text_weak
    };

    painter.rect_filled(rect, CornerRadius::same(6), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, &label, font, fg);
    response
}

pub fn paint_mute_glow(painter: &Painter, rect: Rect, active: bool, color: Color32) {
    if active {
        painter.rect_stroke(
            rect.expand(1.0),
            CornerRadius::same(8),
            Stroke::new(1.5_f32, color),
            StrokeKind::Outside,
        );
    }
}

pub fn paint_glass_backdrop_texture(painter: &Painter, rect: Rect, tokens: ThemeTokens) {
    if tokens.is_glass {
        let accent_rgb = tokens.ambient_a;
        let c = rect.center();
        painter.circle_filled(c, rect.width() * 0.55, rgba(accent_rgb, 12));
    }
}

pub fn paint_glass_sheen(painter: &Painter, rect: Rect, tokens: ThemeTokens) {
    if tokens.is_glass {
        let sheen = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 1.0));
        painter.rect_filled(sheen, CornerRadius::ZERO, tokens.specular_top);
    }
}

pub fn build_glass_backdrop_image(tokens: ThemeTokens) -> egui::ColorImage {
    let w = 256;
    let h = 256;
    let mut pixels = vec![0_u8; w * h * 4];
    let [ar, ag, ab] = tokens.ambient_a;
    let [br, bg, bb] = tokens.ambient_b;
    let [cr, cg, cb] = tokens.ambient_c;

    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let idx = (y * w + x) * 4;
            let d1 = ((fx - 0.25).powi(2) + (fy - 0.3).powi(2)).sqrt();
            let d2 = ((fx - 0.75).powi(2) + (fy - 0.65).powi(2)).sqrt();
            let d3 = ((fx - 0.5).powi(2) + (fy - 0.85).powi(2)).sqrt();

            let w1 = (1.0 - d1 * 1.4).max(0.0).powi(2);
            let w2 = (1.0 - d2 * 1.3).max(0.0).powi(2);
            let w3 = (1.0 - d3 * 1.5).max(0.0).powi(2);

            let r = (ar as f32 * w1 + br as f32 * w2 + cr as f32 * w3) * 0.75;
            let g = (ag as f32 * w1 + bg as f32 * w2 + cg as f32 * w3) * 0.75;
            let b = (ab as f32 * w1 + bb as f32 * w2 + cb as f32 * w3) * 0.75;

            pixels[idx] = r.min(255.0) as u8;
            pixels[idx + 1] = g.min(255.0) as u8;
            pixels[idx + 2] = b.min(255.0) as u8;
            pixels[idx + 3] = 255;
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([w, h], &pixels)
}

#[allow(clippy::too_many_arguments)]
pub fn studio_fader(
    ui: &mut Ui,
    id_source: &str,
    gain_db: &mut f32,
    peak_linear: f32,
    avail_w: f32,
    height: f32,
    accent: Option<[u8; 3]>,
    show_corner_peak: bool,
    show_peak_hold: bool,
    fader_tip: &str,
    tokens: ThemeTokens,
) -> bool {
    let width = avail_w.max(66.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, height.max(106.0)), Sense::click_and_drag());
    let fader_id = ui.make_persistent_id(id_source);

    let mut changed = false;
    let pad_top = 12.0;
    let pad_bottom = 24.0;
    let track_top = rect.top() + pad_top;
    let track_bottom = (rect.bottom() - pad_bottom).max(track_top + 24.0);
    let track_h = (track_bottom - track_top).max(20.0);

    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let norm = 1.0 - ((pos.y - track_top) / track_h).clamp(0.0, 1.0);
            *gain_db = norm_to_db(norm);
            changed = true;
        }
    }

    if response.hovered() {
        let steps = consume_scroll_steps(ui, fader_id.with("scroll_acc"));
        if steps != 0 {
            let next = (*gain_db + (steps as f32) * 0.5).clamp(-60.0, 12.0);
            *gain_db = (next * 10.0).round() / 10.0;
            changed = true;
        }
    }

    if response.double_clicked() {
        *gain_db = 0.0;
        changed = true;
    }

    let painter = ui.painter_at(rect);
    let track_offset = if width < 110.0 {
        11.0
    } else if width < 150.0 {
        8.0
    } else {
        4.0
    };
    let track_x = (rect.center().x + track_offset).round();
    let track_w = 4.0_f32;
    let track_rect = Rect::from_min_max(
        Pos2::new(track_x - track_w * 0.5, track_top),
        Pos2::new(track_x + track_w * 0.5, track_bottom),
    );

    // ---- Studio dB scale tick lines & labels next to every fader track ----
    let major_ticks: &[f32] = if track_h >= 240.0 {
        &[12.0, 6.0, 0.0, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0, -60.0]
    } else if track_h >= 150.0 {
        &[12.0, 6.0, 0.0, -6.0, -12.0, -24.0, -48.0, -60.0]
    } else {
        &[12.0, 0.0, -12.0, -24.0, -60.0]
    };
    let minor_ticks: &[f32] = &[9.0, 3.0, -3.0, -9.0, -15.0, -21.0, -30.0, -42.0, -54.0];

    let label_font = FontId::monospace(if width < 92.0 { 7.6 } else { 8.4 });
    let tick_base = if tokens.dark {
        tokens.text_weak.linear_multiply(0.42)
    } else {
        tokens.text_weak.linear_multiply(0.55)
    };
    let accent_c = accent.map(rgb).unwrap_or(tokens.accent_mint);

    if track_h >= 190.0 {
        for &db in minor_ticks {
            let y = track_bottom - db_to_norm(db) * track_h;
            painter.line_segment(
                [
                    Pos2::new(track_rect.left() - 7.5, y),
                    Pos2::new(track_rect.left() - 3.0, y),
                ],
                Stroke::new(0.8_f32, tick_base.linear_multiply(0.65)),
            );
            painter.line_segment(
                [
                    Pos2::new(track_rect.right() + 3.0, y),
                    Pos2::new(track_rect.right() + 6.5, y),
                ],
                Stroke::new(0.8_f32, tick_base.linear_multiply(0.45)),
            );
        }
    }

    let mut last_label_y: Option<f32> = None;
    for &db in major_ticks {
        let y = track_bottom - db_to_norm(db) * track_h;
        let is_unity = db.abs() < 0.01;
        let is_hot = db >= 6.0;
        let tick_col = if is_unity {
            accent_c.linear_multiply(0.88)
        } else if db >= 11.5 {
            Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, 180)
        } else if is_hot {
            Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 175)
        } else {
            tick_base
        };
        let label_col = if is_unity {
            if tokens.dark {
                tokens.text_strong
            } else {
                blend(accent_c, tokens.text_strong, 0.5)
            }
        } else if db >= 11.5 {
            Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, 210)
        } else if is_hot {
            Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 200)
        } else {
            tokens.text_weak.linear_multiply(0.9)
        };
        let left_len = if is_unity { 12.5 } else { 9.5 };
        let right_len = if is_unity { 11.0 } else { 7.5 };
        let stroke_w = if is_unity { 1.3_f32 } else { 1.0_f32 };

        painter.line_segment(
            [
                Pos2::new(track_rect.left() - left_len - 2.0, y),
                Pos2::new(track_rect.left() - 2.5, y),
            ],
            Stroke::new(stroke_w, tick_col),
        );
        painter.line_segment(
            [
                Pos2::new(track_rect.right() + 2.5, y),
                Pos2::new(track_rect.right() + right_len + 2.0, y),
            ],
            Stroke::new(
                if is_unity { 1.2_f32 } else { 0.85_f32 },
                if is_unity { tick_col } else { tick_col.linear_multiply(0.75) },
            ),
        );

        let too_close = last_label_y.is_some_and(|ly| (y - ly).abs() < 11.0);
        if !too_close {
            let lbl = if db >= 11.5 {
                "+12".to_string()
            } else if db >= 5.5 {
                "+6".to_string()
            } else if is_unity {
                "0".to_string()
            } else if db <= -59.5 {
                "-∞".to_string()
            } else {
                format!("{db:.0}")
            };
            painter.text(
                Pos2::new(track_rect.left() - left_len - 5.0, y),
                Align2::RIGHT_CENTER,
                lbl,
                label_font.clone(),
                label_col,
            );
            last_label_y = Some(y);
        }
    }

    let track_bg = match accent {
        Some(a) => rgba(a, if tokens.dark { 72 } else { 155 }),
        None => {
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 42)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 48)
            }
        }
    };
    painter.rect_filled(track_rect, CornerRadius::same(2), track_bg);

    let peak_db = gain_to_db(peak_linear);
    if peak_linear > 0.0004 {
        let peak_norm = db_to_norm(peak_db);
        let fill_top = track_bottom - peak_norm * track_h;
        let fill_color = if peak_db >= -1.0 {
            Color32::from_rgb(0xef, 0x44, 0x44)
        } else if peak_db >= -6.0 {
            Color32::from_rgb(0xf5, 0x9e, 0x0b)
        } else {
            accent_c
        };
        let fill_rect = Rect::from_min_max(
            Pos2::new(track_rect.left(), fill_top),
            Pos2::new(track_rect.right(), track_bottom),
        );
        painter.rect_filled(fill_rect, CornerRadius::same(2), fill_color);
    }

    if show_peak_hold {
        let now_sec = ui.input(|i| i.time);
        let hold_id = fader_id.with("peak_hold");
        let (mut hold_db, mut hold_ts) = ui
            .data(|d| d.get_temp::<(f32, f64)>(hold_id))
            .unwrap_or((-60.0, now_sec));
        let cur_db = if peak_linear > 0.0004 { peak_db } else { -60.0 };
        if cur_db >= hold_db {
            hold_db = cur_db;
            hold_ts = now_sec;
        } else {
            let age = (now_sec - hold_ts).max(0.0) as f32;
            if age > 0.85 {
                hold_db = (hold_db - (age - 0.85) * 18.0).max(cur_db).max(-60.0);
                hold_ts = now_sec - 0.85;
            }
        }
        ui.data_mut(|d| d.insert_temp(hold_id, (hold_db, hold_ts)));

        if hold_db > -55.0 {
            let hold_norm = db_to_norm(hold_db);
            let hy = track_bottom - hold_norm * track_h;
            painter.line_segment(
                [
                    Pos2::new(track_rect.left() - 3.5, hy),
                    Pos2::new(track_rect.right() + 3.5, hy),
                ],
                Stroke::new(1.5_f32, tokens.text_strong),
            );
        }
    }

    if show_corner_peak {
        let peak_txt = if peak_linear > 0.0004 {
            format!("{peak_db:.1}")
        } else {
            "-∞".to_string()
        };
        let peak_col = if peak_db >= -1.0 {
            Color32::from_rgb(0xef, 0x44, 0x44)
        } else {
            tokens.text_weak
        };
        painter.text(
            Pos2::new(rect.right() - 2.0, rect.top() + 1.0),
            Align2::RIGHT_TOP,
            peak_txt,
            FontId::monospace(9.0),
            peak_col,
        );
    }

    // Tactile machined studio fader cap with center index groove
    let norm = db_to_norm(*gain_db);
    let knob_y = track_bottom - norm * track_h;
    let knob_w = if width < 92.0 { 13.0 } else { 15.0 };
    let knob_rect = Rect::from_center_size(Pos2::new(track_x, knob_y), Vec2::new(knob_w, 20.0));
    painter.rect_filled(knob_rect, CornerRadius::same(4), tokens.knob_fill);
    painter.rect_stroke(
        knob_rect,
        CornerRadius::same(4),
        Stroke::new(
            1.0_f32,
            if response.hovered() || response.dragged() {
                accent_c
            } else {
                tokens.knob_border
            },
        ),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(knob_rect.left() + 2.5, knob_y),
            Pos2::new(knob_rect.right() - 2.5, knob_y),
        ],
        Stroke::new(
            1.3_f32,
            if tokens.dark {
                Color32::from_rgb(0x18, 0x1e, 0x29)
            } else {
                Color32::from_rgb(0x33, 0x41, 0x55)
            },
        ),
    );

    // Compact current dB readout below the track
    let gain_txt = if *gain_db <= -59.5 {
        "-∞ dB".to_string()
    } else if gain_db.abs() < 0.05 {
        "0.0 dB".to_string()
    } else {
        format!("{:+.1} dB", *gain_db)
    };
    let gain_col = if response.hovered() || response.dragged() {
        accent_c
    } else if gain_db.abs() < 0.05 {
        tokens.text_strong
    } else {
        tokens.text_mid
    };
    painter.text(
        Pos2::new(rect.center().x, rect.bottom() - 4.0),
        Align2::CENTER_BOTTOM,
        gain_txt,
        FontId::monospace(8.8),
        gain_col,
    );

    response.on_hover_text(format!("{:+.1} dB ({fader_tip})", *gain_db));
    changed
}

pub fn consume_scroll_steps(ui: &mut Ui, acc_id: egui::Id) -> i32 {
    let mut discrete_steps = 0i32;
    let mut point_dy = 0.0_f32;
    let mut saw_vertical = false;

    ui.input(|i| {
        for ev in &i.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = ev {
                if delta.y.abs() > 0.001 {
                    saw_vertical = true;
                    match unit {
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                            discrete_steps += if delta.y > 0.0 { 1 } else { -1 };
                        }
                        egui::MouseWheelUnit::Point => {
                            point_dy += delta.y;
                        }
                    }
                }
            }
        }
    });

    if !saw_vertical {
        let raw_y = ui.input(|i| i.raw_scroll_delta.y);
        if raw_y.abs() > 0.1 {
            saw_vertical = true;
            discrete_steps += if raw_y > 0.0 { 1 } else { -1 };
        }
    }

    if point_dy.abs() > 0.001 {
        let mut acc: f32 = ui.data_mut(|d| d.get_temp(acc_id).unwrap_or(0.0));
        acc += point_dy;
        const STEP_PTS: f32 = 24.0;
        while acc >= STEP_PTS {
            discrete_steps += 1;
            acc -= STEP_PTS;
        }
        while acc <= -STEP_PTS {
            discrete_steps -= 1;
            acc += STEP_PTS;
        }
        ui.data_mut(|d| d.insert_temp(acc_id, acc));
    }

    if saw_vertical {
        ui.input_mut(|i| {
            i.smooth_scroll_delta.y = 0.0;
            i.raw_scroll_delta.y = 0.0;
        });
    }

    discrete_steps
}

pub fn send_pill_button(
    ui: &mut Ui,
    label: &str,
    active: bool,
    color_rgb: [u8; 3],
    tokens: ThemeTokens,
) -> Response {
    let h = 20.0;
    let w = ui.available_width().max(40.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if active {
        rgba(color_rgb, if tokens.dark { 55 } else { 190 })
    } else if response.hovered() {
        if tokens.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 12)
        }
    } else {
        tokens.bg_inset
    };

    let border = if active {
        rgba(color_rgb, 210)
    } else {
        tokens.border_soft
    };

    let fg = if active {
        Color32::WHITE
    } else if response.hovered() {
        tokens.text_strong
    } else {
        tokens.text_weak
    };

    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::monospace(8.5), fg);
    response
}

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
    let font = FontId::monospace(9.5);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), active_fg).size().x;
    let final_w = width.max(text_w + 16.0).max(24.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(final_w, height), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if active {
        if response.hovered() {
            blend(active_bg, Color32::WHITE, 0.12)
        } else {
            active_bg
        }
    } else if response.hovered() {
        blend(tokens.bg_inset, tokens.text_strong, 0.10)
    } else {
        tokens.bg_inset
    };
    let border = if active { active_bg } else { tokens.border };
    let fg = if active { active_fg } else { tokens.text_weak };

    let rad = (height * 0.5) as u8;
    painter.rect_filled(rect, CornerRadius::same(rad), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(rad),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        fg,
    );
    response
}

pub fn bottom_dsp_pill(ui: &mut Ui, count: usize, tokens: ThemeTokens) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    let bg = if hovered {
        blend(tokens.bg_inset, tokens.accent_mint, 0.16)
    } else {
        tokens.bg_inset
    };
    let border = if hovered { tokens.accent_mint } else { tokens.border_soft };
    let fg = if hovered { tokens.accent_mint } else { tokens.text_weak };

    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        if count > 0 { format!("DSP {count}") } else { "DSP".to_string() },
        FontId::proportional(9.5),
        fg,
    );

    response
}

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
                .size(10.0)
                .strong()
                .color(tokens.text_weak),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let plus = stepper_btn(ui, "+", can_add, tokens);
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
            let minus = stepper_btn(ui, "−", can_remove, tokens);
            if minus.clicked() {
                remove_clicked = true;
            }
        });
    });

    (remove_clicked, add_clicked)
}

fn stepper_btn(ui: &mut Ui, glyph: &str, enabled: bool, tokens: ThemeTokens) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(19.0, 19.0), sense);
    let painter = ui.painter_at(rect);

    let bg = if enabled && response.hovered() {
        blend(tokens.bg_strip, tokens.text_strong, 0.14)
    } else {
        tokens.bg_strip
    };
    let border = if enabled && response.hovered() {
        tokens.text_weak
    } else {
        tokens.border
    };
    let fg = if enabled {
        tokens.text_mid
    } else {
        tokens.text_weak.linear_multiply(0.4)
    };

    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(11.5),
        fg,
    );
    response
}

/// Interactive Parametric EQ graph + studio vertical band strip cards that wrap dynamically.
pub fn eq_editor_ui(
    ui: &mut Ui,
    bands: &mut Vec<EqBand>,
    enabled: &mut bool,
    sample_rate: f32,
    tr: &Strings,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        if ui.checkbox(enabled, tr.eq_active).changed() {
            changed = true;
        }
        if ui.button(tr.eq_reset_flat).clicked() {
            for b in bands.iter_mut() {
                b.gain_db = 0.0;
                b.q = 0.7;
                b.enabled = true;
            }
            changed = true;
        }
        ui.weak(tr.eq_hint);
    });

    ui.add_space(6.0);

    let plot_w = ui.available_width().clamp(180.0, 960.0);
    let plot_h = (ui.available_height() * 0.42).clamp(112.0, 200.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(plot_w, plot_h), Sense::drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(4), tokens.bg_inset);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, tokens.border_soft),
        StrokeKind::Inside,
    );

    let min_freq = 20.0_f32;
    let max_freq = 20_000.0_f32;
    let plot_left = rect.left() + 30.0;
    let plot_right = rect.right() - 10.0;
    let plot_top = rect.top() + 12.0;
    let plot_bottom = rect.bottom() - 20.0;

    let freq_to_x = |f: f32| -> f32 {
        let t = (f.clamp(min_freq, max_freq) / min_freq).ln() / (max_freq / min_freq).ln();
        plot_left + t * (plot_right - plot_left)
    };
    let x_to_freq = |x: f32| -> f32 {
        let t = ((x - plot_left) / (plot_right - plot_left).max(1.0)).clamp(0.0, 1.0);
        min_freq * (max_freq / min_freq).powf(t)
    };
    let db_to_y = |db: f32| -> f32 {
        let t = 1.0 - ((db.clamp(-14.0, 14.0) + 14.0) / 28.0);
        plot_top + t * (plot_bottom - plot_top)
    };
    let y_to_db = |y: f32| -> f32 {
        let t = ((y - plot_top) / (plot_bottom - plot_top).max(1.0)).clamp(0.0, 1.0);
        (14.0 - t * 28.0).clamp(-12.0, 12.0)
    };

    let grid_col = tokens.border_soft.linear_multiply(0.75);
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = db_to_y(db);
        painter.line_segment(
            [Pos2::new(plot_left, y), Pos2::new(plot_right, y)],
            Stroke::new(
                if db == 0.0 { 1.1_f32 } else { 0.7_f32 },
                if db == 0.0 { tokens.border } else { grid_col },
            ),
        );
        let lbl = if db == 0.0 {
            "0".to_string()
        } else {
            format!("{db:+.0}")
        };
        painter.text(
            Pos2::new(rect.left() + 24.0, y),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::monospace(8.0),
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
            [Pos2::new(x, plot_top), Pos2::new(x, plot_bottom)],
            Stroke::new(0.7_f32, grid_col),
        );
        painter.text(
            Pos2::new(x, rect.bottom() - 8.0),
            Align2::CENTER_CENTER,
            lbl,
            FontId::monospace(8.0),
            tokens.text_weak,
        );
    }

    let steps = 112;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let f = min_freq * (max_freq / min_freq).powf(t);
        let db = if *enabled {
            eq_response_db(bands, f, sample_rate)
        } else {
            0.0
        };
        pts.push(Pos2::new(freq_to_x(f), db_to_y(db).clamp(plot_top, plot_bottom)));
    }
    let curve_col = if *enabled {
        tokens.accent_mint
    } else {
        tokens.text_weak
    };

    if *enabled && pts.len() >= 2 {
        let y0 = db_to_y(0.0);
        let top_fill = curve_col.linear_multiply(0.18);
        let bot_fill = curve_col.linear_multiply(0.01);
        let mut mesh = egui::Mesh::default();
        for w in pts.windows(2) {
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(w[0], top_fill);
            mesh.colored_vertex(w[1], top_fill);
            mesh.colored_vertex(Pos2::new(w[0].x, y0), bot_fill);
            mesh.colored_vertex(Pos2::new(w[1].x, y0), bot_fill);
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 3, base + 2);
        }
        painter.add(egui::Shape::mesh(mesh));
        painter.add(egui::Shape::line(
            pts.clone(),
            Stroke::new(5.0_f32, curve_col.linear_multiply(0.16)),
        ));
    }

    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, curve_col)));

    let drag_id = ui.make_persistent_id("eq_drag_band");
    let mut active_drag: Option<usize> = ui.data_mut(|d| d.get_temp(drag_id));

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            let mut best = None;
            let mut best_d = 24.0_f32;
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
        let steps = consume_scroll_steps(ui, drag_id.with("q_scroll"));
        if steps != 0 {
            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                if let Some((idx, _)) = bands
                    .iter()
                    .enumerate()
                    .map(|(i, b)| {
                        (
                            i,
                            Pos2::new(freq_to_x(b.freq_hz), db_to_y(b.gain_db)).distance(pos),
                        )
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                {
                    if let Some(b) = bands.get_mut(idx) {
                        b.q = (b.q + (steps as f32) * 0.5).clamp(0.15, 12.0);
                        changed = true;
                    }
                }
            }
        }
    }

    let band_colors: [Color32; 6] = [
        Color32::from_rgb(0xc0, 0x84, 0xfc),
        Color32::from_rgb(0xf4, 0x72, 0xb6),
        Color32::from_rgb(0x22, 0xd3, 0xee),
        Color32::from_rgb(0x2e, 0xe6, 0xa6),
        Color32::from_rgb(0xf5, 0x9e, 0x0b),
        Color32::from_rgb(0x60, 0xa5, 0xfa),
    ];
    for (idx, b) in bands.iter().enumerate() {
        let p = Pos2::new(freq_to_x(b.freq_hz), db_to_y(b.gain_db));
        let col = if b.enabled && *enabled {
            band_colors[idx % band_colors.len()]
        } else {
            tokens.text_weak
        };
        painter.circle_filled(p, 10.0, col.linear_multiply(0.26));
        painter.circle_filled(p, 5.5, col);
        painter.circle_stroke(p, 5.5, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 130)));
    }

    ui.add_space(10.0);

    let show_add = bands.len() < 12;
    let total_cards = bands.len() + usize::from(show_add);
    let cards_avail_w = (plot_w - 4.0).max(160.0);
    let gap = 8.0;
    let cols = ((cards_avail_w + gap) / (132.0 + gap)).floor().max(1.0) as usize;
    let cols = cols.min(total_cards.max(1)).min(6);
    let card_outer_w = ((cards_avail_w - gap * (cols as f32 - 1.0)) / cols as f32).clamp(112.0, 168.0);
    let card_h = 256.0_f32;
    let mut remove_idx: Option<usize> = None;
    let mut add_band_clicked = false;
    let can_remove = bands.len() > 1;

    egui::ScrollArea::vertical()
        .id_salt("eq_cards_scroll")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let mut slot = 0usize;
            while slot < total_cards {
                let row_end = (slot + cols).min(total_cards);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for card_idx in slot..row_end {
                        if card_idx < bands.len() {
                            let idx = card_idx;
                            let bcol = band_colors[idx % band_colors.len()];
                            let b = &mut bands[idx];
                            let res = eq_band_strip_card(
                                ui,
                                idx,
                                b,
                                bcol,
                                card_outer_w,
                                card_h,
                                can_remove,
                                tokens,
                            );
                            if res.changed {
                                changed = true;
                            }
                            if res.remove {
                                remove_idx = Some(idx);
                            }
                        } else {
                            let (add_rect, add_resp) =
                                ui.allocate_exact_size(Vec2::new(card_outer_w, card_h), Sense::click());
                            let add_p = ui.painter_at(add_rect);
                            let stroke_col = if add_resp.hovered() {
                                tokens.accent_mint
                            } else {
                                tokens.border_soft
                            };
                            let fill_col = if add_resp.hovered() {
                                blend(tokens.bg_strip, tokens.accent_mint, 0.06)
                            } else {
                                blend(tokens.bg_inset, tokens.bg_strip, 0.35)
                            };
                            add_p.rect_filled(add_rect, CornerRadius::same(4), fill_col);
                            let r = add_rect.shrink(1.0);
                            let outline = [
                                r.left_top(),
                                r.right_top(),
                                r.right_bottom(),
                                r.left_bottom(),
                                r.left_top(),
                            ];
                            add_p.extend(egui::Shape::dashed_line(
                                &outline,
                                Stroke::new(1.0_f32, stroke_col),
                                4.0,
                                3.0,
                            ));
                            add_p.text(
                                add_rect.center(),
                                Align2::CENTER_CENTER,
                                "+ ADD BAND",
                                FontId::monospace(10.0),
                                if add_resp.hovered() {
                                    tokens.accent_mint
                                } else {
                                    tokens.text_weak
                                },
                            );
                            if add_resp.clicked() {
                                add_band_clicked = true;
                            }
                        }
                    }
                });
                ui.add_space(gap);
                slot = row_end;
            }
        });

    if let Some(i) = remove_idx {
        if bands.len() > 1 {
            bands.remove(i);
            changed = true;
        }
    }
    if add_band_clicked && bands.len() < 12 {
        let presets = [250.0, 1000.0, 2800.0, 8000.0, 160.0, 4200.0, 12000.0];
        let freq_hz = presets
            .iter()
            .copied()
            .find(|&f| bands.iter().all(|b| (b.freq_hz / f).ln().abs() > 0.35))
            .unwrap_or_else(|| (120.0 * 1.6_f32.powi(bands.len() as i32)).clamp(40.0, 14000.0));
        bands.push(EqBand {
            enabled: true,
            kind: FilterKind::Peak,
            freq_hz,
            gain_db: 0.0,
            q: 0.707,
        });
        changed = true;
    }

    changed
}

struct EqCardAction {
    changed: bool,
    remove: bool,
}

#[allow(clippy::too_many_arguments)]
fn eq_band_strip_card(
    ui: &mut Ui,
    idx: usize,
    b: &mut EqBand,
    bcol: Color32,
    card_w: f32,
    card_h: f32,
    can_remove: bool,
    tokens: ThemeTokens,
) -> EqCardAction {
    let mut changed = false;
    let mut remove = false;
    let accent = if b.enabled {
        bcol
    } else {
        blend(tokens.bg_strip, tokens.text_weak, 0.4)
    };
    let uses_gain = matches!(
        b.kind,
        FilterKind::Peak | FilterKind::LowShelf | FilterKind::HighShelf
    );

    let (card_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
    let p = ui.painter_at(card_rect);
    p.rect(
        card_rect,
        CornerRadius::same(4),
        tokens.bg_strip,
        Stroke::new(1.0_f32, tokens.border_soft),
        StrokeKind::Inside,
    );
    let left_bar = Rect::from_min_size(card_rect.left_top(), Vec2::new(3.5, card_rect.height()));
    p.rect_filled(left_bar, CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, accent);

    let inner = card_rect.shrink2(Vec2::new(10.0, 8.0)).translate(Vec2::new(1.5, 0.0));
    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let cu = &mut child_ui;
    cu.spacing_mut().item_spacing.y = 5.0;

    cu.horizontal(|ui| {
        let (dot_r, dot_resp) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::click());
        ui.painter().circle_filled(dot_r.center(), 4.5, accent);
        if dot_resp.clicked() {
            b.enabled = !b.enabled;
            changed = true;
        }
        dot_resp.on_hover_text(format!("Band {}", idx + 1));

        let (grip_r, _) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
        let gp = ui.painter_at(grip_r);
        let gc = tokens.text_weak.linear_multiply(0.55);
        for row in 0..3 {
            for col in 0..2 {
                gp.circle_filled(
                    Pos2::new(
                        grip_r.left() + 3.0 + col as f32 * 4.5,
                        grip_r.top() + 3.0 + row as f32 * 4.0,
                    ),
                    1.0,
                    gc,
                );
            }
        }

        if can_remove {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (xr, xresp) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::click());
                ui.painter().text(
                    xr.center(),
                    Align2::CENTER_CENTER,
                    "×",
                    FontId::monospace(10.5),
                    if xresp.hovered() {
                        tokens.text_strong
                    } else {
                        tokens.text_weak
                    },
                );
                if xresp.clicked() {
                    remove = true;
                }
            });
        }
    });

    let col_w = ((inner.width() - 8.0) / 3.0).max(24.0);
    cu.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (lbl, active) in [("FREQ", true), ("GAIN", uses_gain), ("Q", true)] {
            let (r, _) = ui.allocate_exact_size(Vec2::new(col_w, 12.0), Sense::hover());
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                lbl,
                FontId::monospace(8.5),
                if active {
                    tokens.text_weak
                } else {
                    tokens.text_weak.linear_multiply(0.4)
                },
            );
        }
    });

    let slider_h = (card_h - 108.0).clamp(80.0, 148.0);
    cu.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        changed |= eq_vert_slider(
            ui,
            &mut b.freq_hz,
            20.0,
            20_000.0,
            1000.0,
            true,
            true,
            Vec2::new(col_w, slider_h),
            tokens,
        );
        changed |= eq_vert_slider(
            ui,
            &mut b.gain_db,
            -12.0,
            12.0,
            0.0,
            false,
            uses_gain,
            Vec2::new(col_w, slider_h),
            tokens,
        );
        changed |= eq_vert_slider(
            ui,
            &mut b.q,
            0.2,
            10.0,
            0.707,
            true,
            true,
            Vec2::new(col_w, slider_h),
            tokens,
        );
    });

    let freq_str = if b.freq_hz >= 1000.0 {
        format!("{:.1}k", b.freq_hz / 1000.0)
    } else {
        format!("{:.0}Hz", b.freq_hz)
    };
    let gain_str = if !uses_gain {
        "0.0".to_string()
    } else if b.gain_db > 0.05 {
        format!("+{:.1}", b.gain_db)
    } else {
        format!("{:.1}", b.gain_db)
    };
    let q_str = format!("{:.2}", b.q);

    cu.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (txt, active) in [(freq_str, true), (gain_str, uses_gain), (q_str, true)] {
            let (vr, _) = ui.allocate_exact_size(Vec2::new(col_w, 20.0), Sense::hover());
            let vp = ui.painter_at(vr);
            vp.rect(
                vr,
                CornerRadius::same(3),
                tokens.bg_inset,
                Stroke::new(1.0_f32, tokens.border_soft),
                StrokeKind::Inside,
            );
            vp.text(
                vr.center(),
                Align2::CENTER_CENTER,
                txt,
                FontId::monospace(8.5),
                if active {
                    tokens.text_strong
                } else {
                    tokens.text_weak.linear_multiply(0.45)
                },
            );
        }
    });

    let btn_w = inner.width();
    let (btn_rect, btn_resp) = cu.allocate_exact_size(Vec2::new(btn_w, 24.0), Sense::click());
    let btn_bg = if btn_resp.hovered() {
        blend(accent, Color32::WHITE, 0.14)
    } else {
        accent
    };
    let bp = cu.painter_at(btn_rect);
    bp.rect_filled(btn_rect, CornerRadius::same(4), btn_bg);
    bp.text(
        btn_rect.center(),
        Align2::CENTER_CENTER,
        format!("{} v", b.kind.label().to_uppercase()),
        FontId::monospace(8.8),
        Color32::from_rgb(0x0a, 0x0d, 0x11),
    );
    let popup_id = cu.make_persistent_id(("eq_kind_menu", idx));
    if btn_resp.clicked() {
        cu.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        cu,
        popup_id,
        &btn_resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(btn_w.max(112.0));
            for k in FilterKind::ALL {
                if ui
                    .selectable_label(
                        b.kind == k,
                        egui::RichText::new(k.label().to_uppercase())
                            .monospace()
                            .size(9.5),
                    )
                    .clicked()
                {
                    b.kind = k;
                    changed = true;
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        },
    );

    EqCardAction { changed, remove }
}

#[allow(clippy::too_many_arguments)]
fn eq_vert_slider(
    ui: &mut Ui,
    value: &mut f32,
    min: f32,
    max: f32,
    default: f32,
    log: bool,
    active: bool,
    size: Vec2,
    tokens: ThemeTokens,
) -> bool {
    let mut changed = false;
    let sense = if active {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if active {
        resp.on_hover_cursor(egui::CursorIcon::ResizeVertical)
    } else {
        resp
    };
    let p = ui.painter_at(rect);

    let top = rect.top() + 8.0;
    let bot = rect.bottom() - 8.0;
    let tx = rect.center().x - 3.0;
    let track_col = if active {
        tokens.border
    } else {
        tokens.border_soft.linear_multiply(0.55)
    };
    p.line_segment([Pos2::new(tx, top), Pos2::new(tx, bot)], Stroke::new(2.0_f32, track_col));

    for t in [0.16, 0.34, 0.50, 0.66, 0.84] {
        let ty = top + t * (bot - top);
        let len = if (t - 0.50_f32).abs() < 0.02 { 5.0 } else { 3.5 };
        p.line_segment(
            [Pos2::new(tx + 7.0, ty), Pos2::new(tx + 7.0 + len, ty)],
            Stroke::new(1.0_f32, tokens.text_weak.linear_multiply(if active { 0.45 } else { 0.2 })),
        );
    }

    let norm = if log && *value > 0.0 && min > 0.0 {
        ((*value / min).ln() / (max / min).ln()).clamp(0.0, 1.0)
    } else if max > min {
        ((*value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let ty = bot - norm * (bot - top);
    let hot = active && (resp.hovered() || resp.is_pointer_button_down_on());
    let thumb_col = if !active {
        tokens.text_weak.linear_multiply(0.5)
    } else if hot {
        Color32::WHITE
    } else {
        Color32::from_rgb(0xf0, 0xf2, 0xf5)
    };
    p.rect(
        Rect::from_center_size(Pos2::new(tx, ty), Vec2::new(9.0, 16.0)),
        CornerRadius::same(3),
        thumb_col,
        if hot {
            Stroke::new(1.0_f32, tokens.accent_mint)
        } else {
            Stroke::NONE
        },
        StrokeKind::Inside,
    );

    if active {
        if resp.double_clicked() {
            if (*value - default).abs() > 1e-4 {
                *value = default;
                changed = true;
            }
        } else if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let raw = ((bot - pos.y) / (bot - top).max(1.0)).clamp(0.0, 1.0);
                let next = if log && min > 0.0 {
                    min * (max / min).powf(raw)
                } else {
                    min + raw * (max - min)
                };
                let next = if (max - min) <= 30.0 {
                    (next * 100.0).round() / 100.0
                } else {
                    next.round()
                };
                if (next - *value).abs() > 1e-4 {
                    *value = next.clamp(min, max);
                    changed = true;
                }
            }
        }
    }

    changed
}

pub fn section_divider_handle(
    ui: &mut Ui,
    height: f32,
    tooltip: &str,
    tokens: ThemeTokens,
) -> (Option<f32>, bool) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(10.0, height.max(200.0)), Sense::click_and_drag());
    let active = response.hovered() || response.dragged();
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    let painter = ui.painter_at(rect);
    let line_col = if active {
        tokens.accent_mint
    } else {
        tokens.border.linear_multiply(0.45)
    };
    let line_rect = Rect::from_center_size(rect.center(), Vec2::new(1.5, rect.height() - 16.0));
    painter.rect_filled(line_rect, CornerRadius::same(1), line_col);

    let grip_h = if active { 64.0 } else { 36.0 };
    let grip_rect = Rect::from_center_size(rect.center(), Vec2::new(3.5, grip_h));
    let grip_col = if active {
        tokens.accent_mint
    } else {
        tokens.text_weak.linear_multiply(0.28)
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

pub fn strip_resize_edge(
    ui: &mut Ui,
    height: f32,
    tooltip: &str,
    tokens: ThemeTokens,
) -> (Option<f32>, bool) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(6.0, height.max(160.0)), Sense::click_and_drag());
    let active = response.hovered() || response.dragged();
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    let painter = ui.painter_at(rect);
    if active {
        let grip_rect = Rect::from_center_size(rect.center(), Vec2::new(2.0, 64.0));
        painter.rect_filled(grip_rect, CornerRadius::same(1), tokens.accent_mint);
    } else {
        let grip_rect = Rect::from_center_size(rect.center(), Vec2::new(1.5, 24.0));
        painter.rect_filled(
            grip_rect,
            CornerRadius::same(1),
            tokens.border.linear_multiply(0.22),
        );
    }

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

pub fn empty_section_placeholder(ui: &mut Ui, width: f32, height: f32, tokens: ThemeTokens) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width.max(112.0), height.max(200.0)), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        CornerRadius::same(10),
        tokens.bg_strip.linear_multiply(0.35),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, tokens.border_soft),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "—",
        FontId::proportional(14.0),
        tokens.text_weak,
    );
}

pub fn window_control_button(
    ui: &mut Ui,
    kind: WinBtnKind,
    tooltip: &str,
    tokens: ThemeTokens,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 28.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    let is_close = matches!(kind, WinBtnKind::Close);
    let bg = if hovered {
        if is_close {
            Color32::from_rgb(0xe8, 0x11, 0x23)
        } else if tokens.dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 12)
        }
    } else {
        Color32::TRANSPARENT
    };

    if hovered {
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
    }

    let col = if hovered && is_close {
        Color32::WHITE
    } else if hovered {
        tokens.text_strong
    } else {
        tokens.text_mid
    };

    let c = rect.center();
    match kind {
        WinBtnKind::Minimize => {
            painter.line_segment(
                [Pos2::new(c.x - 4.5, c.y), Pos2::new(c.x + 4.5, c.y)],
                Stroke::new(1.2_f32, col),
            );
        }
        WinBtnKind::Maximize => {
            painter.rect_stroke(
                Rect::from_center_size(c, Vec2::new(9.5, 9.5)),
                CornerRadius::same(1),
                Stroke::new(1.2_f32, col),
                StrokeKind::Inside,
            );
        }
        WinBtnKind::Restore => {
            painter.rect_stroke(
                Rect::from_center_size(c + Vec2::new(1.0, -1.0), Vec2::new(8.0, 8.0)),
                CornerRadius::same(1),
                Stroke::new(1.0_f32, col),
                StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_center_size(c + Vec2::new(-1.0, 1.0), Vec2::new(8.0, 8.0)),
                CornerRadius::same(1),
                Stroke::new(1.0_f32, col),
                StrokeKind::Inside,
            );
        }
        WinBtnKind::Close => {
            painter.line_segment(
                [Pos2::new(c.x - 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 4.5)],
                Stroke::new(1.3_f32, col),
            );
            painter.line_segment(
                [Pos2::new(c.x - 4.5, c.y + 4.5), Pos2::new(c.x + 4.5, c.y - 4.5)],
                Stroke::new(1.3_f32, col),
            );
        }
    }

    response.on_hover_text(tooltip)
}

#[derive(Clone, Copy)]
pub enum WinBtnKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

pub fn header_telemetry_button(
    ui: &mut Ui,
    text: &str,
    has_chevron: bool,
    status_dot: Option<Color32>,
    active: bool,
    text_color: Color32,
    tokens: ThemeTokens,
) -> Response {
    let font = FontId::monospace(10.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, text_color);
    let w = galley.size().x + 14.0 + if has_chevron { 10.0 } else { 0.0 } + if status_dot.is_some() { 12.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    if active || hovered {
        painter.rect_filled(
            rect,
            CornerRadius::same(4),
            if active {
                blend(tokens.bg_topbar, tokens.accent_mint, 0.18)
            } else if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 10)
            },
        );
    }

    let mut x = rect.left() + 7.0;
    if let Some(dot_col) = status_dot {
        painter.circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, dot_col);
        x += 10.0;
    }
    painter.galley(Pos2::new(x, rect.center().y - galley.size().y * 0.5), galley.clone(), Color32::PLACEHOLDER);
    x += galley.size().x + 4.0;

    if has_chevron {
        painter.text(
            Pos2::new(x + 2.0, rect.center().y),
            Align2::LEFT_CENTER,
            "⌄",
            FontId::monospace(9.5),
            text_color,
        );
    }

    response
}

pub fn header_sep_dot(ui: &mut Ui, tokens: ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 24.0), Sense::hover());
    ui.painter().circle_filled(
        rect.center(),
        1.5,
        tokens.text_weak.linear_multiply(0.55),
    );
}

pub fn dsp_stats_button(ui: &mut Ui, count: usize, tokens: ThemeTokens) -> Response {
    let label = if count > 0 { format!("DSP {count}") } else { "DSP".to_string() };
    let font = FontId::proportional(9.5);
    let text_w = ui.painter().layout_no_wrap(label.clone(), font.clone(), tokens.text_strong).size().x;
    let width = ui.available_width().max(text_w + 16.0).clamp(52.0, 140.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    let fg = if hovered {
        tokens.text_strong
    } else if count > 0 {
        tokens.accent_secondary
    } else {
        tokens.text_weak
    };
    painter.rect_filled(
        rect,
        CornerRadius::same(4),
        if hovered {
            blend(tokens.bg_strip, tokens.text_strong, 0.12)
        } else if count > 0 {
            blend(tokens.bg_strip, tokens.accent_secondary, 0.14)
        } else {
            tokens.bg_strip
        },
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(
            1.0_f32,
            if hovered {
                tokens.text_weak
            } else if count > 0 {
                tokens.accent_secondary.linear_multiply(0.55)
            } else {
                tokens.border_soft
            },
        ),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        fg,
    );

    response
}

pub fn ios_toggle_switch(ui: &mut Ui, on: &mut bool, tokens: ThemeTokens) -> Response {
    let desired_size = Vec2::new(36.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let painter = ui.painter_at(rect);
    let bg = if *on { tokens.accent_mint } else { tokens.bg_inset };
    painter.rect_filled(rect, CornerRadius::same(10), bg);
    let center_x = if *on { rect.right() - 10.0 } else { rect.left() + 10.0 };
    painter.circle_filled(Pos2::new(center_x, rect.center().y), 7.5, tokens.knob_fill);
    response
}
