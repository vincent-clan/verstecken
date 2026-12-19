//! All studio screens, custom-painted controls and the gallery.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Label, Layout,
    Margin, Pos2, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
    Vec2, pos2, vec2,
};
use verstecken_core::{Fidelity, Theme, VersteckenError, plan_canvas};

use crate::style::{
    self, ACCENT, ACCENT_BRIGHT, ACCENT_DIM, ACCENT_INK, BORDER, BORDER_HOVER, CARD, CARD_SOFT,
    CHAMPAGNE, CHAMPAGNE_INK, DANGER_BG, DANGER_BORDER, DANGER_TEXT, FAINT, GOLD, INPUT, MUTED,
    TEXT, TEXT_SOFT, VIOLET, WARN_TEXT, fid_body, fid_display, fid_mono, fid_strong, with_alpha,
};
use crate::{HideOutcome, Lang, Pending, RevealOutcome, Tab, ToastKind, VersteckenApp};

const CONTENT_MAX: f32 = 1240.0;
const HEADER_H: f32 = 74.0;
const LEFT_W: f32 = 430.0;
const LEFT_GAP: f32 = 28.0;
const WIDE_BREAKPOINT: f32 = 900.0;
const GALLERY_MAX_CARD: f32 = 706.0;
const CARD_PAD: f32 = 16.0;
const EDGE_PAD: f32 = 28.0;

// --- Small helpers -----------------------------------------------------------

#[inline]
fn pick<'a>(lang: Lang, en: &'a str, zh: &'a str) -> &'a str {
    match lang {
        Lang::En => en,
        Lang::Zh => zh,
    }
}

fn human_bytes(bytes: usize) -> String {
    const KIB: f64 = 1024.0;
    let v = bytes as f64;
    if v < KIB {
        format!("{bytes} B")
    } else if v < KIB * KIB {
        format!("{:.1} KiB", v / KIB)
    } else {
        format!("{:.2} MiB", v / (KIB * KIB))
    }
}

fn fmt_ms(ms: f64) -> String {
    if ms >= 1000.0 {
        format!("{:.2} s", ms / 1000.0)
    } else if ms >= 100.0 {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

fn char_width(c: char, font_size: f32) -> f32 {
    if c.is_ascii() {
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            font_size * 0.62
        } else {
            font_size * 0.54
        }
    } else {
        font_size
    }
}

/// Middle-truncate a file name to an approximate pixel budget.
fn fit_middle(text: &str, font_size: f32, max_width: f32) -> String {
    let total: f32 = text.chars().map(|c| char_width(c, font_size)).sum();
    if total <= max_width.max(20.0) {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let budget = (max_width - font_size * 0.9).max(font_size * 3.0);
    let head_budget = budget * 0.58;
    let tail_budget = budget * 0.42;

    let mut head = 0usize;
    let mut acc = 0.0;
    while head < chars.len() {
        let w = char_width(chars[head], font_size);
        if acc + w > head_budget {
            break;
        }
        acc += w;
        head += 1;
    }
    let mut tail = 0usize;
    let mut acc_t = 0.0;
    while tail < chars.len().saturating_sub(head) {
        let ch = chars[chars.len() - 1 - tail];
        let w = char_width(ch, font_size);
        if acc_t + w > tail_budget {
            break;
        }
        acc_t += w;
        tail += 1;
    }
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}

fn theme_tagline(lang: Lang, theme: Theme) -> &'static str {
    match (lang, theme) {
        (Lang::En, Theme::Nocturne) => "Teal · orchid",
        (Lang::Zh, Theme::Nocturne) => "青色 · 兰紫",
        (Lang::En, Theme::Aurora) => "Jade · gold",
        (Lang::Zh, Theme::Aurora) => "翡翠 · 浅金",
        (Lang::En, Theme::Ember) => "Coral · plum",
        (Lang::Zh, Theme::Ember) => "珊瑚 · 深梅",
        (Lang::En, Theme::Tide) => "Glacier · shell",
        (Lang::Zh, Theme::Tide) => "冰川 · 贝粉",
    }
}

fn theme_description(lang: Lang, theme: Theme) -> &'static str {
    match (lang, theme) {
        (Lang::En, _) => theme.subtitle(),
        (Lang::Zh, Theme::Nocturne) => "午夜青与兰紫交织的珠光，像深海里的第一束光。",
        (Lang::Zh, Theme::Aurora) => "极地翡翠慢慢融进浅金，清冷又温暖。",
        (Lang::Zh, Theme::Ember) => "深梅暮色上的珊瑚余温，热烈但不灼目。",
        (Lang::Zh, Theme::Tide) => "冰川蓝映着贝壳粉的余晖，干净而通透。",
    }
}

fn fidelity_name(lang: Lang, fidelity: Fidelity) -> &'static str {
    match (lang, fidelity) {
        (Lang::En, Fidelity::Gallery) => "Gallery",
        (Lang::Zh, Fidelity::Gallery) => "画廊",
        (Lang::En, Fidelity::Balanced) => "Balanced",
        (Lang::Zh, Fidelity::Balanced) => "均衡",
        (Lang::En, Fidelity::Compact) => "Compact",
        (Lang::Zh, Fidelity::Compact) => "紧凑",
    }
}

fn fidelity_name_for_bits(lang: Lang, bits: u8) -> &'static str {
    Fidelity::from_bits(bits)
        .map(|f| fidelity_name(lang, f))
        .unwrap_or("Custom")
}

fn error_text(lang: Lang, err: &VersteckenError) -> String {
    match (lang, err) {
        (Lang::En, VersteckenError::InvalidFileName) => {
            "That file name is empty or not allowed. Choose a file with a valid name.".into()
        }
        (Lang::Zh, VersteckenError::InvalidFileName) => "文件名无效或为空，请换一个文件。".into(),
        (Lang::En, VersteckenError::InvalidBits(b)) => format!("Unsupported fidelity: {b} bits per channel."),
        (Lang::Zh, VersteckenError::InvalidBits(b)) => format!("不支持的嵌入精度：每通道 {b} 位。"),
        (Lang::En, VersteckenError::PayloadTooLarge { needed, capacity, bits }) => format!(
            "This file needs {} but {}-bit {} tops out at {}. Choose a higher-capacity fidelity or split the file.",
            human_bytes(*needed),
            bits,
            fidelity_name_for_bits(Lang::En, *bits),
            human_bytes(*capacity)
        ),
        (Lang::Zh, VersteckenError::PayloadTooLarge { needed, capacity, bits }) => format!(
            "文件需要 {} 空间，但 {} 位「{}」最多只能容纳 {}。请选择更高容量的精度，或拆分文件。",
            human_bytes(*needed),
            bits,
            fidelity_name_for_bits(Lang::Zh, *bits),
            human_bytes(*capacity)
        ),
        (Lang::En, VersteckenError::InvalidSide) => {
            "Canvas side must be 768–3072 px in steps of 64.".into()
        }
        (Lang::Zh, VersteckenError::InvalidSide) => "画布边长需在 768–3072 像素之间，且为 64 的倍数。".into(),
        (Lang::En, VersteckenError::CanvasTooSmall { needed, capacity }) => format!(
            "The canvas is too small: {} needed, {} available. Try a larger canvas or higher-capacity fidelity.",
            human_bytes(*needed),
            human_bytes(*capacity)
        ),
        (Lang::Zh, VersteckenError::CanvasTooSmall { needed, capacity }) => format!(
            "画布太小：需要 {}，当前仅 {}。请增大画布或选择更高容量的精度。",
            human_bytes(*needed),
            human_bytes(*capacity)
        ),
        (Lang::En, VersteckenError::NotPng) => "That file is not a PNG image. Verstecken works only with lossless PNG.".into(),
        (Lang::Zh, VersteckenError::NotPng) => "这不是 PNG 图片。Verstecken 仅支持无损 PNG。".into(),
        (Lang::En, VersteckenError::Image(_)) => "This PNG could not be decoded. It may be truncated or damaged.".into(),
        (Lang::Zh, VersteckenError::Image(_)) => "无法解码这张 PNG，文件可能不完整或已损坏。".into(),
        (Lang::En, VersteckenError::PngEncode(_)) => "The artwork could not be encoded as PNG.".into(),
        (Lang::Zh, VersteckenError::PngEncode(_)) => "画作无法编码为 PNG，请重试。".into(),
        (Lang::En, VersteckenError::NoPayload) => {
            "No Verstecken payload was found. Use an untouched PNG created by Verstecken.".into()
        }
        (Lang::Zh, VersteckenError::NoPayload) => {
            "没有找到 Verstecken 隐藏数据。请使用由 Verstecken 生成且未经修改的原始 PNG。".into()
        }
        (Lang::En, VersteckenError::UnsupportedVersion(v)) => {
            format!("This PNG uses Verstecken format v{v}, which this build does not understand.")
        }
        (Lang::Zh, VersteckenError::UnsupportedVersion(v)) => {
            format!("这张 PNG 使用 Verstecken 格式 v{v}，当前版本无法读取。")
        }
        (Lang::En, VersteckenError::InvalidHeader) => {
            "The Verstecken header is malformed. Use an untouched PNG created by Verstecken.".into()
        }
        (Lang::Zh, VersteckenError::InvalidHeader) => "Verstecken 文件头无效，请使用未经修改的原始 PNG。".into(),
        (Lang::En, VersteckenError::PasswordRequired) => {
            "This file is encrypted. Enter its password to reveal it.".into()
        }
        (Lang::Zh, VersteckenError::PasswordRequired) => "这个文件已加密，请输入密码后再取出。".into(),
        (Lang::En, VersteckenError::DecryptFailed) => {
            "Wrong password, or the hidden data is damaged.".into()
        }
        (Lang::Zh, VersteckenError::DecryptFailed) => "密码不正确，或隐藏数据已损坏。".into(),
        (Lang::En, VersteckenError::Corrupt) => {
            "The hidden data is damaged. Keep the original PNG — re-saving, resizing or converting breaks it.".into()
        }
        (Lang::Zh, VersteckenError::Corrupt) => {
            "隐藏数据已损坏。请保持原始 PNG，不要重新保存、缩放或转码。".into()
        }
        (Lang::En, VersteckenError::InvalidBundle) => "The hidden file metadata is damaged.".into(),
        (Lang::Zh, VersteckenError::InvalidBundle) => "隐藏文件的元数据已损坏。".into(),
        (Lang::En, other) => other.to_string(),
        (Lang::Zh, other) => format!("处理失败：{other}"),
    }
}

// --- Painter primitives ------------------------------------------------------

fn paint_tracked(
    painter: &egui::Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    font_id: FontId,
    color: Color32,
    tracking: f32,
) {
    if tracking.abs() < f32::EPSILON {
        painter.text(pos, anchor, text, font_id, color);
        return;
    }
    let format = egui::TextFormat {
        font_id,
        color,
        extra_letter_spacing: tracking,
        ..Default::default()
    };
    let galley = painter.layout_job(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    ));
    let rect =
        anchor.align_size_within_rect(galley.size(), Rect::from_center_size(pos, Vec2::ZERO));
    painter.galley(rect.min, galley, color);
}

fn round_rect_outline(rect: Rect, radius: f32, step: f32) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    let (l, t, rg, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let mut pts = Vec::new();
    let line = |a: Pos2, b: Pos2, pts: &mut Vec<Pos2>| {
        let len = (b - a).length();
        let n = ((len / step.max(2.0)).ceil() as usize).max(1);
        for i in 0..n {
            pts.push(a + (b - a) * (i as f32 / n as f32));
        }
    };
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32, pts: &mut Vec<Pos2>| {
        let n = 7;
        for i in 0..=n {
            let a = a0 + (a1 - a0) * (i as f32 / n as f32);
            pts.push(pos2(cx + a.cos() * r, cy + a.sin() * r));
        }
    };
    use std::f32::consts::{FRAC_PI_2, PI};
    line(pos2(l + r, t), pos2(rg - r, t), &mut pts);
    arc(rg - r, t + r, -FRAC_PI_2, 0.0, &mut pts);
    line(pos2(rg, t + r), pos2(rg, b - r), &mut pts);
    arc(rg - r, b - r, 0.0, FRAC_PI_2, &mut pts);
    line(pos2(rg - r, b), pos2(l + r, b), &mut pts);
    arc(l + r, b - r, FRAC_PI_2, PI, &mut pts);
    line(pos2(l, b - r), pos2(l, t + r), &mut pts);
    arc(l + r, t + r, PI, PI + FRAC_PI_2, &mut pts);
    pts
}

fn paint_dashed_round_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let pts = round_rect_outline(rect, radius, 5.0);
    let period = (dash + gap).max(1.0);
    let mut dist = 0.0f32;
    for (i, w) in pts.windows(2).enumerate() {
        let a = w[0];
        let b = w[1];
        let len = (b - a).length();
        if len <= 1e-4 {
            continue;
        }
        let mut pos = 0.0f32;
        while pos < len - 1e-4 {
            let phase = dist % period;
            if phase < dash {
                let take = (dash - phase).min(len - pos);
                let p0 = a + (b - a) * (pos / len);
                let p1 = a + (b - a) * ((pos + take) / len);
                painter.line_segment([p0, p1], stroke);
                pos += take;
                dist += take;
            } else {
                let skip = (period - phase).min(len - pos);
                pos += skip;
                dist += skip;
            }
        }
        if i + 1 == pts.len() - 1 {
            break;
        }
    }
}

fn paint_brand_mark(painter: &egui::Painter, center: Pos2, r: f32) {
    painter.circle_filled(center, r * 1.42, with_alpha(ACCENT, 12));
    painter.circle_filled(center, r * 1.14, with_alpha(ACCENT, 16));
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::TAU / 6.0 + 0.42;
        let c = center + vec2(a.cos(), a.sin()) * (r * 0.56);
        let color = if k % 2 == 0 { ACCENT } else { VIOLET };
        painter.circle_filled(c, r * 0.28, with_alpha(color, 160));
    }
    painter.circle_filled(center, r * 0.44, Color32::from_rgb(0xFF, 0xF3, 0xE2));
    painter.circle_filled(
        center + vec2(-r * 0.13, -r * 0.14),
        r * 0.14,
        with_alpha(Color32::WHITE, 230),
    );
    painter.circle_stroke(center, r * 0.73, Stroke::new(1.0, with_alpha(ACCENT, 46)));
}

fn paint_sparkle(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let main = Stroke::new(1.45, color);
    painter.line_segment(
        [center + vec2(0.0, -radius), center + vec2(0.0, radius)],
        main,
    );
    painter.line_segment(
        [center + vec2(-radius, 0.0), center + vec2(radius, 0.0)],
        main,
    );
    let d = radius * 0.42;
    let diag = Stroke::new(0.9, with_alpha(color, color.a().saturating_sub(80)));
    painter.line_segment([center + vec2(-d, -d), center + vec2(d, d)], diag);
    painter.line_segment([center + vec2(-d, d), center + vec2(d, -d)], diag);
    painter.circle_filled(center, radius * 0.26, color);
}

fn paint_doc_icon(painter: &egui::Painter, rect: Rect, color: Color32, image: bool) {
    painter.rect_filled(rect, CornerRadius::same(11), with_alpha(color, 22));
    painter.rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0, with_alpha(color, 64)),
        StrokeKind::Inside,
    );
    let c = rect.center();
    let stroke = Stroke::new(1.5, color);
    if image {
        let r = Rect::from_center_size(c + vec2(0.0, 0.5), vec2(15.0, 12.0));
        painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
        painter.circle_filled(pos2(r.left() + 4.2, r.top() + 3.8), 1.5, color);
        painter.line_segment(
            [
                pos2(r.left() + 2.2, r.bottom() - 2.6),
                pos2(r.left() + 6.0, r.top() + 7.4),
            ],
            stroke,
        );
        painter.line_segment(
            [
                pos2(r.left() + 6.0, r.top() + 7.4),
                pos2(r.right() - 2.4, r.bottom() - 2.6),
            ],
            stroke,
        );
    } else {
        let r = Rect::from_center_size(c + vec2(0.0, 0.5), vec2(12.0, 15.0));
        painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
        painter.line_segment(
            [
                pos2(r.left() + 3.0, c.y - 2.0),
                pos2(r.right() - 3.0, c.y - 2.0),
            ],
            Stroke::new(1.2, color),
        );
        painter.line_segment(
            [
                pos2(r.left() + 3.0, c.y + 2.0),
                pos2(r.right() - 4.5, c.y + 2.0),
            ],
            Stroke::new(1.2, color),
        );
    }
}

fn paint_spinner(painter: &egui::Painter, center: Pos2, radius: f32, time: f64, color: Color32) {
    let phase = (time * 7.0) as f32;
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::TAU / 8.0 + phase;
        let dir = vec2(a.cos(), a.sin());
        let alpha = 40u8.saturating_add(((k as f32 / 8.0) * 200.0) as u8);
        painter.circle_filled(center + dir * radius, 1.45, with_alpha(color, alpha));
    }
}

fn paint_lock(painter: &egui::Painter, center: Pos2, color: Color32) {
    let body = Rect::from_center_size(center + vec2(0.0, 1.5), vec2(9.0, 7.0));
    painter.rect_stroke(
        body,
        CornerRadius::same(2),
        Stroke::new(1.2, color),
        StrokeKind::Inside,
    );
    let arc_center = center + vec2(0.0, -2.0);
    let mut prev: Option<Pos2> = None;
    for i in 0..=8 {
        let a = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / 8.0);
        let p = arc_center + vec2(a.cos() * 3.1, a.sin() * 3.1);
        if let Some(pp) = prev {
            painter.line_segment([pp, p], Stroke::new(1.3, color));
        }
        prev = Some(p);
    }
}

fn paint_check_badge(painter: &egui::Painter, center: Pos2, radius: f32) {
    painter.circle_filled(center, radius, ACCENT);
    let s = radius * 0.48;
    painter.line_segment(
        [center + vec2(-s, 0.0), center + vec2(-s * 0.15, s * 0.8)],
        Stroke::new(1.6, ACCENT_INK),
    );
    painter.line_segment(
        [
            center + vec2(-s * 0.15, s * 0.8),
            center + vec2(s, -s * 0.7),
        ],
        Stroke::new(1.6, ACCENT_INK),
    );
}

fn content_metrics(avail: f32) -> (f32, f32) {
    let edge = if avail < 640.0 { 16.0 } else { EDGE_PAD };
    let usable = (avail - edge * 2.0).max(0.0);
    let content_w = usable.min(CONTENT_MAX);
    let pad = edge + ((usable - content_w) * 0.5).max(0.0);
    (content_w, pad)
}

// --- Custom controls ---------------------------------------------------------

fn primary_button(
    ui: &mut Ui,
    ctx: &egui::Context,
    label: &str,
    height: f32,
    busy: bool,
    enabled: bool,
    id_salt: &'static str,
) -> Response {
    let width = ui.available_width();
    let clickable = (enabled && !busy) || busy;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, height),
        if clickable {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = ctx.animate_bool_with_time(
        Id::unique(("primary-hover", id_salt)),
        resp.hovered() && clickable && !busy,
        0.12,
    );
    let pressed = resp.is_pointer_button_down_on() && clickable && !busy;
    let p = ui.painter();
    let draw = if pressed {
        rect.translate(vec2(0.0, 1.0))
    } else {
        rect
    };
    let r = CornerRadius::same(14);
    if clickable {
        p.rect_filled(
            rect.translate(vec2(0.0, 5.0)).expand(1.5),
            r,
            with_alpha(ACCENT, if busy { 30 } else { 34 }),
        );
        p.rect_filled(
            rect.translate(vec2(0.0, 2.0)),
            r,
            Color32::from_black_alpha(70),
        );
    }
    let base = if clickable {
        ACCENT
    } else {
        Color32::from_rgb(0x25, 0x2F, 0x47)
    };
    let fill = if clickable {
        mix_color(base, ACCENT_BRIGHT, hover * 0.75)
    } else {
        base
    };
    p.rect_filled(draw, r, fill);
    if clickable {
        let sheen = Rect::from_min_max(
            draw.min + vec2(12.0, 4.0),
            pos2(draw.max.x - 12.0, draw.min.y + height * 0.46),
        );
        p.rect_filled(sheen, CornerRadius::same(9), with_alpha(Color32::WHITE, 34));
        if !busy {
            let bottom = Rect::from_min_max(
                pos2(draw.left() + 12.0, draw.bottom() - height * 0.30),
                draw.max - vec2(12.0, 4.0),
            );
            p.rect_filled(bottom, CornerRadius::same(9), with_alpha(ACCENT_INK, 18));
        }
    }
    let ink = if clickable { ACCENT_INK } else { FAINT };
    let font = fid_strong(14.2);
    let galley = p.layout_no_wrap(label.to_owned(), font, ink);
    if busy {
        let total = galley.size().x + 24.0;
        let start_x = draw.center().x - total * 0.5;
        let time = ui.input(|i| i.time);
        paint_spinner(
            p,
            pos2(start_x + 8.0, draw.center().y),
            7.0,
            time,
            ACCENT_INK,
        );
        p.galley(
            pos2(start_x + 24.0, draw.center().y - galley.size().y * 0.5),
            galley,
            ink,
        );
    } else if clickable {
        let icon_w = 20.0;
        let total = galley.size().x + icon_w;
        let start_x = draw.center().x - total * 0.5;
        paint_sparkle(p, pos2(start_x + 6.0, draw.center().y), 5.6, ink);
        p.galley(
            pos2(start_x + icon_w, draw.center().y - galley.size().y * 0.5),
            galley,
            ink,
        );
    } else {
        p.galley(
            pos2(
                draw.center().x - galley.size().x * 0.5,
                draw.center().y - galley.size().y * 0.5,
            ),
            galley,
            ink,
        );
    }
    if resp.hovered() && clickable {
        ctx.set_cursor_icon(if busy {
            CursorIcon::Progress
        } else {
            CursorIcon::PointingHand
        });
    }
    resp
}

fn ghost_button(
    ui: &mut Ui,
    ctx: &egui::Context,
    label: &str,
    width: f32,
    height: f32,
    enabled: bool,
    id_salt: &'static str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = ctx.animate_bool_with_time(
        Id::unique(("ghost-hover", id_salt)),
        resp.hovered() && enabled,
        0.12,
    );
    let p = ui.painter();
    let fill = mix_color(
        Color32::TRANSPARENT,
        CARD_SOFT,
        if enabled { 1.0 } else { 0.35 },
    );
    let _ = fill;
    let bg = if enabled {
        mix_color(
            Color32::from_rgba_unmultiplied(12, 16, 34, 70),
            with_alpha(ACCENT, 22),
            hover,
        )
    } else {
        Color32::from_rgba_unmultiplied(12, 16, 34, 35)
    };
    let border = if enabled {
        mix_color(BORDER, ACCENT, hover * 0.7)
    } else {
        with_alpha(BORDER, 120)
    };
    p.rect_filled(rect, CornerRadius::same(13), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let color = if !enabled {
        FAINT
    } else if hover > 0.0 {
        mix_color(TEXT_SOFT, ACCENT, hover)
    } else {
        TEXT_SOFT
    };
    let galley = p.layout_no_wrap(label.to_owned(), fid_strong(12.2), color);
    p.galley(
        pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        color,
    );
    if resp.hovered() && enabled {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn card(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(20.0)
        .inner_margin(Margin::same(12))
        .shadow(style::shadow([0, 14], 34, 0, Color32::from_black_alpha(82)))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 5.0);
            contents(ui);
        });
}

fn card_title(ui: &mut Ui, lang: Lang, step: &str, en: &str, zh: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let font = fid_mono(9.4);
        let galley = ui.painter().layout_no_wrap(step.to_owned(), font, ACCENT);
        let (rect, _) = ui.allocate_exact_size(vec2(galley.size().x + 13.0, 19.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(6), with_alpha(ACCENT, 18));
        p.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, with_alpha(ACCENT, 64)),
            StrokeKind::Inside,
        );
        p.galley(
            pos2(
                rect.center().x - galley.size().x * 0.5,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            ACCENT,
        );
        ui.label(
            RichText::new(pick(lang, en, zh))
                .font(fid_strong(10.8))
                .color(TEXT_SOFT)
                .extra_letter_spacing(if lang == Lang::En { 1.25 } else { 0.7 }),
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn headline(
    ui: &mut Ui,
    lang: Lang,
    eyebrow_en: &str,
    eyebrow_zh: &str,
    lead_en: &str,
    accent_en: &str,
    lead_zh: &str,
    accent_zh: &str,
    sub_en: &str,
    sub_zh: &str,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        paint_sparkle(ui.painter(), rect.center(), 5.2, GOLD);
        ui.label(
            RichText::new(pick(lang, eyebrow_en, eyebrow_zh))
                .font(fid_strong(9.3))
                .color(GOLD)
                .extra_letter_spacing(if lang == Lang::En { 1.7 } else { 1.0 }),
        );
    });
    ui.add_space(3.0);

    let (lead, accent) = match lang {
        Lang::En => (lead_en, accent_en),
        Lang::Zh => (lead_zh, accent_zh),
    };
    let font_id = fid_display(29.0);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    job.append(
        lead,
        0.0,
        egui::TextFormat {
            font_id: font_id.clone(),
            color: TEXT,
            ..Default::default()
        },
    );
    job.append(
        accent,
        0.0,
        egui::TextFormat {
            font_id,
            color: CHAMPAGNE,
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(rect.min, galley, TEXT);

    ui.add_space(1.0);
    ui.add(
        Label::new(
            RichText::new(pick(lang, sub_en, sub_zh))
                .font(fid_body(12.2))
                .color(MUTED),
        )
        .wrap(),
    );
}

fn error_banner(ui: &mut Ui, text: &str) {
    let avail = ui.available_width();
    let font = fid_body(12.3);
    let galley = ui
        .painter()
        .layout(text.to_owned(), font, DANGER_TEXT, (avail - 62.0).max(90.0));
    let height = galley.size().y.max(18.0) + 22.0;
    let (rect, _) = ui.allocate_exact_size(vec2(avail, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(13), DANGER_BG);
    p.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0, DANGER_BORDER),
        StrokeKind::Inside,
    );
    let ic = pos2(rect.left() + 18.0, rect.center().y);
    p.circle_stroke(ic, 7.0, Stroke::new(1.3, DANGER_TEXT));
    p.line_segment(
        [ic + vec2(0.0, -3.4), ic + vec2(0.0, 0.7)],
        Stroke::new(1.4, DANGER_TEXT),
    );
    p.circle_filled(ic + vec2(0.0, 3.4), 1.0, DANGER_TEXT);
    p.galley(
        pos2(rect.left() + 34.0, rect.top() + 11.0),
        galley,
        DANGER_TEXT,
    );
}

fn helper_row(ui: &mut Ui, text: &str, tone: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let p = ui.painter();
    paint_lock(p, pos2(rect.left() + 7.0, rect.center().y), tone);
    let clipped = p.with_clip_rect(Rect::from_min_max(
        pos2(rect.left() + 19.0, rect.top()),
        rect.max,
    ));
    clipped.text(
        pos2(rect.left() + 19.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        fid_body(11.2),
        MUTED,
    );
}

/// Returns true when the password text changed.
fn password_field(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    show: &mut bool,
    enabled: bool,
    lang: Lang,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(rect, CornerRadius::same(13), INPUT);
    // Inner hairline gives the field a recessed, tactile feel.
    p.rect_stroke(
        rect.shrink(1.0),
        CornerRadius::same(12),
        Stroke::new(1.0, with_alpha(Color32::WHITE, 10)),
        StrokeKind::Inside,
    );

    let toggle_w = 52.0;
    let edit_rect = Rect::from_min_max(
        pos2(rect.left() + 12.0, rect.top() + 6.0),
        pos2(rect.right() - toggle_w - 3.0, rect.bottom() - 6.0),
    );
    let hint_rich = RichText::new(hint).font(fid_body(12.5)).color(FAINT);
    let edit = TextEdit::singleline(value)
        .password(!*show)
        .hint_text(hint_rich)
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .align(Align2::LEFT_CENTER)
        .desired_width(edit_rect.width())
        .interactive(enabled);
    let resp = ui.put(edit_rect, edit);

    let t_rect = Rect::from_min_max(
        pos2(rect.right() - toggle_w - 3.0, rect.top() + 5.0),
        pos2(rect.right() - 5.0, rect.bottom() - 5.0),
    );
    let t_resp = ui.interact(
        t_rect,
        Id::unique((ui.scope_id(), "pw-toggle")),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if t_resp.clicked() && enabled {
        *show = !*show;
    }
    let focused = resp.has_focus();
    let hovered = resp.hovered() || t_resp.hovered();
    let border = if focused {
        with_alpha(ACCENT, 235)
    } else if hovered {
        BORDER_HOVER
    } else {
        BORDER
    };
    p.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(if focused { 1.25 } else { 1.0 }, border),
        StrokeKind::Inside,
    );
    let toggle_label = if *show {
        pick(lang, "Hide", "隐藏")
    } else {
        pick(lang, "Show", "显示")
    };
    if t_resp.hovered() && enabled {
        p.rect_filled(t_rect, CornerRadius::same(8), with_alpha(ACCENT, 18));
    }
    p.text(
        t_rect.center(),
        Align2::CENTER_CENTER,
        toggle_label,
        fid_strong(10.8),
        if t_resp.hovered() && enabled {
            ACCENT
        } else {
            MUTED
        },
    );
    if t_resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.changed()
}

fn file_drop_zone(
    ui: &mut Ui,
    ctx: &egui::Context,
    title: &str,
    sub: &str,
    image_icon: bool,
    enabled: bool,
    id_salt: &'static str,
) -> bool {
    let avail = ui.available_width();
    let h = 72.0;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(avail, h),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = ctx.animate_bool_with_time(
        Id::unique(("dropzone-hover", id_salt)),
        resp.hovered() && enabled,
        0.14,
    );
    let p = ui.painter();
    if hover > 0.02 {
        p.rect_filled(
            rect.expand(1.5),
            CornerRadius::same(15),
            with_alpha(ACCENT, (hover * 14.0) as u8),
        );
    }
    let bg = mix_color(INPUT, Color32::from_rgb(0x0C, 0x15, 0x2C), hover * 0.8);
    p.rect_filled(rect, CornerRadius::same(14), bg);
    let border_color = mix_color(BORDER_HOVER, ACCENT, hover * 0.85);
    paint_dashed_round_rect(
        p,
        rect.shrink(0.6),
        14.0,
        Stroke::new(1.2, border_color),
        6.0,
        4.0,
    );
    let icon_rect =
        Rect::from_center_size(pos2(rect.center().x, rect.top() + 19.0), vec2(25.0, 25.0));
    paint_doc_icon(
        p,
        icon_rect,
        mix_color(ACCENT, TEXT, hover * 0.25),
        image_icon,
    );
    p.text(
        pos2(rect.center().x, rect.top() + 42.5),
        Align2::CENTER_CENTER,
        title,
        fid_strong(12.6),
        if hover > 0.2 { TEXT } else { TEXT_SOFT },
    );
    p.text(
        pos2(rect.center().x, rect.top() + 58.0),
        Align2::CENTER_CENTER,
        sub,
        fid_body(10.4),
        MUTED,
    );
    if resp.hovered() && enabled {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked() && enabled
}

#[allow(clippy::too_many_arguments)]
fn selected_file_row(
    ui: &mut Ui,
    ctx: &egui::Context,
    name: &str,
    size: usize,
    action_label: &str,
    image_icon: bool,
    lang: Lang,
    enabled: bool,
    id_salt: &'static str,
) -> bool {
    let avail = ui.available_width();
    let h = 54.0;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(avail, h),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hover = ctx.animate_bool_with_time(
        Id::unique(("file-row-hover", id_salt)),
        resp.hovered() && enabled,
        0.12,
    );
    let p = ui.painter();
    let bg = mix_color(
        INPUT,
        Color32::from_rgb(0x0E, 0x17, 0x30),
        0.45 + 0.5 * hover,
    );
    let border = mix_color(BORDER, ACCENT, hover * 0.55);
    p.rect_filled(rect, CornerRadius::same(13), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 27.0, rect.center().y), vec2(32.0, 32.0));
    paint_doc_icon(p, icon_rect, ACCENT, image_icon);

    let action_galley = p.layout_no_wrap(action_label.to_owned(), fid_strong(10.6), ACCENT);
    let pill_w = action_galley.size().x + 19.0;
    let pill_rect = Rect::from_center_size(
        pos2(rect.right() - 11.0 - pill_w * 0.5, rect.center().y),
        vec2(pill_w, 25.0),
    );
    p.rect_filled(
        pill_rect,
        CornerRadius::same(99),
        with_alpha(ACCENT, if hover > 0.5 { 42 } else { 20 }),
    );
    p.rect_stroke(
        pill_rect,
        CornerRadius::same(99),
        Stroke::new(1.0, with_alpha(ACCENT, if hover > 0.5 { 140 } else { 76 })),
        StrokeKind::Inside,
    );
    p.galley(
        pos2(
            pill_rect.center().x - action_galley.size().x * 0.5,
            pill_rect.center().y - action_galley.size().y * 0.5,
        ),
        action_galley,
        ACCENT,
    );

    let clip = Rect::from_min_max(
        pos2(rect.left() + 49.0, rect.top()),
        pos2(pill_rect.left() - 8.0, rect.bottom()),
    );
    let cp = p.with_clip_rect(clip);
    let text_w = (clip.width() - 6.0).max(40.0);
    let shown = fit_middle(name, 12.7, text_w);
    cp.text(
        pos2(rect.left() + 51.0, rect.center().y - 8.5),
        Align2::LEFT_CENTER,
        shown,
        fid_strong(12.7),
        TEXT,
    );
    let meta = format!(
        "{} · {}",
        human_bytes(size),
        pick(lang, "stays on this device", "仅在本机处理")
    );
    cp.text(
        pos2(rect.left() + 51.0, rect.center().y + 9.5),
        Align2::LEFT_CENTER,
        meta,
        fid_body(10.4),
        MUTED,
    );
    if resp.hovered() && enabled {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    resp.clicked() && enabled
}

fn theme_chips(
    ui: &mut Ui,
    ctx: &egui::Context,
    lang: Lang,
    selected: Theme,
    enabled: bool,
) -> Option<Theme> {
    let avail = ui.available_width();
    let gap = 8.0;
    let w = ((avail - gap * 3.0) / 4.0).floor().max(60.0);
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for theme in Theme::ALL {
            let is_selected = theme == selected;
            let (rect, resp) = ui.allocate_exact_size(
                vec2(w, 82.0),
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let hover = ctx.animate_bool_with_time(
                Id::unique(("theme-hover", theme.id())),
                resp.hovered() && enabled,
                0.12,
            );
            let p = ui.painter();
            if is_selected {
                p.rect_filled(
                    rect.translate(vec2(0.0, 2.5)).expand(1.0),
                    CornerRadius::same(14),
                    with_alpha(ACCENT, 20),
                );
            }
            let bg = if is_selected {
                Color32::from_rgb(0x14, 0x1F, 0x39)
            } else {
                mix_color(CARD_SOFT, Color32::from_rgb(0x13, 0x1A, 0x33), hover)
            };
            let border = if is_selected {
                ACCENT
            } else {
                mix_color(BORDER, BORDER_HOVER, hover)
            };
            p.rect_filled(rect, CornerRadius::same(14), bg);
            p.rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(if is_selected { 1.35 } else { 1.0 }, border),
                StrokeKind::Inside,
            );

            // A miniature Lumen Bloom for each palette.
            let sw = theme.swatches();
            let swatch = Rect::from_min_size(rect.min + vec2(7.0, 6.0), vec2(w - 14.0, 38.0));
            p.rect_filled(swatch, CornerRadius::same(9), style::rgba(sw[0], 255));
            let sc = swatch.center();
            p.circle_filled(sc, 18.5, style::rgba(sw[1], 70));
            p.circle_filled(sc + vec2(w * 0.09, 1.0), 13.0, style::rgba(sw[1], 100));
            let pr = 9.2f32;
            for k in 0..6u8 {
                let a = k as f32 * std::f32::consts::TAU / 6.0 + 0.52;
                let c = sc + vec2(a.cos(), a.sin()) * pr;
                let col = if k % 2 == 0 { sw[1] } else { sw[2] };
                p.circle_filled(c, 5.6, style::rgba(col, 225));
            }
            p.circle_filled(sc, 5.2, style::rgba(sw[3], 250));
            p.circle_filled(sc + vec2(-1.7, -1.9), 1.7, with_alpha(Color32::WHITE, 225));

            if is_selected {
                paint_check_badge(p, pos2(swatch.right() - 8.0, swatch.top() + 8.0), 6.5);
            }

            p.text(
                pos2(rect.center().x, rect.top() + 57.5),
                Align2::CENTER_CENTER,
                theme.name(),
                fid_strong(11.4),
                if is_selected { TEXT } else { TEXT_SOFT },
            );
            p.text(
                pos2(rect.center().x, rect.top() + 71.5),
                Align2::CENTER_CENTER,
                theme_tagline(lang, theme),
                fid_body(9.2),
                MUTED,
            );
            if resp.hovered() && enabled {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() && enabled && !is_selected {
                clicked = Some(theme);
            }
        }
    });
    clicked
}

fn fidelity_selector(
    ui: &mut Ui,
    ctx: &egui::Context,
    lang: Lang,
    selected: Fidelity,
    enabled: bool,
) -> Option<Fidelity> {
    let avail = ui.available_width();
    let gap = 7.0;
    let cell_w = ((avail - gap * 2.0) / 3.0).floor();
    let h = 42.0;
    let (row_rect, _) = ui.allocate_exact_size(vec2(avail, h), Sense::hover());
    let mut clicked = None;
    for (i, fidelity) in Fidelity::ALL.into_iter().enumerate() {
        let x0 = row_rect.left() + i as f32 * (cell_w + gap);
        let rect = Rect::from_min_size(pos2(x0, row_rect.top()), vec2(cell_w, h));
        let id = Id::unique(("fidelity-cell", fidelity.bits()));
        let resp = ui.interact(
            rect,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let is_selected = fidelity == selected;
        let hover = ctx.animate_bool_with_time(id.with("hover"), resp.hovered() && enabled, 0.12);
        let p = ui.painter();
        let bg = if is_selected {
            ACCENT_DIM
        } else {
            mix_color(CARD_SOFT, Color32::from_rgb(0x13, 0x1A, 0x33), hover)
        };
        let border = if is_selected {
            with_alpha(ACCENT, 210)
        } else {
            mix_color(BORDER, BORDER_HOVER, hover)
        };
        p.rect_filled(rect, CornerRadius::same(12), bg);
        p.rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(if is_selected { 1.25 } else { 1.0 }, border),
            StrokeKind::Inside,
        );
        p.text(
            pos2(rect.center().x, rect.center().y - 6.8),
            Align2::CENTER_CENTER,
            fidelity_name(lang, fidelity),
            fid_strong(11.4),
            if is_selected { TEXT } else { TEXT_SOFT },
        );
        p.text(
            pos2(rect.center().x, rect.center().y + 7.8),
            Align2::CENTER_CENTER,
            format!("{} bit", fidelity.bits()),
            fid_mono(9.2),
            if is_selected { ACCENT } else { MUTED },
        );
        if resp.hovered() && enabled {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() && enabled && !is_selected {
            clicked = Some(fidelity);
        }
    }
    clicked
}

// --- Root layout -------------------------------------------------------------

impl VersteckenApp {
    pub(crate) fn ui_root(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        self.draw_header(ui, ctx);
        ScrollArea::vertical()
            .id_salt("verstecken-main-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail = ui.available_width();
                let (content_w, pad) = content_metrics(avail);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(pad);
                    ui.allocate_ui_with_layout(
                        vec2(content_w, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(content_w);
                            ui.add_space(10.0);
                            if content_w >= WIDE_BREAKPOINT {
                                let gallery_w = (content_w - LEFT_W - LEFT_GAP).max(320.0);
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.allocate_ui_with_layout(
                                        vec2(LEFT_W, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(LEFT_W);
                                            self.left_column(ui, ctx);
                                        },
                                    );
                                    ui.add_space(LEFT_GAP);
                                    ui.allocate_ui_with_layout(
                                        vec2(gallery_w, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(gallery_w);
                                            self.gallery_column(ui, ctx, gallery_w);
                                        },
                                    );
                                });
                            } else {
                                // Stacked layout: keep the controls readable instead of
                                // stretching them across a tablet-width viewport.
                                let controls_w = content_w.min(560.0);
                                let controls_pad = ((content_w - controls_w) * 0.5).max(0.0);
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(controls_pad);
                                    ui.allocate_ui_with_layout(
                                        vec2(controls_w, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(controls_w);
                                            self.left_column(ui, ctx);
                                        },
                                    );
                                });
                                ui.add_space(22.0);
                                self.gallery_column(ui, ctx, content_w);
                            }
                            ui.add_space(26.0);
                            self.draw_footer(ui);
                            ui.add_space(26.0);
                        },
                    );
                });
            });

        self.draw_toast(ctx);
        self.draw_drop_overlay(ctx);
    }

    fn draw_footer(&self, ui: &mut Ui) {
        let text = pick(
            self.lang,
            concat!(
                "Locally processed  ·  lossless PNG only  ·  Verstecken v",
                env!("CARGO_PKG_VERSION")
            ),
            concat!(
                "全程本地处理  ·  仅支持无损 PNG  ·  Verstecken v",
                env!("CARGO_PKG_VERSION")
            ),
        );
        let avail = ui.available_width();
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_owned(), fid_body(10.4), FAINT);
        let (rect, _) = ui.allocate_exact_size(vec2(avail, 18.0), Sense::hover());
        let p = ui.painter();
        let x = rect.center().x - (galley.size().x + 16.0) * 0.5;
        paint_sparkle(
            p,
            pos2(x + 4.5, rect.center().y),
            4.0,
            with_alpha(GOLD, 170),
        );
        p.galley(
            pos2(x + 16.0, rect.center().y - galley.size().y * 0.5),
            galley,
            FAINT,
        );
    }

    fn draw_header(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let avail = ui.available_width();
        let (content_w, pad) = content_metrics(avail);
        let (rect, _) = ui.allocate_exact_size(vec2(avail, HEADER_H), Sense::hover());
        let p = ui.painter().clone();
        let x0 = rect.left() + pad;
        let x1 = rect.right() - pad;
        let cy = rect.center().y;
        let compact = content_w < 620.0;

        // Brand.
        paint_brand_mark(&p, pos2(x0 + 19.0, cy), 19.0);
        let word_size = if compact { 18.0 } else { 22.5 };
        paint_tracked(
            &p,
            pos2(x0 + 47.0, if compact { cy } else { cy - 8.0 }),
            Align2::LEFT_CENTER,
            "VERSTECKEN",
            fid_display(word_size),
            TEXT,
            if compact { 1.7 } else { 2.5 },
        );
        if !compact {
            paint_tracked(
                &p,
                pos2(x0 + 50.0, cy + 14.0),
                Align2::LEFT_CENTER,
                pick(self.lang, "FILES, KEPT IN LIGHT", "把文件，藏进光里"),
                fid_body(9.8),
                MUTED,
                if self.lang == Lang::En { 1.15 } else { 0.8 },
            );
        }

        // Language switch (far right).
        let lang_w = if compact { 72.0 } else { 86.0 };
        let lang_rect = Rect::from_min_size(pos2(x1 - lang_w, cy - 17.0), vec2(lang_w, 34.0));
        self.draw_lang_switch(ui, ctx, &p, lang_rect, compact);

        // Hide / Reveal tabs (left of language switch).
        let tabs_w = if compact { 156.0 } else { 224.0 };
        let tabs_rect = Rect::from_min_size(
            pos2(lang_rect.left() - 12.0 - tabs_w, cy - 20.0),
            vec2(tabs_w, 40.0),
        );
        self.draw_tabs(ui, ctx, &p, tabs_rect, compact);

        // Hairline under the header.
        p.hline(
            rect.x_range(),
            rect.bottom() - 0.5,
            Stroke::new(1.0, with_alpha(BORDER, 180)),
        );
    }

    fn draw_lang_switch(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        p: &egui::Painter,
        rect: Rect,
        compact: bool,
    ) {
        p.rect_filled(rect, CornerRadius::same(99), with_alpha(INPUT, 185));
        p.rect_stroke(
            rect,
            CornerRadius::same(99),
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        let half = rect.width() * 0.5;
        let en_rect = Rect::from_min_size(rect.min, vec2(half, rect.height()));
        let zh_rect = Rect::from_min_size(
            pos2(rect.left() + half, rect.top()),
            vec2(half, rect.height()),
        );
        let en_resp = ui.interact(en_rect, Id::unique("lang-en"), Sense::click());
        let zh_resp = ui.interact(zh_rect, Id::unique("lang-zh"), Sense::click());
        if en_resp.clicked() && self.lang != Lang::En {
            self.lang = Lang::En;
        }
        if zh_resp.clicked() && self.lang != Lang::Zh {
            self.lang = Lang::Zh;
        }
        let active = match self.lang {
            Lang::En => en_rect,
            Lang::Zh => zh_rect,
        };
        p.rect_filled(
            active.shrink(3.0),
            CornerRadius::same(99),
            with_alpha(ACCENT, 30),
        );
        p.text(
            en_rect.center(),
            Align2::CENTER_CENTER,
            "EN",
            fid_strong(if compact { 10.2 } else { 10.8 }),
            if self.lang == Lang::En { ACCENT } else { MUTED },
        );
        p.text(
            zh_rect.center(),
            Align2::CENTER_CENTER,
            "中文",
            fid_strong(if compact { 10.2 } else { 10.8 }),
            if self.lang == Lang::Zh { ACCENT } else { MUTED },
        );
        let over_inactive = (en_resp.hovered() && self.lang != Lang::En)
            || (zh_resp.hovered() && self.lang != Lang::Zh);
        if over_inactive {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn draw_tabs(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        p: &egui::Painter,
        rect: Rect,
        compact: bool,
    ) {
        p.rect_filled(rect, CornerRadius::same(99), with_alpha(INPUT, 205));
        p.rect_stroke(
            rect,
            CornerRadius::same(99),
            Stroke::new(1.0, BORDER),
            StrokeKind::Inside,
        );
        let inner = rect.shrink(4.0);
        let half = inner.width() * 0.5;
        let hide_rect = Rect::from_min_size(inner.min, vec2(half, inner.height()));
        let reveal_rect = Rect::from_min_size(
            pos2(inner.left() + half, inner.top()),
            vec2(half, inner.height()),
        );
        let hide_resp = ui.interact(hide_rect, Id::unique("tab-hide"), Sense::click());
        let reveal_resp = ui.interact(reveal_rect, Id::unique("tab-reveal"), Sense::click());
        if hide_resp.clicked() && self.tab != Tab::Hide {
            self.tab = Tab::Hide;
        }
        if reveal_resp.clicked() && self.tab != Tab::Reveal {
            self.tab = Tab::Reveal;
        }
        let idle_hover_hide = ctx.animate_bool_with_time(
            Id::unique("tab-idle-hover-hide"),
            hide_resp.hovered() && self.tab != Tab::Hide,
            0.12,
        );
        let idle_hover_reveal = ctx.animate_bool_with_time(
            Id::unique("tab-idle-hover-reveal"),
            reveal_resp.hovered() && self.tab != Tab::Reveal,
            0.12,
        );
        if idle_hover_hide > 0.01 {
            p.rect_filled(
                hide_rect,
                CornerRadius::same(99),
                with_alpha(TEXT, (idle_hover_hide * 15.0) as u8),
            );
        }
        if idle_hover_reveal > 0.01 {
            p.rect_filled(
                reveal_rect,
                CornerRadius::same(99),
                with_alpha(TEXT, (idle_hover_reveal * 15.0) as u8),
            );
        }
        let target_x = if self.tab == Tab::Hide {
            hide_rect.left()
        } else {
            reveal_rect.left()
        };
        let anim_x = ctx.animate_value_with_time(Id::unique("tab-pill-x"), target_x, 0.16);
        let pill = Rect::from_min_size(pos2(anim_x, inner.top()), vec2(half, inner.height()));
        p.rect_filled(
            pill.expand(1.8),
            CornerRadius::same(99),
            with_alpha(GOLD, 15),
        );
        p.rect_filled(
            pill,
            CornerRadius::same(99),
            Color32::from_rgb(0xF3, 0xE7, 0xD2),
        );
        let sheen = Rect::from_min_max(
            pill.min + vec2(10.0, 2.5),
            pos2(pill.max.x - 10.0, pill.center().y),
        );
        p.rect_filled(
            sheen,
            CornerRadius::same(99),
            with_alpha(Color32::WHITE, 44),
        );

        let font = fid_strong(if compact { 12.0 } else { 12.8 });
        p.text(
            hide_rect.center(),
            Align2::CENTER_CENTER,
            pick(self.lang, "Hide", "藏入"),
            font.clone(),
            if self.tab == Tab::Hide {
                CHAMPAGNE_INK
            } else {
                TEXT_SOFT
            },
        );
        p.text(
            reveal_rect.center(),
            Align2::CENTER_CENTER,
            pick(self.lang, "Reveal", "取出"),
            font,
            if self.tab == Tab::Reveal {
                CHAMPAGNE_INK
            } else {
                TEXT_SOFT
            },
        );
        let hovering = (hide_resp.hovered() && self.tab != Tab::Hide)
            || (reveal_resp.hovered() && self.tab != Tab::Reveal);
        if hovering {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn draw_toast(&self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else {
            return;
        };
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::unique("verstecken-toast"),
        ));
        let color = match toast.kind {
            ToastKind::Info => ACCENT,
            ToastKind::Error => DANGER_TEXT,
        };
        let galley = painter.layout_no_wrap(toast.text.clone(), fid_strong(12.0), TEXT);
        let w = galley.size().x + 54.0;
        let h = 40.0;
        let rect =
            Rect::from_center_size(pos2(screen.center().x, screen.bottom() - 34.0), vec2(w, h));
        painter.rect_filled(
            rect.translate(vec2(0.0, 4.0)),
            CornerRadius::same(99),
            Color32::from_black_alpha(90),
        );
        painter.rect_filled(
            rect,
            CornerRadius::same(99),
            Color32::from_rgb(0x12, 0x18, 0x30),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(99),
            Stroke::new(1.0, with_alpha(color, 110)),
            StrokeKind::Inside,
        );
        painter.circle_filled(pos2(rect.left() + 20.0, rect.center().y), 3.5, color);
        painter.galley(
            pos2(rect.left() + 32.0, rect.center().y - galley.size().y * 0.5),
            galley,
            TEXT,
        );
    }

    fn draw_drop_overlay(&self, ctx: &egui::Context) {
        if VersteckenApp::is_web() {
            return;
        }
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let screen = ctx.content_rect();
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::unique("verstecken-drop"),
        ));
        p.rect_filled(
            screen,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(4, 6, 14, 214),
        );
        let card = Rect::from_center_size(
            screen.center(),
            vec2(460.0_f32.min(screen.width() - 40.0), 200.0),
        );
        p.rect_filled(
            card,
            CornerRadius::same(24),
            Color32::from_rgb(0x0E, 0x13, 0x29),
        );
        paint_dashed_round_rect(
            &p,
            card.shrink(1.0),
            24.0,
            Stroke::new(1.6, ACCENT),
            8.0,
            6.0,
        );
        let c = pos2(card.center().x, card.top() + 58.0);
        p.circle_filled(c, 26.0, with_alpha(ACCENT, 26));
        p.circle_stroke(c, 26.0, Stroke::new(1.2, with_alpha(ACCENT, 120)));
        let (title, sub) = match (self.lang, self.tab) {
            (Lang::En, Tab::Hide) => (
                "Drop to hide this file",
                "Release to weave it into a new artwork",
            ),
            (Lang::Zh, Tab::Hide) => ("松手，把文件藏进画里", "释放鼠标即可开始封存"),
            (Lang::En, Tab::Reveal) => (
                "Drop a Verstecken PNG to reveal",
                "Release to unlock its hidden file",
            ),
            (Lang::Zh, Tab::Reveal) => ("松手，读取这张 PNG", "释放鼠标即可尝试取出隐藏文件"),
        };
        p.text(
            pos2(card.center().x, card.top() + 112.0),
            Align2::CENTER_CENTER,
            title,
            fid_display(26.0),
            TEXT,
        );
        p.text(
            pos2(card.center().x, card.top() + 148.0),
            Align2::CENTER_CENTER,
            sub,
            fid_body(12.5),
            MUTED,
        );
    }

    // --- Left column ---------------------------------------------------------

    fn left_column(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        match self.tab {
            Tab::Hide => self.hide_controls(ui, ctx),
            Tab::Reveal => self.reveal_controls(ui, ctx),
        }
    }

    fn hide_controls(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let lang = self.lang;
        let enabled = !self.any_pending();
        ui.spacing_mut().item_spacing.y = 0.0;
        headline(
            ui,
            lang,
            "STEGANOGRAPHY, REFINED",
            "珠光隐写 · 本地完成",
            "Hide a file in ",
            "a work of art.",
            "把文件藏进",
            "一幅画里。",
            "Any file, woven into painted light. Only Verstecken can unlock it.",
            "任意文件织入珠光画作，只有 Verstecken 能取出。",
        );
        ui.add_space(9.0);

        // 01 — payload
        card(ui, |ui| {
            card_title(ui, lang, "01", "THE FILE", "选择文件");
            let picked = if let Some(payload) = &self.payload {
                let name = payload.name.clone();
                let size = payload.bytes.len();
                selected_file_row(
                    ui,
                    ctx,
                    &name,
                    size,
                    pick(lang, "Change", "更换"),
                    false,
                    lang,
                    enabled,
                    "payload-row",
                )
            } else {
                file_drop_zone(
                    ui,
                    ctx,
                    pick(lang, "Drop a file here, or browse", "拖入文件，或点击选择"),
                    pick(
                        lang,
                        "Any type · stays on this device",
                        "任意类型 · 仅在本机处理",
                    ),
                    false,
                    enabled,
                    "payload-zone",
                )
            };
            if picked {
                self.pick_payload(ctx);
            }
        });
        ui.add_space(7.0);

        // 02 — artwork
        card(ui, |ui| {
            card_title(ui, lang, "02", "THE ARTWORK", "画作主题");
            if let Some(theme) = theme_chips(ui, ctx, lang, self.theme, enabled) {
                self.theme = theme;
                self.clear_hide_error();
                self.clear_hide_result();
            }
            if let Some(fidelity) = fidelity_selector(ui, ctx, lang, self.fidelity, enabled) {
                self.fidelity = fidelity;
                self.clear_hide_error();
                self.clear_hide_result();
            }
            self.plan_strip(ui);
        });
        ui.add_space(7.0);

        // 03 — password
        card(ui, |ui| {
            card_title(ui, lang, "03", "THE LOCK", "密码保护");
            let changed = password_field(
                ui,
                &mut self.password,
                pick(lang, "Password (optional)", "密码（可选）"),
                &mut self.show_password,
                enabled,
                lang,
            );
            if changed {
                self.clear_hide_error();
                self.clear_hide_result();
            }
        });
        ui.add_space(8.0);

        let busy = self.active_pending() == Some(Pending::Encode);
        let can_seal = self.payload.is_some() && !self.any_pending();
        let label = if busy {
            pick(lang, "Painting & sealing…", "正在绘制并封存…")
        } else {
            pick(lang, "Seal inside artwork", "封入画作")
        };
        let resp = primary_button(ui, ctx, label, 46.0, busy, can_seal, "seal");
        if resp.clicked() && can_seal {
            self.start_encode(ctx);
        }
        if let Some(err) = &self.hide_error {
            ui.add_space(8.0);
            let text = error_text(lang, err);
            error_banner(ui, &text);
        }
        ui.add_space(5.0);
        if self.password.is_empty() {
            helper_row(
                ui,
                pick(
                    lang,
                    "Hidden + checksummed, not encrypted. Add a password to encrypt.",
                    "仅隐藏并校验，未加密；设置密码即可加密。",
                ),
                GOLD,
            );
        } else {
            helper_row(
                ui,
                pick(
                    lang,
                    "Encrypted with XChaCha20-Poly1305 · Argon2id key",
                    "XChaCha20-Poly1305 加密 · Argon2id 派生密钥",
                ),
                ACCENT,
            );
        }
    }

    fn plan_strip(&self, ui: &mut Ui) {
        let lang = self.lang;
        let avail = ui.available_width();
        let h = 46.0;
        let (rect, _) = ui.allocate_exact_size(vec2(avail, h), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(13), CARD_SOFT);
        p.rect_stroke(
            rect,
            CornerRadius::same(13),
            Stroke::new(1.0, with_alpha(BORDER, 180)),
            StrokeKind::Inside,
        );

        // Tiny framed-canvas glyph.
        let icon = Rect::from_min_size(
            pos2(rect.left() + 10.0, rect.center().y - 9.0),
            vec2(18.0, 18.0),
        );
        p.rect_filled(icon, CornerRadius::same(5), with_alpha(ACCENT, 16));
        p.rect_stroke(
            icon,
            CornerRadius::same(5),
            Stroke::new(1.0, with_alpha(ACCENT, 105)),
            StrokeKind::Inside,
        );
        let inner = icon.shrink(4.2);
        p.rect_stroke(
            inner,
            CornerRadius::same(2),
            Stroke::new(1.0, with_alpha(ACCENT, 150)),
            StrokeKind::Inside,
        );
        p.line_segment(
            [
                inner.left_bottom() + vec2(1.4, -1.4),
                inner.right_top() + vec2(-1.4, 1.4),
            ],
            Stroke::new(1.0, with_alpha(ACCENT, 140)),
        );
        p.circle_filled(
            inner.left_top() + vec2(2.2, 2.2),
            1.15,
            with_alpha(ACCENT, 210),
        );

        let tx = rect.left() + 40.0;
        let rx = rect.right() - 11.0;
        let plan = self.payload.as_ref().and_then(|payload| {
            plan_canvas(
                &payload.name,
                payload.bytes.len(),
                !self.password.is_empty(),
                self.fidelity.bits(),
            )
            .ok()
        });

        match plan {
            Some(plan) => {
                let p = ui.painter();
                p.text(
                    pos2(tx, rect.top() + 12.5),
                    Align2::LEFT_CENTER,
                    pick(lang, "AUTO CANVAS", "自动画布"),
                    fid_strong(8.9),
                    MUTED,
                );
                p.text(
                    pos2(rx, rect.top() + 12.5),
                    Align2::RIGHT_CENTER,
                    format!("{} × {} px", plan.side, plan.side),
                    fid_strong(11.2),
                    TEXT,
                );
                let ratio = plan.fill_ratio();
                let bar =
                    Rect::from_min_max(pos2(tx, rect.top() + 21.0), pos2(rx, rect.top() + 25.2));
                p.rect_filled(
                    bar,
                    CornerRadius::same(99),
                    Color32::from_rgb(0x17, 0x1E, 0x38),
                );
                if ratio > 0.0 {
                    let fill_w = (bar.width() * ratio).max(3.0);
                    let filled = Rect::from_min_size(bar.min, vec2(fill_w, bar.height()));
                    p.rect_filled(filled, CornerRadius::same(99), ACCENT);
                }
                let usage = format!(
                    "{}  ·  {}",
                    match lang {
                        Lang::En => format!("{:.0}% used", ratio * 100.0),
                        Lang::Zh => format!("已用 {:.0}%", ratio * 100.0),
                    },
                    match lang {
                        Lang::En => format!("capacity {}", human_bytes(plan.capacity_bytes)),
                        Lang::Zh => format!("容量 {}", human_bytes(plan.capacity_bytes)),
                    }
                );
                p.text(
                    pos2(tx, rect.top() + 34.5),
                    Align2::LEFT_CENTER,
                    &usage,
                    fid_body(9.5),
                    MUTED,
                );
            }
            None => {
                let p = ui.painter();
                let too_big = self.payload.as_ref().is_some_and(|payload| {
                    plan_canvas(
                        &payload.name,
                        payload.bytes.len(),
                        !self.password.is_empty(),
                        self.fidelity.bits(),
                    )
                    .is_err()
                });
                let (top, bottom, color) = if too_big {
                    (
                        pick(lang, "CANVAS", "画布"),
                        pick(
                            lang,
                            "File is too large at this fidelity — try Compact or split it.",
                            "当前精度下文件过大——请改用「紧凑」或拆分文件。",
                        ),
                        WARN_TEXT,
                    )
                } else {
                    (
                        pick(lang, "AUTO CANVAS", "自动画布"),
                        pick(
                            lang,
                            "Pick a file to size the canvas and see the capacity.",
                            "选择文件后自动计算画布尺寸与容量。",
                        ),
                        MUTED,
                    )
                };
                p.text(
                    pos2(tx, rect.center().y - 7.6),
                    Align2::LEFT_CENTER,
                    top,
                    fid_strong(8.9),
                    MUTED,
                );
                let clip = p.with_clip_rect(Rect::from_min_max(
                    pos2(tx - 2.0, rect.top()),
                    pos2(rx + 2.0, rect.bottom()),
                ));
                clip.text(
                    pos2(tx, rect.center().y + 8.4),
                    Align2::LEFT_CENTER,
                    fit_middle(bottom, 10.4, rx - tx),
                    fid_body(10.4),
                    color,
                );
            }
        }
    }

    fn reveal_controls(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let lang = self.lang;
        let enabled = !self.any_pending();
        ui.spacing_mut().item_spacing.y = 0.0;
        headline(
            ui,
            lang,
            "UNVEIL THE HIDDEN",
            "让隐藏之物重见天日",
            "Bring the hidden file ",
            "back to light.",
            "让藏起来的文件",
            "重见天日。",
            "Choose an untouched Verstecken PNG; add its password if one was set.",
            "选择原始 Verstecken PNG，如有密码请一并输入。",
        );
        ui.add_space(9.0);

        card(ui, |ui| {
            card_title(ui, lang, "01", "THE CARRIER PNG", "隐写图片");
            let picked = if let Some(file) = &self.reveal_file {
                let name = file.name.clone();
                let size = file.bytes.len();
                selected_file_row(
                    ui,
                    ctx,
                    &name,
                    size,
                    pick(lang, "Change", "更换"),
                    true,
                    lang,
                    enabled,
                    "carrier-row",
                )
            } else {
                file_drop_zone(
                    ui,
                    ctx,
                    pick(
                        lang,
                        "Drop a Verstecken PNG, or browse",
                        "拖入 Verstecken PNG，或点击选择",
                    ),
                    pick(
                        lang,
                        "Lossless original only · never re-saved or resized",
                        "仅限无损原始 PNG，请勿转码或缩放",
                    ),
                    true,
                    enabled,
                    "carrier-zone",
                )
            };
            if picked {
                self.pick_stego(ctx);
            }
        });
        ui.add_space(7.0);

        card(ui, |ui| {
            card_title(ui, lang, "02", "THE KEY", "解锁密码");
            let changed = password_field(
                ui,
                &mut self.reveal_password,
                pick(lang, "Password (if one was set)", "密码（若封存时设置）"),
                &mut self.reveal_show_password,
                enabled,
                lang,
            );
            if changed {
                self.reveal_error = None;
                self.reveal_result = None;
            }
        });
        ui.add_space(8.0);

        let busy = self.active_pending() == Some(Pending::Decode);
        let can_reveal = self.reveal_file.is_some() && !self.any_pending();
        let label = if busy {
            pick(lang, "Revealing hidden file…", "正在取出隐藏文件…")
        } else {
            pick(lang, "Reveal hidden file", "取出隐藏文件")
        };
        let resp = primary_button(ui, ctx, label, 46.0, busy, can_reveal, "reveal");
        if resp.clicked() && can_reveal {
            self.start_decode(ctx);
        }
        if let Some(err) = &self.reveal_error {
            ui.add_space(8.0);
            let text = error_text(lang, err);
            error_banner(ui, &text);
        }
        ui.add_space(5.0);
        if self.reveal_password.is_empty() {
            helper_row(
                ui,
                pick(
                    lang,
                    "Only needed when the file was sealed with a password.",
                    "仅当封存时设置过密码才需要填写。",
                ),
                GOLD,
            );
        } else {
            helper_row(
                ui,
                pick(
                    lang,
                    "Verified by the XChaCha20-Poly1305 authentication tag.",
                    "密码由 XChaCha20-Poly1305 认证标签校验。",
                ),
                ACCENT,
            );
        }
    }

    // --- Gallery -------------------------------------------------------------

    fn gallery_column(&mut self, ui: &mut Ui, ctx: &egui::Context, avail_w: f32) {
        let screen_h = ctx.content_rect().height();
        let footer_reserve = match self.tab {
            Tab::Hide => {
                if self.hide_result.is_some() {
                    332.0
                } else {
                    262.0
                }
            }
            Tab::Reveal => {
                if self.reveal_result.is_some() {
                    336.0
                } else if self.reveal_tex.is_some() || self.reveal_file.is_some() {
                    296.0
                } else {
                    282.0
                }
            }
        };
        let max_by_height = (screen_h - footer_reserve).clamp(260.0, 650.0);
        let card_w_limit = avail_w.min(GALLERY_MAX_CARD);
        let side = (card_w_limit - CARD_PAD * 2.0)
            .min(max_by_height)
            .max(280.0);
        let card_w = side + CARD_PAD * 2.0;
        let pad = ((avail_w - card_w) * 0.5).max(0.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(pad);
            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Center), |ui| {
                ui.set_width(card_w);
                Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(24.0)
                    .inner_margin(Margin::same(CARD_PAD as i8))
                    .shadow(style::shadow([0, 16], 40, 0, Color32::from_black_alpha(90)))
                    .show(ui, |ui| {
                        ui.set_width(side);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            ui.set_width(side);
                            ui.spacing_mut().item_spacing = vec2(7.0, 10.0);
                            self.gallery_inner(ui, ctx, side);
                        });
                    });
            });
        });
    }

    fn gallery_inner(&mut self, ui: &mut Ui, ctx: &egui::Context, side: f32) {
        let lang = self.lang;
        match self.tab {
            Tab::Hide => {
                if let (Some(result), Some(tex)) =
                    (self.hide_result.clone(), self.sealed_tex.clone())
                {
                    self.gallery_image(
                        ui,
                        ctx,
                        side,
                        &tex,
                        pick(lang, "SEALED", "已封存"),
                        Some(result.theme.name()),
                    );
                    self.gallery_sealed_footer(ui, ctx, &result);
                } else {
                    let theme = self.theme;
                    let tex = self.cover_textures[theme.id() as usize].clone();
                    match tex {
                        Some(tex) => {
                            self.gallery_image(
                                ui,
                                ctx,
                                side,
                                &tex,
                                pick(lang, "LIVE PREVIEW", "实时预览"),
                                Some(theme.name()),
                            );
                            self.gallery_cover_footer(ui, theme);
                        }
                        None => {
                            self.gallery_placeholder(
                                ui,
                                ctx,
                                side,
                                pick(lang, "Painting cover preview…", "正在绘制封面预览…"),
                                pick(
                                    lang,
                                    "Lumen Bloom is being rendered.",
                                    "正在渲染 Lumen Bloom 珠光花纹。",
                                ),
                                true,
                            );
                        }
                    }
                }
            }
            Tab::Reveal => {
                if let Some(result) = self.reveal_result.clone() {
                    let tex = self.reveal_tex.clone();
                    if let Some(tex) = tex {
                        self.gallery_image(
                            ui,
                            ctx,
                            side,
                            &tex,
                            pick(lang, "REVEALED", "已取出"),
                            Some(result.theme.name()),
                        );
                    } else {
                        self.gallery_placeholder(
                            ui,
                            ctx,
                            side,
                            pick(lang, "File revealed", "文件已取出"),
                            pick(lang, "Save it below.", "请在下方保存。"),
                            false,
                        );
                    }
                    self.gallery_revealed_footer(ui, ctx, &result);
                } else if self.reveal_tex.is_some() {
                    let tex = self.reveal_tex.clone().expect("checked above");
                    let theme_label = self
                        .reveal_file
                        .as_ref()
                        .map(|f| truncate_simple(&f.name, 26));
                    self.gallery_image(
                        ui,
                        ctx,
                        side,
                        &tex,
                        pick(lang, "CARRIER PREVIEW", "隐写图片预览"),
                        theme_label.as_deref(),
                    );
                    self.gallery_carrier_footer(ui);
                } else if self.reveal_file.is_some() {
                    self.gallery_placeholder(
                        ui,
                        ctx,
                        side,
                        pick(lang, "Carrier preview", "隐写图片预览"),
                        pick(
                            lang,
                            "Press “Reveal hidden file” to unwrap it.",
                            "点击“取出隐藏文件”，查看画作并解锁。",
                        ),
                        false,
                    );
                    self.gallery_carrier_footer(ui);
                } else {
                    let theme = self.theme;
                    match self.cover_textures[theme.id() as usize].clone() {
                        Some(tex) => {
                            self.gallery_image(
                                ui,
                                ctx,
                                side,
                                &tex,
                                pick(lang, "SAMPLE COVER", "示例封面"),
                                Some(theme.name()),
                            );
                            self.gallery_sample_footer(ui, theme);
                        }
                        None => {
                            self.gallery_placeholder(
                                ui,
                                ctx,
                                side,
                                pick(lang, "Nothing hidden yet", "还没有隐写图片"),
                                pick(
                                    lang,
                                    "Pick a Verstecken PNG on the left to reveal its file.",
                                    "在左侧选择 Verstecken PNG，即可取出隐藏文件。",
                                ),
                                self.any_pending(),
                            );
                        }
                    }
                }
            }
        }
    }

    fn image_rect(&self, ui: &mut Ui, side: f32, tex: Option<&egui::TextureHandle>) -> Rect {
        if let Some(tex) = tex {
            let image = egui::Image::new(egui::load::SizedTexture::new(tex.id(), vec2(side, side)))
                .corner_radius(18.0)
                .fit_to_exact_size(vec2(side, side));
            let resp = ui.add(image);
            let rect = resp.rect;
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(18),
                Stroke::new(1.0, with_alpha(Color32::WHITE, 20)),
                StrokeKind::Inside,
            );
            rect
        } else {
            let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(18), CARD_SOFT);
            rect
        }
    }

    fn paint_badge(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        label: &str,
        right: bool,
        dot: Color32,
    ) {
        let font = fid_strong(9.8);
        let tracking = if self.lang == Lang::En { 1.25 } else { 0.7 };
        let galley = painter.layout_job(egui::text::LayoutJob::single_section(
            label.to_owned(),
            egui::TextFormat {
                font_id: font,
                color: TEXT,
                extra_letter_spacing: tracking,
                ..Default::default()
            },
        ));
        let w = galley.size().x + 32.0;
        let h = 26.0;
        let pos = if right {
            pos2(rect.right() - 14.0 - w, rect.top() + 14.0)
        } else {
            pos2(rect.left() + 14.0, rect.top() + 14.0)
        };
        let pill = Rect::from_min_size(pos, vec2(w, h));
        painter.rect_filled(
            pill,
            CornerRadius::same(99),
            Color32::from_rgba_unmultiplied(5, 8, 18, 208),
        );
        painter.rect_stroke(
            pill,
            CornerRadius::same(99),
            Stroke::new(1.0, with_alpha(ACCENT, 70)),
            StrokeKind::Inside,
        );
        painter.circle_filled(pos2(pill.left() + 12.0, pill.center().y), 3.0, dot);
        painter.galley(
            pos2(pill.left() + 21.0, pill.center().y - galley.size().y * 0.5),
            galley,
            TEXT,
        );
    }

    fn gallery_image(
        &mut self,
        ui: &mut Ui,
        _ctx: &egui::Context,
        side: f32,
        tex: &egui::TextureHandle,
        left_badge: &str,
        right_badge: Option<&str>,
    ) {
        let rect = self.image_rect(ui, side, Some(tex));
        let painter = ui.painter();
        self.paint_badge(painter, rect, left_badge, false, ACCENT);
        if let Some(right) = right_badge {
            self.paint_badge(painter, rect, right, true, GOLD);
        }
    }

    fn gallery_placeholder(
        &mut self,
        ui: &mut Ui,
        _ctx: &egui::Context,
        side: f32,
        title: &str,
        sub: &str,
        spinner: bool,
    ) {
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(18), CARD_SOFT);
        p.rect_stroke(
            rect,
            CornerRadius::same(18),
            Stroke::new(1.0, with_alpha(BORDER, 175)),
            StrokeKind::Inside,
        );
        let c = pos2(rect.center().x, rect.center().y - 22.0);
        if spinner {
            let time = ui.input(|i| i.time);
            paint_spinner(p, c, 17.0, time, ACCENT);
            paint_brand_mark(p, c, 25.0);
        } else {
            paint_brand_mark(p, c, 30.0);
        }
        let clip = p.with_clip_rect(rect.shrink2(vec2(20.0, 0.0)));
        clip.text(
            pos2(rect.center().x, rect.center().y + 38.0),
            Align2::CENTER_CENTER,
            title,
            fid_display(24.0),
            TEXT,
        );
        clip.text(
            pos2(rect.center().x, rect.center().y + 68.0),
            Align2::CENTER_CENTER,
            sub,
            fid_body(12.0),
            MUTED,
        );
    }

    fn meta_chips(&self, ui: &mut Ui, items: &[(String, ChipTone)]) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (text, tone) in items {
                let (fg, bg, border) = match tone {
                    ChipTone::Neutral => (TEXT_SOFT, CARD_SOFT, with_alpha(BORDER, 170)),
                    ChipTone::Accent => (ACCENT, with_alpha(ACCENT, 18), with_alpha(ACCENT, 86)),
                    ChipTone::Warm => (GOLD, with_alpha(GOLD, 16), with_alpha(GOLD, 80)),
                };
                Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(99)
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).font(fid_strong(10.2)).color(fg));
                    });
            }
        });
    }

    fn footer_title(ui: &mut Ui, lead: &str, rest: &str) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
            ui.label(RichText::new(lead).font(fid_display(18.5)).color(TEXT));
            ui.label(RichText::new(rest).font(fid_body(12.0)).color(TEXT_SOFT));
        });
    }

    fn gallery_sealed_footer(&mut self, ui: &mut Ui, ctx: &egui::Context, result: &HideOutcome) {
        let lang = self.lang;
        let shown = truncate_simple(&result.payload_name, 34);
        Self::footer_title(
            ui,
            &format!("“{shown}”"),
            pick(lang, "is now part of the artwork.", "已经藏进这幅画作。"),
        );
        self.meta_chips(
            ui,
            &[
                (
                    format!("{} × {} px", result.width, result.height),
                    ChipTone::Neutral,
                ),
                (
                    format!("PNG {}", human_bytes(result.png_bytes)),
                    ChipTone::Neutral,
                ),
                (format!("{} bit/ch", result.bits), ChipTone::Neutral),
                (fmt_ms(result.elapsed_ms), ChipTone::Neutral),
                (
                    if result.encrypted {
                        pick(lang, "Encrypted", "已加密").to_owned()
                    } else {
                        pick(lang, "Not encrypted", "未加密").to_owned()
                    },
                    if result.encrypted {
                        ChipTone::Accent
                    } else {
                        ChipTone::Warm
                    },
                ),
            ],
        );
        ui.add_space(2.0);
        let enabled = !self.any_pending();
        let row_w = ui.available_width();
        let ghost_w = 114.0;
        let save_w = (row_w - ghost_w - 8.0).max(120.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let mut save_clicked = false;
            ui.allocate_ui_with_layout(
                vec2(save_w, 48.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let save = primary_button(
                        ui,
                        ctx,
                        pick(lang, "Save artwork PNG", "保存画作 PNG"),
                        48.0,
                        false,
                        enabled,
                        "save-art",
                    );
                    save_clicked = save.clicked() && enabled;
                    ui.add_space(0.0);
                },
            );
            if save_clicked {
                self.save_artwork(ctx);
            }
            ui.add_space(8.0);
            let ghost = ghost_button(
                ui,
                ctx,
                pick(lang, "Start over", "重新开始"),
                ghost_w,
                48.0,
                enabled,
                "art-reset",
            );
            if ghost.clicked() && enabled {
                self.reset_hide();
            }
        });
    }

    fn gallery_cover_footer(&mut self, ui: &mut Ui, theme: Theme) {
        let lang = self.lang;
        Self::footer_title(
            ui,
            &format!("Lumen Bloom · {}", theme.name()),
            pick(
                lang,
                "— a living cover, painted in code.",
                "——用代码绘出的珠光封面。",
            ),
        );
        ui.add(
            Label::new(
                RichText::new(theme_description(lang, theme))
                    .font(fid_body(12.3))
                    .color(MUTED),
            )
            .wrap(),
        );
        let fidelity = self.fidelity;
        let plan = self.payload.as_ref().and_then(|p| {
            plan_canvas(
                &p.name,
                p.bytes.len(),
                !self.password.is_empty(),
                fidelity.bits(),
            )
            .ok()
        });
        let mut chips = vec![
            (
                format!(
                    "{} · {} bit",
                    fidelity_name(lang, fidelity),
                    fidelity.bits()
                ),
                ChipTone::Neutral,
            ),
            (
                pick(lang, "Lossless PNG", "无损 PNG").to_owned(),
                ChipTone::Neutral,
            ),
        ];
        if let Some(plan) = plan {
            chips.insert(
                0,
                (
                    format!("{} × {} px", plan.side, plan.side),
                    ChipTone::Accent,
                ),
            );
        } else {
            chips.insert(
                0,
                (
                    pick(lang, "Adaptive canvas", "自适应画布").to_owned(),
                    ChipTone::Accent,
                ),
            );
        }
        chips.push((
            pick(lang, "Runs locally", "本地运行").to_owned(),
            ChipTone::Neutral,
        ));
        self.meta_chips(ui, &chips);
    }

    fn gallery_sample_footer(&mut self, ui: &mut Ui, theme: Theme) {
        let lang = self.lang;
        Self::footer_title(
            ui,
            pick(lang, "What will you uncover?", "你会取出什么呢？"),
            "",
        );
        ui.add(
            Label::new(
                RichText::new(pick(
                    lang,
                    "Pick a Verstecken PNG on the left. Its hidden file stays locked until you reveal it — everything happens on this device.",
                    "在左侧选择一张 Verstecken PNG。隐藏的文件只会在你点击取出后解锁，全程都在本机完成。",
                ))
                .font(fid_body(12.3))
                .color(MUTED),
            )
            .wrap(),
        );
        self.meta_chips(
            ui,
            &[
                (format!("Sample · {}", theme.name()), ChipTone::Accent),
                (
                    pick(lang, "PNG only", "仅限 PNG").to_owned(),
                    ChipTone::Neutral,
                ),
                (
                    pick(lang, "Private by design", "本地解密").to_owned(),
                    ChipTone::Neutral,
                ),
            ],
        );
    }

    fn gallery_carrier_footer(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        Self::footer_title(
            ui,
            pick(lang, "Carrier preview", "隐写图片预览"),
            pick(lang, "— ready to unwrap.", "——等待解锁。"),
        );
        let muted = pick(
            lang,
            "Enter the password on the left if one was set, then press “Reveal hidden file”.",
            "如封存时设过密码，请在左侧输入，然后点击“取出隐藏文件”。",
        );
        ui.add(Label::new(RichText::new(muted).font(fid_body(12.3)).color(MUTED)).wrap());
        let mut chips = Vec::new();
        if let Some(file) = &self.reveal_file {
            chips.push((human_bytes(file.bytes.len()), ChipTone::Neutral));
        }
        chips.push((
            pick(lang, "Must stay PNG", "须保持 PNG 原样").to_owned(),
            ChipTone::Warm,
        ));
        self.meta_chips(ui, &chips);
    }

    fn gallery_revealed_footer(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        result: &RevealOutcome,
    ) {
        let lang = self.lang;
        let shown = truncate_simple(&result.name, 34);
        Self::footer_title(
            ui,
            &format!("“{shown}”"),
            pick(lang, "is back in the light.", "已经重见天日。"),
        );
        self.meta_chips(
            ui,
            &[
                (human_bytes(result.payload_bytes), ChipTone::Accent),
                (
                    format!("{} · {} bit", result.theme.name(), result.bits),
                    ChipTone::Neutral,
                ),
                (
                    format!("{} × {} px", result.width, result.height),
                    ChipTone::Neutral,
                ),
                (fmt_ms(result.elapsed_ms), ChipTone::Neutral),
                (
                    if result.encrypted {
                        pick(lang, "Decrypted", "已解密").to_owned()
                    } else {
                        pick(lang, "Checksum verified", "校验通过").to_owned()
                    },
                    if result.encrypted {
                        ChipTone::Accent
                    } else {
                        ChipTone::Warm
                    },
                ),
            ],
        );
        ui.add_space(2.0);
        let enabled = !self.any_pending();
        let row_w = ui.available_width();
        let ghost_w = 132.0;
        let save_w = (row_w - ghost_w - 8.0).max(120.0);
        let save_label = format!(
            "{} · {}",
            pick(lang, "Save file", "保存文件"),
            human_bytes(result.payload_bytes)
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let mut save_clicked = false;
            ui.allocate_ui_with_layout(
                vec2(save_w, 48.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let save =
                        primary_button(ui, ctx, &save_label, 48.0, false, enabled, "save-revealed");
                    save_clicked = save.clicked() && enabled;
                },
            );
            if save_clicked {
                self.save_revealed(ctx);
            }
            ui.add_space(8.0);
            let ghost = ghost_button(
                ui,
                ctx,
                pick(lang, "Reveal another", "再取一张"),
                ghost_w,
                48.0,
                enabled,
                "reveal-reset",
            );
            if ghost.clicked() && enabled {
                self.reset_reveal();
            }
        });
    }
}

#[derive(Clone, Copy)]
enum ChipTone {
    Neutral,
    Accent,
    Warm,
}

fn truncate_simple(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_owned();
    }
    let keep = max_chars.saturating_sub(1);
    let mut out: String = text.chars().take(keep).collect();
    out.push('…');
    out
}
