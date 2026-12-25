use crate::dsp::eq_response_db;
use crate::i18n::Strings;
use crate::model::{db_to_norm, gain_to_db, norm_to_db, EqBand, FilterKind, Skin};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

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
                border: Color32::from_rgba_unmultiplied(150, 140, 210, 52),
                border_soft: Color32::from_rgba_unmultiplied(215, 220, 240, 24),
                specular_top: Color32::from_rgba_unmultiplied(230, 232, 250, 38),
                glass_sheen: Color32::from_rgba_premultiplied(8, 8, 12, 10),
                text_strong: Color32::from_rgb(0xf4, 0xf6, 0xfb),
                text_mid: Color32::from_rgb(0xc8, 0xcf, 0xde),
                text_weak: Color32::from_rgb(0x82, 0x8b, 0xa0),
                knob_fill: Color32::from_rgb(0xfb, 0xfc, 0xff),
                knob_border: Color32::from_rgba_unmultiplied(8, 10, 18, 120),
                accent_mint: Color32::from_rgb(0x2e, 0xe6, 0xa6),
                accent_secondary: Color32::from_rgb(0x38, 0xbd, 0xf8),
                accent_purple: Color32::from_rgb(0x8b, 0x5c, 0xf6),
                ambient_a: [0x64, 0x74, 0x8b],
                ambient_b: [0x8b, 0x5c, 0xf6],
                ambient_c: [0x38, 0xbd, 0xf8],
            },
            Skin::DaylightGlass => Self {
                dark: false,
                is_glass: true,
                bg_window: Color32::from_rgb(0xe3, 0xeb, 0xf5),
                bg_topbar: Color32::from_rgba_unmultiplied(250, 252, 255, glass_alpha(226.0)),
                bg_strip: Color32::from_rgba_unmultiplied(255, 255, 255, glass_alpha(206.0)),
                bg_inset: Color32::from_rgba_unmultiplied(226, 234, 244, glass_alpha(220.0)),
                bg_card: Color32::from_rgba_unmultiplied(255, 255, 255, glass_alpha(214.0)),
                border: Color32::from_rgba_unmultiplied(15, 23, 42, 34),
                border_soft: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                specular_top: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                glass_sheen: Color32::from_rgba_premultiplied(36, 36, 36, 36),
                text_strong: Color32::from_rgb(0x0f, 0x17, 0x2a),
                text_mid: Color32::from_rgb(0x33, 0x41, 0x55),
                text_weak: Color32::from_rgb(0x64, 0x74, 0x8b),
                knob_fill: Color32::from_rgb(0x0f, 0x17, 0x2a),
                knob_border: Color32::from_rgb(0xff, 0xff, 0xff),
                accent_mint: Color32::from_rgb(0x0d, 0x94, 0x88),
                accent_secondary: Color32::from_rgb(0x25, 0x63, 0xeb),
                accent_purple: Color32::from_rgb(0x7c, 0x3a, 0xed),
                ambient_a: [0x2d, 0xd4, 0xbf],
                ambient_b: [0x60, 0xa5, 0xfa],
                ambient_c: [0xa7, 0x8b, 0xfa],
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
    let mix = |x: u8, y: u8| -> u8 { (x as f32 * (1.0 - t) + y as f32 * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Generates a seamless Gaussian-blurred ambient backdrop texture (cached once per skin).
/// Rendered with `TextureOptions::LINEAR`, giving velvety soft blur with zero concentric rings.
pub fn build_glass_backdrop_image(tokens: ThemeTokens) -> egui::ColorImage {
    const W: usize = 192;
    const H: usize = 108;
    let mut pixels = Vec::with_capacity(W * H);

    let br = tokens.bg_window.r() as f32;
    let bg = tokens.bg_window.g() as f32;
    let bb = tokens.bg_window.b() as f32;

    let orbs: [(f32, f32, f32, f32, [u8; 3], f32); 3] = if tokens.dark {
        [
            (0.14, 0.22, 0.28, 0.44, tokens.ambient_a, 0.19),
            (0.50, 0.86, 0.31, 0.44, tokens.ambient_b, 0.17),
            (0.88, 0.26, 0.29, 0.45, tokens.ambient_c, 0.20),
        ]
    } else {
        [
            (0.14, 0.22, 0.30, 0.46, tokens.ambient_a, 0.22),
            (0.52, 0.86, 0.32, 0.46, tokens.ambient_b, 0.20),
            (0.88, 0.24, 0.30, 0.46, tokens.ambient_c, 0.22),
        ]
    };

    for y in 0..H {
        let v = (y as f32 + 0.5) / H as f32;
        for x in 0..W {
            let u = (x as f32 + 0.5) / W as f32;

            let mut r = br;
            let mut g = bg;
            let mut b = bb;

            for &(cx, cy, sx, sy, col, strength) in &orbs {
                let dx = (u - cx) / sx;
                let dy = (v - cy) / sy;
                let w = (-0.5 * (dx * dx + dy * dy)).exp() * strength;
                r += (col[0] as f32 - r) * w;
                g += (col[1] as f32 - g) * w;
                b += (col[2] as f32 - b) * w;
            }

            // Tiny deterministic dither to eliminate 8-bit gradient banding on dark monitors
            let mut h = (x as u32).wrapping_mul(374_761_393)
                ^ (y as u32).wrapping_mul(668_265_263);
            h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
            let dither = ((h & 0xff) as f32 / 255.0 - 0.5) * 0.9;

            pixels.push(Color32::from_rgb(
                (r + dither).round().clamp(0.0, 255.0) as u8,
                (g + dither).round().clamp(0.0, 255.0) as u8,
                (b + dither).round().clamp(0.0, 255.0) as u8,
            ));
        }
    }

    egui::ColorImage {
        size: [W, H],
        pixels,
    }
}

/// Draws the cached smooth Gaussian-blurred backdrop texture across `rect` (1 quad, zero idle cost).
pub fn paint_glass_backdrop_texture(
    painter: &egui::Painter,
    rect: Rect,
    texture: &egui::TextureHandle,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

/// Smooth vertical frost sheen and subtle beveled specular top rim on strips and cards.
pub fn paint_glass_sheen(
    painter: &egui::Painter,
    rect: Rect,
    corner_radius: u8,
    tokens: ThemeTokens,
) {
    if !tokens.is_glass {
        return;
    }
    let r = (corner_radius as f32 - 1.0).max(0.0);
    let inner = rect.shrink(1.0);
    let sheen_h = (rect.height() * 0.24).clamp(18.0, 72.0).min(inner.height());
    if inner.width() <= 2.0 * r || sheen_h <= r {
        return;
    }

    // Horizontal slices: many across the rounded corner, then one long fade to clear.
    const ARC: usize = 8;
    let mut mesh = egui::Mesh::default();
    for i in 0..=ARC + 1 {
        let dy = if i <= ARC { r * i as f32 / ARC as f32 } else { sheen_h };
        let inset = if dy < r { r - (r * r - (r - dy) * (r - dy)).sqrt() } else { 0.0 };
        let col = tokens.glass_sheen.linear_multiply(1.0 - dy / sheen_h);
        let y = inner.top() + dy;
        mesh.colored_vertex(Pos2::new(inner.left() + inset, y), col);
        mesh.colored_vertex(Pos2::new(inner.right() - inset, y), col);
        if i > 0 {
            let v = (i * 2) as u32;
            mesh.add_triangle(v - 2, v - 1, v);
            mesh.add_triangle(v - 1, v + 1, v);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.line_segment(
        [Pos2::new(inner.left() + r, inner.top()), Pos2::new(inner.right() - r, inner.top())],
        Stroke::new(1.0_f32, tokens.specular_top),
    );
}

/// Soft red halo marking a muted strip.
pub fn paint_mute_glow(painter: &egui::Painter, rect: Rect, corner_radius: u8) {
    let red = |a: u8| Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, a);
    for i in 0..5_u8 {
        // Outward halo and a matching inward one, fading with distance.
        let alpha = [70, 46, 28, 15, 7][i as usize];
        painter.rect_stroke(
            rect.expand(i as f32),
            CornerRadius::same(corner_radius + i),
            Stroke::new(1.0_f32, red(alpha)),
            StrokeKind::Outside,
        );
        painter.rect_stroke(
            rect.shrink(i as f32),
            CornerRadius::same(corner_radius.saturating_sub(i)),
            Stroke::new(1.0_f32, red(alpha)),
            StrokeKind::Inside,
        );
    }
    painter.rect_stroke(rect, CornerRadius::same(corner_radius), Stroke::new(1.2_f32, red(200)), StrokeKind::Inside);
}

/// Sleek studio top-bar tab pill button (avoids bright default egui selection blue).
pub fn top_tab_pill(ui: &mut Ui, label: &str, active: bool, tokens: ThemeTokens) -> Response {
    let font = FontId::proportional(12.0);
    let text_w = label.chars().count() as f32 * 6.8;
    let w = (text_w + 22.0).max(74.0);
    let h = 26.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if active {
        blend(tokens.bg_strip, tokens.accent_mint, 0.14)
    } else if response.hovered() {
        blend(tokens.bg_topbar, tokens.text_strong, 0.06)
    } else {
        Color32::TRANSPARENT
    };
    let border = if active {
        tokens.accent_mint.linear_multiply(if tokens.dark { 0.62 } else { 0.80 })
    } else if response.hovered() {
        tokens.border
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        tokens.text_strong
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
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);

    response
}

/// Subtle borderless top-right `×` delete icon button so it never overlaps the strip title.
pub fn subtle_close_button(ui: &mut Ui, tooltip: &str, tokens: ThemeTokens) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();
    if hovered {
        painter.rect_filled(
            rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(239, 68, 68, 40),
        );
    }
    let col = if hovered {
        Color32::from_rgb(0xf8, 0x71, 0x71)
    } else {
        tokens.text_weak.linear_multiply(0.65)
    };
    let c = rect.center();
    let d = 3.2_f32;
    painter.line_segment(
        [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
        Stroke::new(1.25_f32, col),
    );
    painter.line_segment(
        [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
        Stroke::new(1.25_f32, col),
    );
    response.on_hover_text(tooltip)
}

/// Cyan rounded FX patch icon button beside each input's device dropdown (matches reference UI).
pub fn fx_patch_button(ui: &mut Ui, active: bool, tokens: ThemeTokens) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), Sense::click());
    let painter = ui.painter_at(rect);

    let cyan = tokens.accent_secondary;
    let bg = if active {
        if response.hovered() {
            blend(cyan, Color32::WHITE, 0.14)
        } else {
            cyan
        }
    } else if response.hovered() {
        blend(tokens.bg_inset, cyan, 0.20)
    } else {
        tokens.bg_inset
    };
    let border = if active { cyan } else { tokens.border };
    let icon_col = if active {
        Color32::from_rgb(0x04, 0x16, 0x1b)
    } else {
        tokens.text_weak
    };

    painter.rect_filled(rect, CornerRadius::same(5), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let cx = rect.center().x;
    let cy = rect.center().y;
    let pts = vec![
        Pos2::new(cx - 4.5, cy - 3.8),
        Pos2::new(cx + 3.0, cy - 3.8),
        Pos2::new(cx + 4.5, cy - 2.0),
        Pos2::new(cx + 3.0, cy),
        Pos2::new(cx - 3.0, cy),
        Pos2::new(cx - 4.5, cy + 2.0),
        Pos2::new(cx - 3.0, cy + 3.8),
        Pos2::new(cx + 4.5, cy + 3.8),
    ];
    painter.add(egui::Shape::line(pts, Stroke::new(1.6_f32, icon_col)));

    response.on_hover_text("DSP effects")
}

/// Dark inset `EQ` button with mini bar-chart icon on virtual bus strips (matches reference STATS pill).
pub fn dsp_stats_button(
    ui: &mut Ui,
    width: f32,
    active: bool,
    accent: [u8; 3],
    tokens: ThemeTokens,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width.max(52.0), 22.0), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if response.hovered() {
        blend(tokens.bg_inset, rgb(accent), 0.16)
    } else if active {
        blend(tokens.bg_inset, rgb(accent), 0.08)
    } else {
        tokens.bg_inset
    };
    let border = if response.hovered() || active {
        rgba(accent, if tokens.dark { 105 } else { 145 })
    } else {
        tokens.border
    };
    let fg = if active {
        if tokens.dark {
            tokens.text_mid
        } else {
            tokens.text_strong
        }
    } else {
        tokens.text_weak
    };

    painter.rect_filled(rect, CornerRadius::same(5), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let cx = rect.center().x;
    let cy = rect.center().y;
    let bx = cx - 18.0;
    painter.line_segment(
        [Pos2::new(bx, cy + 4.0), Pos2::new(bx, cy - 1.5)],
        Stroke::new(1.6_f32, fg),
    );
    painter.line_segment(
        [Pos2::new(bx + 3.5, cy + 4.0), Pos2::new(bx + 3.5, cy - 4.5)],
        Stroke::new(1.6_f32, fg),
    );
    painter.line_segment(
        [Pos2::new(bx + 7.0, cy + 4.0), Pos2::new(bx + 7.0, cy - 2.5)],
        Stroke::new(1.6_f32, fg),
    );
    painter.text(
        Pos2::new(cx + 6.0, cy),
        Align2::CENTER_CENTER,
        "DSP",
        FontId::proportional(9.5),
        fg,
    );

    response
}

/// Slim studio vertical fader with centered track, live peak meter bar, dB ticks, white pill thumb,
/// drag + scroll wheel + double-click reset to 0 dB.
#[allow(clippy::too_many_arguments)]
pub fn studio_fader(
    ui: &mut Ui,
    id_source: impl std::hash::Hash,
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
        ui.allocate_exact_size(Vec2::new(width, height.max(96.0)), Sense::click_and_drag());
    let fader_id = ui.make_persistent_id(id_source);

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
    let track_x = (rect.center().x - if show_corner_peak { 10.0 } else { 12.0 }).round();
    let track_w = 3.2_f32;
    let track_rect = Rect::from_min_max(
        Pos2::new(track_x - track_w * 0.5, track_top),
        Pos2::new(track_x + track_w * 0.5, track_bottom),
    );

    let track_bg = match accent {
        Some(a) => rgba(a, if tokens.dark { 82 } else { 170 }),
        None => {
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 44)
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
            accent.map(rgb).unwrap_or(tokens.accent_mint)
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
        if hold_db > -58.5 {
            let hy = track_bottom - db_to_norm(hold_db) * track_h;
            let hold_col = if hold_db >= -1.0 {
                Color32::from_rgb(0xf8, 0x71, 0x71)
            } else {
                tokens.text_strong.linear_multiply(0.85)
            };
            painter.line_segment(
                [
                    Pos2::new(track_rect.left() - 1.5, hy),
                    Pos2::new(track_rect.right() + 1.5, hy),
                ],
                Stroke::new(1.5_f32, hold_col),
            );
        }
    }

    let ticks: [(f32, &str); 7] = [
        (12.0, "+12"),
        (6.0, "+6"),
        (0.0, "0"),
        (-6.0, "-6"),
        (-20.0, "-20"),
        (-40.0, "-40"),
        (-60.0, "-60"),
    ];
    let tick_color = tokens.text_weak.linear_multiply(if tokens.dark { 0.42 } else { 0.72 });
    let label_color = tokens.text_weak.linear_multiply(if tokens.dark { 0.68 } else { 0.90 });
    let font = FontId::monospace(8.5);

    for (db, lbl) in ticks {
        let y = track_bottom - db_to_norm(db) * track_h;
        painter.line_segment(
            [Pos2::new(track_x + 7.0, y), Pos2::new(track_x + 10.5, y)],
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
        let peak_txt = if peak_linear > 0.0004 {
            format!("{peak_db:.1}")
        } else {
            "---".to_string()
        };
        let peak_col = if peak_db >= -1.0 {
            Color32::from_rgb(0xf8, 0x71, 0x71)
        } else {
            label_color
        };
        painter.text(
            Pos2::new(rect.right() - 2.0, track_bottom),
            Align2::RIGHT_CENTER,
            peak_txt,
            FontId::monospace(8.5),
            peak_col,
        );
    }

    let norm = db_to_norm(*gain_db);
    let knob_y = track_bottom - norm * track_h;
    let knob_rect = Rect::from_center_size(Pos2::new(track_x, knob_y), Vec2::new(7.5, 21.0));
    painter.rect_filled(knob_rect, CornerRadius::same(4), tokens.knob_fill);
    painter.rect_stroke(
        knob_rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, tokens.knob_border),
        StrokeKind::Inside,
    );

    response.on_hover_text(format!("{:+.1} dB ({fader_tip})", *gain_db));
    changed
}

/// Converts vertical mouse-wheel / trackpad scroll into discrete ±1 steps and
/// clears the vertical scroll delta so parent `ScrollArea` containers stay still.
fn consume_scroll_steps(ui: &mut Ui, acc_id: egui::Id) -> i32 {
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

/// Full-width colored HW/BUS routing toggle pill button.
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

    let accent = rgb(color_rgb);
    let bg = if active {
        if response.hovered() {
            blend(accent, Color32::WHITE, 0.10)
        } else {
            accent
        }
    } else if response.hovered() {
        blend(tokens.bg_inset, accent, 0.22)
    } else {
        blend(tokens.bg_inset, accent, 0.07)
    };
    let border_col = if active {
        accent
    } else {
        rgba(color_rgb, if tokens.dark { 96 } else { 138 })
    };
    let text_col = if active {
        Color32::from_rgb(0x06, 0x09, 0x0c)
    } else if tokens.dark {
        blend(tokens.text_strong, accent, 0.65)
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

    let max_chars = ((w / 6.8) as usize).max(4);
    let short = truncate_chars(&label.to_uppercase(), max_chars);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        short,
        FontId::proportional(9.2),
        text_col,
    );

    response
}

/// Compact rounded pill button for M / S / FX.
#[allow(clippy::too_many_arguments)]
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
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width.max(24.0), height), Sense::click());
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
        FontId::proportional(9.8),
        fg,
    );

    response
}

/// Bottom purple-tinted `• DSP` quick-open pill button on each input strip.
pub fn bottom_dsp_pill(ui: &mut Ui, count: usize, tokens: ThemeTokens) -> Response {
    let w = ui.available_width().max(40.0);
    let h = 23.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);

    let purple = Color32::from_rgb(0xa7, 0x8b, 0xfa);
    let bg = if response.hovered() {
        Color32::from_rgba_unmultiplied(139, 92, 246, 48)
    } else {
        Color32::from_rgba_unmultiplied(139, 92, 246, 24)
    };
    let border = Color32::from_rgba_unmultiplied(
        139,
        92,
        246,
        if response.hovered() { 190 } else { 105 },
    );
    let fg = if tokens.dark {
        blend(tokens.text_strong, purple, 0.65)
    } else {
        Color32::from_rgb(0x5b, 0x21, 0xb6)
    };

    painter.rect_filled(rect, CornerRadius::same(12), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let cx = rect.center().x;
    let cy = rect.center().y;
    painter.circle_filled(Pos2::new(cx - if count > 0 { 19.0 } else { 15.0 }, cy), 2.3, purple);
    painter.text(
        Pos2::new(cx + 3.0, cy),
        Align2::CENTER_CENTER,
        if count > 0 { format!("DSP {count}") } else { "DSP".to_string() },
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

    // Frequency response canvas strictly bounded to available modal width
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

    // Grid lines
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

    // Combined frequency response curve + glow + subtle fill relative to bottom edge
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

    // Drag / scroll interaction on nearest band node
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
        Color32::from_rgb(0xc0, 0x84, 0xfc), // Violet
        Color32::from_rgb(0xf4, 0x72, 0xb6), // Pink
        Color32::from_rgb(0x22, 0xd3, 0xee), // Cyan
        Color32::from_rgb(0x2e, 0xe6, 0xa6), // Mint
        Color32::from_rgb(0xf5, 0x9e, 0x0b), // Amber
        Color32::from_rgb(0x60, 0xa5, 0xfa), // Blue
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

    // Responsive studio vertical strip cards + trailing "+ ADD BAND" card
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
    // Thick colored left accent bar matching the studio strip screenshot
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

    // Top bar: color dot toggle + 6-dot grip + optional delete X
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

    // Column headers: FREQ | GAIN | Q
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

    // 3 vertical studio sliders with tick marks + white pill thumb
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

    // 3 compact value boxes below sliders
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

    // Full-width colored bottom filter-type pill dropdown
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

    // Subtle horizontal tick marks along the right side of each vertical slider track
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

/// Draggable vertical divider bar between console sections (INPUTS | HARDWARE | BUSES).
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

/// Subtle right-edge resize handle for individual channel strips.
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

/// Minimal empty-section slot shown when HARDWARE or BUSES has 0 channels so headers never crowd together.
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
        tokens.text_weak.linear_multiply(0.5),
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WinBtnKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Crisp vector-painted frameless window caption button (Minimize, Maximize, Restore, Close).
pub fn window_control_button(
    ui: &mut Ui,
    kind: WinBtnKind,
    tooltip: &str,
    tokens: ThemeTokens,
) -> Response {
    let w = 42.0;
    let h = 38.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();

    let (bg, icon_col) = if kind == WinBtnKind::Close {
        if pressed {
            (Color32::from_rgb(0xc4, 0x1e, 0x2a), Color32::WHITE)
        } else if hovered {
            (Color32::from_rgb(0xe8, 0x11, 0x23), Color32::WHITE)
        } else {
            (Color32::TRANSPARENT, tokens.text_mid)
        }
    } else if pressed {
        (
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 34)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 28)
            },
            tokens.text_strong,
        )
    } else if hovered {
        (
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 20)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 16)
            },
            tokens.text_strong,
        )
    } else {
        (Color32::TRANSPARENT, tokens.text_mid)
    };

    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
    }

    let c = rect.center();
    let stroke = Stroke::new(1.15_f32, icon_col);
    match kind {
        WinBtnKind::Minimize => {
            painter.line_segment(
                [Pos2::new(c.x - 5.0, c.y + 0.5), Pos2::new(c.x + 5.0, c.y + 0.5)],
                stroke,
            );
        }
        WinBtnKind::Maximize => {
            let box_r = Rect::from_center_size(c, Vec2::new(9.5, 9.5));
            painter.rect_stroke(box_r, CornerRadius::ZERO, stroke, StrokeKind::Middle);
        }
        WinBtnKind::Restore => {
            // Back overlapping square (top-right offset)
            let bx = c.x + 1.5;
            let by = c.y - 1.5;
            painter.line_segment(
                [Pos2::new(bx - 3.5, by - 4.0), Pos2::new(bx + 4.0, by - 4.0)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(bx + 4.0, by - 4.0), Pos2::new(bx + 4.0, by + 3.5)],
                stroke,
            );
            // Front square (bottom-left offset)
            let front = Rect::from_center_size(Pos2::new(c.x - 1.2, c.y + 1.2), Vec2::new(7.8, 7.8));
            painter.rect_stroke(front, CornerRadius::ZERO, stroke, StrokeKind::Middle);
        }
        WinBtnKind::Close => {
            let d = 4.6_f32;
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                stroke,
            );
        }
    }

    response.on_hover_text(tooltip)
}

/// Thin vector-drawn settings gear button matching the studio title bar chrome.
pub fn settings_gear_button(
    ui: &mut Ui,
    active: bool,
    tooltip: &str,
    tokens: ThemeTokens,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    if active {
        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            blend(tokens.bg_topbar, tokens.accent_mint, 0.16),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, tokens.accent_mint.linear_multiply(0.55)),
            StrokeKind::Inside,
        );
    } else if hovered {
        painter.rect_filled(
            rect,
            CornerRadius::same(6),
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 16)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 12)
            },
        );
    }

    let col = if active {
        tokens.accent_mint
    } else if hovered {
        tokens.text_strong
    } else {
        tokens.text_mid
    };

    let c = rect.center();
    let stroke = Stroke::new(1.25_f32, col);
    painter.circle_stroke(c, 4.6, stroke);
    painter.circle_stroke(c, 2.0, Stroke::new(1.15_f32, col));
    for i in 0..8 {
        let ang = (i as f32) * (std::f32::consts::TAU / 8.0);
        let dir = Vec2::new(ang.cos(), ang.sin());
        painter.line_segment([c + dir * 4.8, c + dir * 7.2], Stroke::new(1.55_f32, col));
    }

    response.on_hover_text(tooltip)
}

/// Compact vector-drawn sun / moon theme toggle button for the frameless title bar.
pub fn theme_toggle_icon_button(
    ui: &mut Ui,
    is_dark: bool,
    tooltip: &str,
    tokens: ThemeTokens,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    let hover_bg = if tokens.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 12)
    };
    if hovered {
        painter.rect_filled(rect, CornerRadius::same(6), hover_bg);
    }

    let col = if hovered {
        tokens.text_strong
    } else {
        tokens.text_mid
    };
    let c = rect.center();

    if is_dark {
        // Sun icon (switches to light)
        painter.circle_stroke(c, 3.3, Stroke::new(1.2_f32, col));
        for i in 0..8 {
            let ang = (i as f32) * (std::f32::consts::TAU / 8.0);
            let dir = Vec2::new(ang.cos(), ang.sin());
            painter.line_segment([c + dir * 5.2, c + dir * 6.9], Stroke::new(1.15_f32, col));
        }
    } else {
        // Vector crescent moon outline (clean over translucent frosted backgrounds)
        let mut pts = Vec::with_capacity(20);
        for i in 0..=11 {
            let t = i as f32 / 11.0;
            let ang = -0.75 + t * (std::f32::consts::PI * 1.48);
            pts.push(c + Vec2::new(ang.cos(), ang.sin()) * 5.2);
        }
        for i in (0..=8).rev() {
            let t = i as f32 / 8.0;
            let ang = -0.55 + t * (std::f32::consts::PI * 1.15);
            pts.push(Pos2::new(c.x + 2.4, c.y - 1.2) + Vec2::new(ang.cos(), ang.sin()) * 4.2);
        }
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.25_f32, col)));
    }

    response.on_hover_text(tooltip)
}

/// Sleek borderless monospace telemetry button in the custom header bar
/// (e.g. `MASTER CLOCK ⌄`, `HW 10.7 MS`, `BUS 11.2 MS`, `● ONLINE`).
#[allow(clippy::too_many_arguments)]
pub fn header_telemetry_button(
    ui: &mut Ui,
    text: &str,
    has_chevron: bool,
    status_dot: Option<Color32>,
    active: bool,
    text_color: Color32,
    tokens: ThemeTokens,
) -> Response {
    let font = FontId::monospace(10.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), text_color);
    let dot_w = if status_dot.is_some() { 13.0 } else { 0.0 };
    let chev_w = if has_chevron { 14.0 } else { 0.0 };
    let pad_x = 7.0;
    let w = (galley.size().x + dot_w + chev_w + pad_x * 2.0).max(28.0);
    let h = 24.0;

    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let painter = ui.painter_at(rect);
    let hovered = response.hovered();

    if active {
        painter.rect_filled(
            rect,
            CornerRadius::same(5),
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 18)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 16)
            },
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, tokens.border),
            StrokeKind::Inside,
        );
    } else if hovered {
        painter.rect_filled(
            rect,
            CornerRadius::same(5),
            if tokens.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 11)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 10)
            },
        );
    }

    let mut x = rect.left() + pad_x;
    let cy = rect.center().y;
    if let Some(dot_col) = status_dot {
        // Subtle glow ring behind the online indicator dot
        painter.circle_filled(Pos2::new(x + 3.5, cy), 5.6, dot_col.linear_multiply(0.18));
        painter.circle_filled(Pos2::new(x + 3.5, cy), 3.3, dot_col);
        x += dot_w;
    }

    let fg = if active || hovered {
        tokens.text_strong
    } else {
        text_color
    };
    painter.text(Pos2::new(x, cy), Align2::LEFT_CENTER, text, font, fg);
    x += galley.size().x;

    if has_chevron {
        let cx = x + 8.0;
        let chev_stroke = Stroke::new(1.25_f32, fg.linear_multiply(0.85));
        painter.line_segment(
            [Pos2::new(cx - 3.6, cy - 1.6), Pos2::new(cx, cy + 2.0)],
            chev_stroke,
        );
        painter.line_segment(
            [Pos2::new(cx, cy + 2.0), Pos2::new(cx + 3.6, cy - 1.6)],
            chev_stroke,
        );
    }

    response
}

/// Subtle middle-dot separator (`·`) used between header telemetry readouts.
pub fn header_sep_dot(ui: &mut Ui, tokens: ThemeTokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 24.0), Sense::hover());
    ui.painter().circle_filled(
        rect.center(),
        1.1,
        tokens.text_weak.linear_multiply(0.55),
    );
}

/// Crisp iOS-style purple toggle switch used throughout the Settings view.
pub fn ios_toggle_switch(ui: &mut Ui, value: &mut bool, tokens: ThemeTokens) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let painter = ui.painter_at(rect);

    let bg = if *value {
        if response.hovered() {
            blend(tokens.accent_purple, Color32::WHITE, 0.14)
        } else {
            tokens.accent_purple
        }
    } else if response.hovered() {
        blend(tokens.bg_inset, tokens.text_strong, 0.12)
    } else {
        tokens.bg_inset
    };
    let border = if *value {
        tokens.accent_purple
    } else {
        tokens.border
    };

    painter.rect_filled(rect, CornerRadius::same(10), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );

    let cx = if *value {
        rect.right() - 10.0
    } else {
        rect.left() + 10.0
    };
    painter.circle_filled(
        Pos2::new(cx, rect.center().y),
        7.0,
        if *value {
            Color32::WHITE
        } else {
            tokens.text_mid
        },
    );
    response
}

/// Purple-highlighted navigation pill button matching the Settings sub-tabs.
pub fn purple_tab_pill(
    ui: &mut Ui,
    label: &str,
    active: bool,
    height: f32,
    tokens: ThemeTokens,
) -> Response {
    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), tokens.text_strong);
    let w = (galley.size().x + 24.0).max(76.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, height), Sense::click());
    let painter = ui.painter_at(rect);

    let bg = if active {
        blend(tokens.bg_card, tokens.accent_purple, 0.24)
    } else if response.hovered() {
        blend(tokens.bg_inset, tokens.text_strong, 0.08)
    } else {
        blend(tokens.bg_inset, tokens.bg_card, 0.50)
    };
    let border = if active {
        tokens.accent_purple
    } else if response.hovered() {
        tokens.text_weak
    } else {
        tokens.border
    };
    let fg = if active {
        tokens.text_strong
    } else {
        tokens.text_mid
    };

    painter.rect_filled(rect, CornerRadius::same(7), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(7),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    response
}

/// Compact pill badge (e.g. `NATIVE`, `Active`, `VST3: 0`, `Up to Date`, `MIT License`).
pub fn status_badge_pill(
    ui: &mut Ui,
    text: &str,
    accent: Color32,
    filled: bool,
    tokens: ThemeTokens,
) {
    let font = FontId::proportional(9.8);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), accent);
    let w = galley.size().x + 14.0;
    let h = 19.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let painter = ui.painter_at(rect);

    let bg = if filled {
        blend(tokens.bg_inset, accent, 0.25)
    } else {
        blend(tokens.bg_inset, accent, 0.10)
    };
    let border = accent.linear_multiply(if filled { 0.85 } else { 0.45 });
    let fg = if filled {
        tokens.text_strong
    } else {
        blend(tokens.text_mid, accent, 0.65)
    };

    painter.rect_filled(rect, CornerRadius::same(9), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(9),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
}


