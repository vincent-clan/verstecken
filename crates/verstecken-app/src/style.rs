//! Visual language for Verstecken Studio: palette, embedded type, background art.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Stroke, TextStyle,
    Visuals, pos2, vec2,
};
use egui::epaint::{Mesh, Shape};

// --- Palette -----------------------------------------------------------------

pub const BG_TOP: Color32 = Color32::from_rgb(0x0B, 0x10, 0x24);
pub const BG_BOTTOM: Color32 = Color32::from_rgb(0x05, 0x07, 0x11);
pub const CARD: Color32 = Color32::from_rgb(0x11, 0x17, 0x30);
pub const CARD_SOFT: Color32 = Color32::from_rgb(0x0B, 0x11, 0x24);
pub const INPUT: Color32 = Color32::from_rgb(0x07, 0x0B, 0x1A);
pub const BORDER: Color32 = Color32::from_rgb(0x23, 0x2C, 0x50);
pub const BORDER_HOVER: Color32 = Color32::from_rgb(0x3B, 0x49, 0x7D);
pub const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF1, 0xFA);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xC8, 0xCC, 0xE0);
pub const MUTED: Color32 = Color32::from_rgb(0x91, 0x9A, 0xBC);
pub const FAINT: Color32 = Color32::from_rgb(0x64, 0x6E, 0x93);
pub const ACCENT: Color32 = Color32::from_rgb(0x7D, 0xE8, 0xD3);
pub const ACCENT_BRIGHT: Color32 = Color32::from_rgb(0xA6, 0xF5, 0xE6);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x16, 0x3A, 0x3D);
pub const ACCENT_INK: Color32 = Color32::from_rgb(0x05, 0x16, 0x18);
pub const GOLD: Color32 = Color32::from_rgb(0xF2, 0xD6, 0xA0);
pub const CHAMPAGNE: Color32 = Color32::from_rgb(0xF5, 0xE1, 0xC0);
pub const CHAMPAGNE_INK: Color32 = Color32::from_rgb(0x16, 0x12, 0x0B);
pub const VIOLET: Color32 = Color32::from_rgb(0x9B, 0x8C, 0xFF);
pub const DANGER_BG: Color32 = Color32::from_rgb(0x33, 0x17, 0x24);
pub const DANGER_BORDER: Color32 = Color32::from_rgb(0x8C, 0x3A, 0x4E);
pub const DANGER_TEXT: Color32 = Color32::from_rgb(0xFF, 0xD8, 0xDF);
pub const WARN_TEXT: Color32 = Color32::from_rgb(0xF6, 0xDF, 0xB4);

pub fn rgba(rgb: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], alpha)
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

// --- Typography --------------------------------------------------------------

fn named(name: &str) -> FontFamily {
    FontFamily::Name(Arc::from(name))
}

pub fn fam_display() -> FontFamily {
    named("display")
}

pub fn fam_body() -> FontFamily {
    named("body")
}

pub fn fam_strong() -> FontFamily {
    named("strong")
}

pub fn fid_display(size: f32) -> FontId {
    FontId::new(size, fam_display())
}

pub fn fid_body(size: f32) -> FontId {
    FontId::new(size, fam_body())
}

pub fn fid_strong(size: f32) -> FontId {
    FontId::new(size, fam_strong())
}

pub fn fid_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Install embedded fonts (Fraunces display, Manrope UI, Noto Sans SC) and the
/// dark gallery style. Called once when the app is created.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let faces: [(&str, &'static [u8]); 6] = [
        (
            "fraunces",
            include_bytes!("../../../assets/fonts/Fraunces-Display.ttf"),
        ),
        (
            "manrope-regular",
            include_bytes!("../../../assets/fonts/Manrope-Regular.ttf"),
        ),
        (
            "manrope-semibold",
            include_bytes!("../../../assets/fonts/Manrope-SemiBold.ttf"),
        ),
        (
            "manrope-bold",
            include_bytes!("../../../assets/fonts/Manrope-Bold.ttf"),
        ),
        (
            "noto-regular",
            include_bytes!("../../../assets/fonts/NotoSansSC-Regular.ttf"),
        ),
        (
            "noto-bold",
            include_bytes!("../../../assets/fonts/NotoSansSC-Bold.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let family = |first: &[&str]| -> Vec<String> {
        first
            .iter()
            .map(|s| (*s).to_owned())
            .chain(fallback.iter().cloned())
            .collect()
    };
    fonts
        .families
        .insert(named("display"), family(&["fraunces", "noto-bold"]));
    fonts
        .families
        .insert(named("body"), family(&["manrope-regular", "noto-regular"]));
    fonts
        .families
        .insert(named("strong"), family(&["manrope-semibold", "noto-bold"]));
    fonts
        .families
        .insert(named("bold"), family(&["manrope-bold", "noto-bold"]));
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::ThemePreference::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style
        .text_styles
        .insert(TextStyle::Heading, fid_display(30.0));
    style.text_styles.insert(TextStyle::Body, fid_body(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, fid_strong(13.5));
    style.text_styles.insert(TextStyle::Small, fid_body(11.5));
    style
        .text_styles
        .insert(TextStyle::Monospace, fid_mono(12.0));
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(12.0, 6.0);
    style.spacing.interact_size = vec2(36.0, 32.0);
    style.animation_time = 0.16;

    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG_TOP;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = CARD_SOFT;
    visuals.hyperlink_color = ACCENT;
    visuals.selection = egui::style::Selection {
        bg_fill: with_alpha(ACCENT, 68),
        stroke: Stroke::new(1.0, ACCENT),
    };
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.weak_bg_fill = CARD;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.inactive.bg_fill = INPUT;
    visuals.widgets.inactive.weak_bg_fill = INPUT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_fill = CARD;
    visuals.widgets.hovered.weak_bg_fill = CARD;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    visuals.widgets.active.weak_bg_fill = ACCENT_DIM;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.open.bg_fill = CARD;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER_HOVER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
    style.visuals = visuals;
    ctx.set_style_of(egui::Theme::Dark, style);
}

// --- Background --------------------------------------------------------------

fn vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// Smooth radial glow via a triangle fan; alpha fades to zero at the rim.
fn radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, rgb: [u8; 3], alpha: u8) {
    if radius <= 0.0 || alpha == 0 {
        return;
    }
    let segments = 56u32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, rgba(rgb, alpha));
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        let p = center + vec2(a.cos(), a.sin()) * radius;
        mesh.colored_vertex(p, rgba(rgb, 0));
    }
    for i in 0..segments {
        mesh.add_triangle(0, i + 1, i + 2);
    }
    painter.add(Shape::mesh(mesh));
}

fn ellipse_stroke(
    painter: &egui::Painter,
    center: Pos2,
    rx: f32,
    ry: f32,
    rotation: f32,
    stroke: Stroke,
) {
    let segments = 96;
    let (sin_r, cos_r) = rotation.sin_cos();
    let mut prev: Option<Pos2> = None;
    for i in 0..=segments {
        let a = i as f32 / segments as f32 * std::f32::consts::TAU;
        let (sx, sy) = (a.cos() * rx, a.sin() * ry);
        let p = center + vec2(sx * cos_r - sy * sin_r, sx * sin_r + sy * cos_r);
        if let Some(prev) = prev {
            painter.line_segment([prev, p], stroke);
        }
        prev = Some(p);
    }
}

fn hash_f(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    (x & 0x00ff_ffff) as f32 / 16_777_216.0
}

/// Paint the studio backdrop into `rect` (normally the whole viewport).
pub fn paint_background(painter: &egui::Painter, rect: Rect) {
    vertical_gradient(painter, rect, BG_TOP, BG_BOTTOM);
    let w = rect.width();
    let h = rect.height();
    let span = w.max(h);

    // Deep aurora glows: teal drifting in from the top-right, violet from the
    // lower-left, a breath of champagne above the centre.
    radial_glow(
        painter,
        pos2(rect.right() - w * 0.08, rect.top() + h * 0.02),
        span * 0.56,
        [0x2D, 0xC4, 0xC8],
        52,
    );
    radial_glow(
        painter,
        pos2(rect.left() + w * 0.02, rect.bottom() - h * 0.04),
        span * 0.58,
        [0x6A, 0x54, 0xF0],
        46,
    );
    radial_glow(
        painter,
        pos2(rect.center().x, rect.top() + 6.0),
        span * 0.44,
        [0xF0, 0xC6, 0x8E],
        13,
    );

    // Ornamental verstecken orbits behind the content — quiet, wide, never in the way.
    ellipse_stroke(
        painter,
        pos2(rect.right() - w * 0.13, rect.top() + h * 0.19),
        w * 0.34,
        w * 0.115,
        -0.32,
        Stroke::new(1.0, rgba([0x7D, 0xE8, 0xD3], 24)),
    );
    ellipse_stroke(
        painter,
        pos2(rect.right() - w * 0.12, rect.top() + h * 0.20),
        w * 0.43,
        w * 0.15,
        -0.27,
        Stroke::new(1.0, rgba([0xF2, 0xD6, 0xA0], 15)),
    );
    ellipse_stroke(
        painter,
        pos2(rect.left() + w * 0.05, rect.bottom() - h * 0.12),
        w * 0.30,
        w * 0.10,
        0.55,
        Stroke::new(1.0, rgba([0x9B, 0x8C, 0xFF], 20)),
    );

    // A scatter of far-off dust.
    for i in 0..44u32 {
        let x = rect.left() + hash_f(i, 11) * w;
        let y = rect.top() + hash_f(i, 29) * h;
        let radius = 0.55 + hash_f(i, 41) * 0.9;
        let alpha = (18.0 + hash_f(i, 53) * 60.0) as u8;
        let tint = if i % 5 == 0 {
            [0xF2, 0xD6, 0xA0]
        } else {
            [0xCB, 0xEE, 0xFF]
        };
        painter.circle_filled(pos2(x, y), radius, rgba(tint, alpha));
    }
}

pub fn shadow(offset: [i8; 2], blur: u8, spread: u8, color: Color32) -> egui::Shadow {
    egui::Shadow {
        offset,
        blur,
        spread,
        color,
    }
}
