//! Native desktop entry point for Verstecken Studio.

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Verstecken — Files, kept in light")
        .with_inner_size([1160.0, 770.0])
        .with_min_inner_size([760.0, 620.0]);

    // Paint the window icon from the same procedural artwork as the covers.
    let icon_rgb = verstecken_core::render_cover(verstecken_core::Theme::Nocturne, 64, 64);
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for px in icon_rgb.as_chunks::<3>().0 {
        rgba.extend_from_slice(px);
        rgba.push(255);
    }
    viewport = viewport.with_icon(Arc::new(egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }));

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Verstecken",
        options,
        Box::new(|cc| Ok(Box::new(verstecken_app::VersteckenApp::new(cc)))),
    )
}
