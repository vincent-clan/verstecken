//! "Lumen Bloom": the procedural carrier artwork woven into every Verstecken image.
//!
//! The artwork is pure Rust so native and WASM builds produce identical pixels.
//! It is painted at the target canvas resolution, with resolution-independent
//! anti-aliasing, fine grain, and four hand-tuned palettes. Every pixel is
//! opaque RGB; the stego stream lives in the low bits of the same channels.

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

/// Color palette of the carrier artwork. Stored in the stego header byte 7.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Theme {
    #[default]
    Nocturne = 0,
    Aurora = 1,
    Ember = 2,
    Tide = 3,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Nocturne, Theme::Aurora, Theme::Ember, Theme::Tide];

    pub const fn id(self) -> u8 {
        self as u8
    }

    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Theme::Nocturne),
            1 => Some(Theme::Aurora),
            2 => Some(Theme::Ember),
            3 => Some(Theme::Tide),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Theme::Nocturne => "Nocturne",
            Theme::Aurora => "Aurora",
            Theme::Ember => "Ember",
            Theme::Tide => "Tide",
        }
    }

    pub const fn subtitle(self) -> &'static str {
        match self {
            Theme::Nocturne => "Midnight teal and orchid light",
            Theme::Aurora => "Polar jade dissolving into pale gold",
            Theme::Ember => "Coral heat over deep plum dusk",
            Theme::Tide => "Glacier blue with a shell-pink afterglow",
        }
    }

    /// Four representative colors for UI swatches: deep, jewel, accent, light.
    pub const fn swatches(self) -> [[u8; 3]; 4] {
        match self {
            Theme::Nocturne => [
                [13, 22, 56],
                [35, 103, 232],
                [67, 230, 209],
                [255, 233, 203],
            ],
            Theme::Aurora => [[6, 38, 34], [23, 127, 138], [95, 225, 178], [255, 246, 220]],
            Theme::Ember => [[42, 16, 36], [177, 43, 92], [255, 116, 97], [255, 240, 210]],
            Theme::Tide => [
                [8, 42, 74],
                [27, 127, 224],
                [102, 227, 255],
                [255, 225, 207],
            ],
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg_inner: [f32; 3],
    bg_outer: [f32; 3],
    glow_a: [f32; 3],
    glow_b: [f32; 3],
    stops: [[f32; 3]; 5],
    highlight: [f32; 3],
    rim: [f32; 3],
    dust: [f32; 3],
    edge_tint: [f32; 3],
    veil_strength: f32,
}

const fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    ]
}

impl Palette {
    const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Nocturne => Palette {
                bg_inner: rgb(0x0e1a42),
                bg_outer: rgb(0x03050f),
                glow_a: rgb(0x2fd8cf),
                glow_b: rgb(0x7659ff),
                stops: [
                    rgb(0x102f70),
                    rgb(0x2367e8),
                    rgb(0x43e6d1),
                    rgb(0xc78bff),
                    rgb(0xffe9cb),
                ],
                highlight: rgb(0xfff6e8),
                rim: rgb(0xffd9a6),
                dust: rgb(0xcbeeff),
                edge_tint: rgb(0x8f7dff),
                veil_strength: 0.14,
            },
            Theme::Aurora => Palette {
                bg_inner: rgb(0x082b29),
                bg_outer: rgb(0x020b0d),
                glow_a: rgb(0x35e39a),
                glow_b: rgb(0xf0c95b),
                stops: [
                    rgb(0x0b3d46),
                    rgb(0x177f8a),
                    rgb(0x5fe1b2),
                    rgb(0xf3d77a),
                    rgb(0xfff6dc),
                ],
                highlight: rgb(0xfffbe8),
                rim: rgb(0xffe7a6),
                dust: rgb(0xd8ffee),
                edge_tint: rgb(0xf5d278),
                veil_strength: 0.16,
            },
            Theme::Ember => Palette {
                bg_inner: rgb(0x2d1026),
                bg_outer: rgb(0x0a040d),
                glow_a: rgb(0xff7a59),
                glow_b: rgb(0x9a4bff),
                stops: [
                    rgb(0x4a103f),
                    rgb(0xb12b5c),
                    rgb(0xff7461),
                    rgb(0xffc46b),
                    rgb(0xfff0d2),
                ],
                highlight: rgb(0xfff5e2),
                rim: rgb(0xffd295),
                dust: rgb(0xffe0c4),
                edge_tint: rgb(0xff9e6d),
                veil_strength: 0.14,
            },
            Theme::Tide => Palette {
                bg_inner: rgb(0x0a2b4f),
                bg_outer: rgb(0x020814),
                glow_a: rgb(0x39c9ff),
                glow_b: rgb(0xff8fc7),
                stops: [
                    rgb(0x0b3568),
                    rgb(0x1b7fe0),
                    rgb(0x66e3ff),
                    rgb(0xc7fff2),
                    rgb(0xffe1cf),
                ],
                highlight: rgb(0xfff7f0),
                rim: rgb(0xffe4cf),
                dust: rgb(0xd6f4ff),
                edge_tint: rgb(0xff9fd0),
                veil_strength: 0.17,
            },
        }
    }
}

struct PetalLayer {
    count: f32,
    step: f32,
    offset: f32,
    r0: f32,
    r1: f32,
    wmax: f32,
    twist: f32,
    bend: f32,
    /// Shape of the width profile: 0 = sin^0.5, 1 = sin^0.75, 2 = sin, 3 = sin^1.5.
    profile: u8,
    taper: f32,
    alpha: f32,
    s_base: f32,
    s_span: f32,
    seed: f32,
    gain: f32,
    shadow: f32,
    spec: f32,
    rim: f32,
    ridge: f32,
    u_shift: f32,
}

/// Layer catalog, back to front. Angles are radians, radii are in half-canvas units.
const LAYERS: [PetalLayer; 3] = [
    // Airy outer veils: seven long petals that give the bloom its silhouette.
    PetalLayer {
        count: 7.0,
        step: TAU / 7.0,
        offset: -PI / 2.0 - 0.42,
        r0: 0.19,
        r1: 0.955,
        wmax: 0.315,
        twist: -0.62,
        bend: 0.10,
        profile: 2,
        taper: 0.46,
        alpha: 0.50,
        s_base: 0.06,
        s_span: 0.62,
        seed: 0.34,
        gain: 0.80,
        shadow: 0.10,
        spec: 0.20,
        rim: 0.62,
        ridge: 0.035,
        u_shift: 0.0,
    },
    // Main glass petals: six broad blades sweeping around the pearl.
    PetalLayer {
        count: 6.0,
        step: TAU / 6.0,
        offset: PI / 2.0 + 0.10,
        r0: 0.085,
        r1: 0.795,
        wmax: 0.405,
        twist: -0.44,
        bend: 0.12,
        profile: 1,
        taper: 0.58,
        alpha: 0.93,
        s_base: 0.14,
        s_span: 0.58,
        seed: 0.61,
        gain: 0.94,
        shadow: 0.42,
        spec: 0.56,
        rim: 0.82,
        ridge: 0.060,
        u_shift: 0.0,
    },
    // Inner crown: rotated, shorter, more tightly twisted and slightly luminous.
    PetalLayer {
        count: 6.0,
        step: TAU / 6.0,
        offset: PI / 2.0 + PI / 6.0 + 0.10,
        r0: 0.075,
        r1: 0.575,
        wmax: 0.385,
        twist: -0.74,
        bend: 0.15,
        profile: 1,
        taper: 0.60,
        alpha: 0.95,
        s_base: 0.30,
        s_span: 0.52,
        seed: 0.27,
        gain: 1.02,
        shadow: 0.46,
        spec: 0.62,
        rim: 0.92,
        ridge: 0.070,
        u_shift: 0.02,
    },
];

const GLINT_CELL_DIVISOR: f32 = 10.5;

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// Screen blend: brightens without the hard clipping of plain addition.
#[inline]
fn screen3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        1.0 - (1.0 - a[0].clamp(0.0, 1.0)) * (1.0 - b[0].clamp(0.0, 1.0)),
        1.0 - (1.0 - a[1].clamp(0.0, 1.0)) * (1.0 - b[1].clamp(0.0, 1.0)),
        1.0 - (1.0 - a[2].clamp(0.0, 1.0)) * (1.0 - b[2].clamp(0.0, 1.0)),
    ]
}

#[inline]
fn over3(base: [f32; 3], top: [f32; 3], alpha: f32) -> [f32; 3] {
    mix3(base, top, alpha.clamp(0.0, 1.0))
}

// The artwork is full-frame f32 math; using compact polynomial approximations
// for sin/exp/atan2 keeps rendering interactive in WASM, where libm calls are
// an order of magnitude slower than native. Accuracy is well below one 8-bit
// color step and visually identical to the libm formulas.
const INV_TAU: f32 = 0.159_154_94;
const LOG2E: f32 = std::f32::consts::LOG2_E;

#[inline]
fn fast_sin(mut x: f32) -> f32 {
    // Reduce to [-pi, pi].
    x -= (x * INV_TAU + 0.5).floor() * TAU;
    // Fold to [-pi/2, pi/2].
    let sign = if x > PI * 0.5 {
        x = PI - x;
        1.0
    } else if x < -PI * 0.5 {
        x = -PI - x;
        -1.0
    } else {
        1.0
    };
    let x2 = x * x;
    let s =
        x * (1.0 + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 / 362_880.0))));
    sign * s
}

#[inline]
fn fast_exp_neg(x: f32) -> f32 {
    // 2^(-x * log2(e)) via range reduction + degree-5 polynomial on [0, 1).
    let y = -x * LOG2E;
    if y < -126.0 {
        return 0.0;
    }
    let n = y.floor();
    let f = y - n;
    let p = 1.0
        + f * (std::f32::consts::LN_2
            + f * (0.240_226_5 + f * (0.055_504_11 + f * (0.009_618_129 + f * 0.001_333_355))));
    let scale = f32::from_bits(((n as i32 + 127) << 23) as u32);
    scale * p
}

#[inline]
fn fast_atan2(y: f32, x: f32) -> f32 {
    let ax = x.abs();
    let ay = y.abs() + 1e-20;
    let a = (ax - ay) / (ax + ay);
    let a2 = a * a;
    let poly = a
        * (0.999_866
            + a2 * (-0.330_299_5 + a2 * (0.180_141 + a2 * (-0.085_133 + a2 * 0.020_835_1))));
    let mut theta = std::f32::consts::FRAC_PI_4 - poly;
    if x < 0.0 {
        theta = PI - theta;
    }
    if y < 0.0 {
        theta = -theta;
    }
    theta
}

#[inline]
fn exp_neg(x: f32) -> f32 {
    if x > 90.0 { 0.0 } else { fast_exp_neg(x) }
}

#[inline]
fn gradient(stops: &[[f32; 3]; 5], s: f32) -> [f32; 3] {
    let x = s.clamp(0.0, 1.0) * 4.0;
    let i = (x.floor() as usize).min(3);
    let f = x - i as f32;
    mix3(stops[i], stops[i + 1], f)
}

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
fn hash2(a: u32, b: u32) -> f32 {
    let h = hash_u32(a.wrapping_mul(0x9e37_79b9) ^ b.wrapping_mul(0x85eb_ca6b) ^ 0x51ed_2701);
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

#[inline]
fn unit(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

/// Paint a Lumen Bloom cover at `width` x `height` (square canvases are the
/// intended format) as tight RGB8 pixels.
pub fn render_cover(theme: Theme, width: u32, height: u32) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let pal = Palette::for_theme(theme);
    let light = unit([-0.46, 0.58, 0.67]);
    let half = unit([light[0], light[1], light[2] + 1.0]);
    // Ring tilts are computed once per canvas rather than once per pixel.
    let (r1s, r1c) = (0.42f32.sin(), 0.42f32.cos());
    let (r2s, r2c) = ((-0.66f32).sin(), (-0.66f32).cos());
    let rig = Rig {
        light,
        half,
        ring1: (r1s, r1c),
        ring2: (r2s, r2c),
    };

    let mut out = vec![0u8; w * h * 3];

    // Native builds paint independent row bands in parallel. WASM stays
    // single-threaded; its speed comes from the polynomial math below and
    // from previews being painted at a bounded size.
    #[cfg(not(target_arch = "wasm32"))]
    {
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(16);
        if workers > 1 && w * h >= 65_536 {
            let rows_per = h.div_ceil(workers);
            let row_bytes = w * 3;
            std::thread::scope(|scope| {
                for (chunk_index, chunk) in out.chunks_mut(rows_per * row_bytes).enumerate() {
                    let y0 = chunk_index * rows_per;
                    let pal = &pal;
                    let rig = &rig;
                    scope.spawn(move || render_rows(chunk, y0, w, h, pal, rig));
                }
            });
            return out;
        }
    }

    render_rows(&mut out, 0, w, h, &pal, &rig);
    out
}

struct Rig {
    light: [f32; 3],
    half: [f32; 3],
    ring1: (f32, f32),
    ring2: (f32, f32),
}

fn render_rows(out: &mut [u8], y0: usize, w: usize, h: usize, pal: &Palette, rig: &Rig) {
    let row_len = w * 3;
    if row_len == 0 {
        return;
    }
    let min_side = width_scale(w, h);
    let px = 2.0 / min_side;
    let scale = min_side / 1024.0;
    let cell = (min_side / 44.0).max(8.0);
    let gcell = (min_side / GLINT_CELL_DIVISOR).max(16.0);
    for (row, line) in out.chunks_exact_mut(row_len).enumerate() {
        let y = y0 + row;
        // y grows downward; invert so +y is up in art space.
        let ny = (h as f32 * 0.5 - (y as f32 + 0.5)) * px;
        for (x, px_out) in line.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let nx = ((x as f32 + 0.5) - w as f32 * 0.5) * px;
            let c = shade_pixel(x, y, nx, ny, px, scale, cell, gcell, pal, rig);
            px_out[0] = (c[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            px_out[1] = (c[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            px_out[2] = (c[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
}

#[inline]
fn width_scale(w: usize, h: usize) -> f32 {
    w.min(h).max(1) as f32
}

#[allow(clippy::too_many_arguments)]
fn shade_pixel(
    x: usize,
    y: usize,
    nx: f32,
    ny: f32,
    px: f32,
    scale: f32,
    cell: f32,
    gcell: f32,
    pal: &Palette,
    rig: &Rig,
) -> [f32; 3] {
    let rr = (nx * nx + ny * ny).sqrt();

    // 1. Abyssal backdrop with two soft colored glows.
    let radial = smoothstep(0.0, 1.3, rr);
    let mut col = mix3(pal.bg_inner, pal.bg_outer, radial.sqrt());

    let ga = exp_neg(((nx + 0.50) * (nx + 0.50) + (ny - 0.44) * (ny - 0.44)) * 2.0) * 0.52;
    let gb = exp_neg(((nx - 0.54) * (nx - 0.54) + (ny + 0.48) * (ny + 0.48)) * 2.8) * 0.40;
    col = screen3(col, scale3(pal.glow_a, ga));
    col = screen3(col, scale3(pal.glow_b, gb));

    // 2. Faint liquid veils sweeping across the frame.
    let s1 = ny + 0.42 - 0.15 * fast_sin(nx * 2.2 + 0.6) - 0.10 * nx;
    let s2 = ny + 0.10 + 0.18 * fast_sin(nx * 1.9 - 0.8) - 0.10 * nx;
    let veil =
        (exp_neg(s1 * s1 * 20.0) * 0.62 + exp_neg(s2 * s2 * 26.0) * 0.38) * pal.veil_strength;
    col = screen3(col, scale3(mix3(pal.glow_a, pal.glow_b, 0.55), veil));

    // 3. Halo behind the bloom.
    let halo = exp_neg(rr * rr * 6.0) * 0.46;
    col = screen3(col, scale3(mix3(pal.glow_a, pal.glow_b, 0.38), halo));

    // 4. Two tilted orbital filaments that peek out from behind the petals.
    col = screen3(
        col,
        scale3(
            pal.rim,
            ring_glow(nx, ny, 0.780, 0.335, rig.ring1, 0.012, 0.1) * 0.62,
        ),
    );
    col = screen3(
        col,
        scale3(
            pal.dust,
            ring_glow(nx, ny, 0.895, 0.255, rig.ring2, 0.010, 1.9) * 0.34,
        ),
    );

    // 5. Star dust (behind the flower).
    let (star, _) = dust_at(x as f32 + 0.5, y as f32 + 0.5, cell, scale, 0x1234_5678);
    if star > 0.0 {
        let tint = mix3(pal.dust, pal.highlight, star.min(1.0) * 0.55);
        col = screen3(col, scale3(tint, star));
    }

    // 6. Petals, back to front. Skip polar math outside the bloom's reach.
    if (0.072..=0.972).contains(&rr) {
        let theta = fast_atan2(ny, nx);
        for layer in &LAYERS {
            if let Some((petal_col, alpha)) = shade_petal(layer, rr, theta, px, pal) {
                col = over3(col, petal_col, alpha);
            }
        }
    }

    // 7. The pearl: shadow, glow, then a shaded iridescent sphere.
    const PEARL_R: f32 = 0.134;
    let dx = nx / PEARL_R;
    let dy = ny / PEARL_R;
    let d = (dx * dx + dy * dy).sqrt();
    let p_alpha = smoothstep(0.0, 1.7, (1.0 - d) * PEARL_R / px);

    // The shadow/glow skirt is invisible beyond d ~ 1.95; skip the two
    // exponentials for the vast majority of the frame.
    if (0.88..1.95).contains(&d) {
        let outside = (d - 1.0).max(0.0);
        let shadow = exp_neg(outside / 0.16) * 0.42;
        col = scale3(col, 1.0 - shadow);
        let glow = exp_neg(outside / 0.32) * 0.22;
        col = screen3(col, scale3(mix3(pal.highlight, pal.glow_a, 0.3), glow));
    }

    if p_alpha > 0.0 {
        let z = (1.0 - d * d).max(0.0).sqrt();
        let inv = 1.0 / (dx * dx + dy * dy + z * z).sqrt();
        let n = [dx * inv, dy * inv, z * inv];
        let light = rig.light;
        let half = rig.half;
        let ndl = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
        let ndh = (n[0] * half[0] + n[1] * half[1] + n[2] * half[2]).max(0.0);
        let spec = ndh.powi(36) * 1.25;
        let incident = (1.0 - z).clamp(0.0, 1.0);
        let fresnel = incident * incident * incident.sqrt();

        let swirl = fast_sin(dx * 4.8 - dy * 3.4 + 1.6 * dx * dy + 0.8);
        let s = (0.46 + 0.40 * (dy * 0.5 + 0.5) + 0.15 * (dx * 0.5 + 0.5) + 0.075 * swirl)
            .clamp(0.0, 1.0);
        let mut pc = gradient(&pal.stops, s);
        pc = scale3(pc, 0.42 + 0.72 * ndl);
        pc = screen3(
            pc,
            scale3(mix3(pal.highlight, pal.glow_a, 0.30), fresnel * 0.58),
        );
        pc = screen3(pc, scale3(pal.highlight, spec));

        // Warm bounce light on the lower-right shoulder.
        let bounce =
            exp_neg((dx - 0.46) * (dx - 0.46) * 20.0 + (dy + 0.48) * (dy + 0.48) * 20.0) * 0.38;
        pc = screen3(pc, scale3(pal.rim, bounce));
        let luster = fast_sin(d * 19.0 + 1.7 * swirl) * 0.035;
        pc = [
            pc[0] + pc[0] * luster,
            pc[1] + pc[1] * luster,
            pc[2] + pc[2] * luster,
        ];

        col = over3(col, pc, p_alpha);
    }

    // 8. A handful of crisp foreground glints sitting on the petals.
    let glint = glint_at(
        x as f32 + 0.5,
        y as f32 + 0.5,
        gcell,
        scale,
        0x9e37_79b9,
        rr,
        px,
    );
    if glint > 0.0 {
        col = screen3(col, scale3(mix3(pal.highlight, pal.dust, 0.35), glint));
    }

    // 9. Vignette, fine grain, done.
    let vignette = 1.0 - 0.40 * smoothstep(0.66, 1.08, rr / 1.35);
    col = scale3(col, vignette);

    let grain = (hash2(x as u32, y as u32) - 0.5) * 0.020;
    col[0] += grain;
    col[1] += grain;
    col[2] += grain;
    [
        col[0].clamp(0.0, 1.0),
        col[1].clamp(0.0, 1.0),
        col[2].clamp(0.0, 1.0),
    ]
}

#[inline]
fn ring_glow(
    nx: f32,
    ny: f32,
    radius: f32,
    aspect: f32,
    tilt: (f32, f32),
    sigma_q: f32,
    phase: f32,
) -> f32 {
    let (s, c) = tilt;
    let u = (nx * c + ny * s) / radius;
    let v = (-nx * s + ny * c) / (radius * aspect);
    let q2 = u * u + v * v;
    // Cheap rejection before the exponential: almost every pixel is off-ring.
    let dq = q2.sqrt() - 1.0;
    if dq.abs() > sigma_q * 3.2 {
        return 0.0;
    }
    let band = exp_neg((dq / sigma_q).powi(2));
    let w = 0.5 + 0.5 * fast_sin(u * 2.7 + v * 1.9 + phase);
    band * (0.24 + 0.76 * w * w)
}

#[inline]
fn dust_at(mut x: f32, mut y: f32, cell: f32, scale: f32, seed: u32) -> (f32, f32) {
    let cx = (x / cell).floor();
    let cy = (y / cell).floor();
    x -= cx * cell;
    y -= cy * cell;
    let ci = cx as i32 as u32;
    let cj = cy as i32 as u32;

    let h0 = hash_u32(ci.wrapping_mul(0x1f12_3bb5) ^ cj.wrapping_mul(0x6c8e_9cf5) ^ seed);
    let presence = (h0 & 0xff) as f32 / 256.0;
    if presence > 0.34 {
        return (0.0, 0.0);
    }

    let h1 = hash_u32(h0 ^ 0xa511_e9b3);
    let h2 = hash_u32(h0 ^ 0x63d8_3595);
    let h3 = hash_u32(h0 ^ 0x2f9b_7c4d);
    let h4 = hash_u32(h0 ^ 0x8c1b_2a17);

    // Keep stars well inside their cell so one-cell lookup is exact.
    let sx = (0.16 + 0.68 * f01(h1)) * cell;
    let sy = (0.16 + 0.68 * f01(h2)) * cell;
    let dx = x - sx;
    let dy = y - sy;

    let size = (0.55 + 1.25 * f01(h3) * f01(h3)) * scale.max(0.55);
    let reach = size * 5.2;
    if dx.abs() > reach || dy.abs() > reach {
        return (0.0, 0.0);
    }

    let bright = 0.26 + 0.74 * f01(h4);
    let d2 = (dx * dx + dy * dy) / (size * size);
    let mut v = exp_neg(d2 * 1.55) * bright;
    if d2 < 12.0 {
        let core = exp_neg(dx * dx / (0.10 * size * size));
        let halo = exp_neg(dy * dy / (7.5 * size * size));
        let arm_h = core * halo;
        let arm_v =
            exp_neg(dy * dy / (0.10 * size * size)) * exp_neg(dx * dx / (7.5 * size * size));
        v += (arm_h + arm_v) * 0.55 * bright;
    }
    (v, f01(h4))
}

#[inline]
fn glint_at(x: f32, y: f32, cell: f32, scale: f32, seed: u32, rr: f32, px: f32) -> f32 {
    let cx = (x / cell).floor();
    let cy = (y / cell).floor();
    let lx = x - cx * cell;
    let ly = y - cy * cell;
    let ci = cx as i32 as u32;
    let cj = cy as i32 as u32;

    let h0 = hash_u32(ci.wrapping_mul(0x5bd1_e995) ^ cj.wrapping_mul(0x1b87_3593) ^ seed);
    if (h0 & 0xff) as f32 / 256.0 > 0.30 {
        return 0.0;
    }
    let h1 = hash_u32(h0 ^ 0x94d0_49bb);
    let h2 = hash_u32(h0 ^ 0x7feb_352d);
    let sx = (0.2 + 0.6 * f01(h1)) * cell;
    let sy = (0.2 + 0.6 * f01(h2)) * cell;
    let dx = lx - sx;
    let dy = ly - sy;

    // No glints on the pearl, and keep them off the extreme corners.
    if rr < 0.155 || rr > 0.90 {
        return 0.0;
    }
    let size = (1.05 + 1.25 * f01(h0 >> 8)) * scale.max(0.62);
    let reach = size * 9.0;
    if dx.abs() > reach || dy.abs() > reach {
        return 0.0;
    }
    // Anti-alias the glint in or out near the allowed radius band.
    let band = smoothstep(0.155, 0.20, rr) * (1.0 - smoothstep(0.82, 0.90, rr));
    let _ = px;

    let sx2 = size * size;
    let core = exp_neg((dx * dx + dy * dy) / (0.55 * sx2));
    let arm_h = exp_neg(dx * dx / (0.045 * sx2)) * exp_neg(dy * dy / (10.0 * sx2));
    let arm_v = exp_neg(dy * dy / (0.045 * sx2)) * exp_neg(dx * dx / (10.0 * sx2));
    let linger = 0.45 + 0.55 * f01(h1 >> 7);
    (core + (arm_h + arm_v) * 0.85) * linger * band * 0.95
}

#[inline]
fn f01(u: u32) -> f32 {
    (u & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn shade_petal(
    layer: &PetalLayer,
    r: f32,
    theta: f32,
    px: f32,
    pal: &Palette,
) -> Option<([f32; 3], f32)> {
    let span = layer.r1 - layer.r0;
    let t = (r - layer.r0) / span;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }

    // Width profile: narrow foot, lush belly, pointed tip.
    let base = fast_sin(PI * t).max(0.0);
    let profile = match layer.profile {
        0 => base.sqrt(),
        1 => (base * base.sqrt()).sqrt(),
        2 => base,
        _ => base * base.sqrt(),
    };
    let w = layer.wmax * profile * (1.0 - layer.taper + layer.taper * t);
    if w <= 1e-5 {
        return None;
    }

    // Curved centerline. The nearest petal is the only candidate at this radius.
    // `base` is sin(pi*t) from the profile above; reuse it for the bend.
    let center = layer.offset + layer.twist * t + layer.bend * base;
    let raw = (theta - center) / layer.step;
    let k = raw.round();
    let d = (raw - k) * layer.step;
    let ad = d.abs();
    if ad >= w {
        return None;
    }

    // Anti-aliased inner edge measured in pixels (arc length = angle * r).
    let edge_px = (w - ad) * r / px;
    let alpha = smoothstep(0.0, 1.6, edge_px);
    if alpha <= 0.0 {
        return None;
    }

    let u = (d / w).clamp(-1.0, 1.0) + layer.u_shift;
    let au = (d / w).abs();
    let kk = k - (k / layer.count).floor() * layer.count;

    // Iridescent color ramp: flows along the blade, across it, and per petal.
    let irid = fast_sin(6.0 * t + 2.5 * u + kk * 0.83 + layer.seed * TAU);
    let s = (layer.s_base + layer.s_span * t + 0.13 * u + 0.085 * irid).clamp(0.0, 1.0);
    let mut c = gradient(&pal.stops, s);

    // Volume: left flank catches light, base falls into shadow.
    let flank = 0.75 - 0.5 * u;
    let form = 0.68 + 0.30 * flank + 0.14 * (t - 0.4);
    let foot = 1.0 - layer.shadow + layer.shadow * smoothstep(0.0, 0.36, t);
    c = scale3(c, (form * foot * layer.gain).max(0.0));

    // Cool bounce near the right flank (only evaluated near the flank).
    let bx = (u - 0.56) / 0.34;
    if bx.abs() < 2.4 {
        let bounce = exp_neg(bx * bx) * smoothstep(0.15, 0.75, t) * 0.20;
        c = screen3(c, scale3(pal.edge_tint, bounce));
    }

    // Long specular sheen: localized, so skip the exponential elsewhere.
    if (-0.92..0.24).contains(&u) && t > 0.28 {
        let su = (u + 0.27) / 0.316;
        let st = (t - 0.68) / 0.2236;
        let q = su * su + st * st;
        if q < 7.0 {
            let spec = exp_neg(q) * layer.spec;
            c = screen3(c, scale3(pal.highlight, spec));
        }
    }

    // Fine verstecken laminations that sweep across the blade.
    let ridge = fast_sin(t * 34.0 + u * 5.2 + kk * 1.9 + layer.seed * 7.0);
    let ridge_mask = smoothstep(0.02, 0.2, t) * (1.0 - smoothstep(0.8, 1.0, t));
    let rk = ridge * ridge_mask * layer.ridge;
    c = [c[0] + c[0] * rk, c[1] + c[1] * rk, c[2] + c[2] * rk];

    // Inner contour shadow + luminous rim: the glass-shell read. Both are
    // narrow bands near |u| = 1, so skip them away from the edge.
    if au > 0.78 {
        let cx = (au - 0.86) / 0.055;
        if cx.abs() < 2.6 {
            c = scale3(c, 1.0 - exp_neg(cx * cx) * 0.18);
        }
        let rx = (au - 0.952) / 0.042;
        if rx.abs() < 2.7 {
            let rim = exp_neg(rx * rx) * (0.42 + 0.58 * t) * layer.rim;
            c = screen3(c, scale3(mix3(pal.rim, pal.highlight, 0.38), rim));
        }
    }

    Some((c, layer.alpha * alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_is_opaque_deterministic_and_nontrivial() {
        let a = render_cover(Theme::Nocturne, 96, 96);
        let b = render_cover(Theme::Nocturne, 96, 96);
        assert_eq!(a.len(), 96 * 96 * 3);
        assert_eq!(a, b);
        // Not a flat fill.
        assert_ne!(&a[0..3], &a[a.len() - 3..]);
        let min = *a.iter().min().unwrap();
        let max = *a.iter().max().unwrap();
        assert!(max - min > 40, "image lacks contrast: {min}..{max}");
    }

    #[test]
    fn themes_produce_distinct_art() {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for theme in Theme::ALL {
            let img = render_cover(theme, 64, 64);
            assert!(!seen.contains(&img), "theme {theme:?} duplicated another");
            seen.push(img);
        }
    }
}
