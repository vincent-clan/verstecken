//! Render cover previews and timings.
//!
//! cargo run -p verstecken-core --example preview -- <theme> <side> <out.png>

use std::time::Instant;

use verstecken_core::{Theme, encode_png_rgb, render_cover};

fn main() {
    let mut args = std::env::args().skip(1);
    let theme_arg = args.next().unwrap_or_else(|| "nocturne".into());
    let side: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1024);
    let out = args
        .next()
        .unwrap_or_else(|| format!("preview-{theme_arg}.png"));
    let theme = match theme_arg.to_ascii_lowercase().as_str() {
        "nocturne" => Theme::Nocturne,
        "aurora" => Theme::Aurora,
        "ember" => Theme::Ember,
        "tide" => Theme::Tide,
        other => {
            eprintln!("unknown theme {other}; using nocturne");
            Theme::Nocturne
        }
    };

    let t0 = Instant::now();
    let rgb = render_cover(theme, side, side);
    let render_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let t1 = Instant::now();
    let png = encode_png_rgb(&rgb, side, side).expect("encode png");
    let png_ms = t1.elapsed().as_secs_f64() * 1000.0;
    std::fs::write(&out, &png).expect("write png");
    println!(
        "{theme:?} {side}x{side}: render {render_ms:.1} ms, png {png_ms:.1} ms, {} KB -> {out}",
        png.len() / 1024
    );
}
