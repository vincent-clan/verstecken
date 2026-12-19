//! Background work for the studio: cover painting, sealing and revealing.
//!
//! Native builds run jobs on a worker thread. WASM yields one browser tick
//! first so the busy state paints, then runs the job on the main task.

use std::sync::mpsc::Sender;

use eframe::egui;
use verstecken_core::{DecodedFile, EncodedArt, Theme, VersteckenError};

pub struct PreviewImage {
    pub rgb: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub enum JobDone {
    Cover {
        theme: Theme,
        preview: PreviewImage,
    },
    Encoded(Result<EncodedArt, VersteckenError>),
    Decoded {
        result: Result<DecodedFile, VersteckenError>,
        preview: Option<PreviewImage>,
    },
}

/// Downscale RGB pixels for texture upload. The full-resolution pixels are
/// never needed by the UI once the PNG has been produced.
pub fn make_preview(rgb: &[u8], width: u32, height: u32, max_side: u32) -> PreviewImage {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgb.len() < w.saturating_mul(h).saturating_mul(3) {
        return PreviewImage {
            rgb: Vec::new(),
            width: 0,
            height: 0,
        };
    }
    if width <= max_side && height <= max_side {
        return PreviewImage {
            rgb: rgb.to_vec(),
            width,
            height,
        };
    }

    let scale = max_side as f32 / width.max(height) as f32;
    let nw = ((width as f32 * scale).round() as usize).max(1);
    let nh = ((height as f32 * scale).round() as usize).max(1);
    let mut out = vec![0u8; nw * nh * 3];
    for y in 0..nh {
        let sy = (((y as f32 + 0.5) / nh as f32) * h as f32) as usize;
        let sy = sy.min(h - 1);
        let src_row = sy * w * 3;
        let dst_row = y * nw * 3;
        for x in 0..nw {
            let sx = (((x as f32 + 0.5) / nw as f32) * w as f32) as usize;
            let sx = sx.min(w - 1);
            let s = src_row + sx * 3;
            let d = dst_row + x * 3;
            out[d..d + 3].copy_from_slice(&rgb[s..s + 3]);
        }
    }
    PreviewImage {
        rgb: out,
        width: nw as u32,
        height: nh as u32,
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_job<F>(ctx: &egui::Context, tx: Sender<JobDone>, job: F)
where
    F: FnOnce() -> JobDone + Send + 'static,
{
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let done = job();
        let _ = tx.send(done);
        ctx.request_repaint();
    });
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_job<F>(ctx: &egui::Context, tx: Sender<JobDone>, job: F)
where
    F: FnOnce() -> JobDone + 'static,
{
    let ctx = ctx.clone();
    wasm_bindgen_futures::spawn_local(async move {
        // Let the browser present the busy state before the synchronous core runs.
        gloo_timers::future::TimeoutFuture::new(28).await;
        let done = job();
        let _ = tx.send(done);
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_full_size_below_limit() {
        let rgb = vec![1u8, 2, 3, 4, 5, 6];
        let p = make_preview(&rgb, 2, 1, 1024);
        assert_eq!((p.width, p.height), (2, 1));
        assert_eq!(p.rgb, rgb);
    }

    #[test]
    fn preview_downscales_to_limit_and_stays_well_formed() {
        let (w, h) = (400u32, 200u32);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i % 251) as u8).collect();
        let p = make_preview(&rgb, w, h, 100);
        assert_eq!((p.width, p.height), (100, 50));
        assert_eq!(p.rgb.len(), 100 * 50 * 3);
    }

    #[test]
    fn preview_handles_wrong_buffers_without_panicking() {
        let p = make_preview(&[0; 3], 100, 100, 10);
        assert_eq!(p.rgb.len(), 0);
        let p = make_preview(&[], 0, 0, 10);
        assert_eq!(p.rgb.len(), 0);
    }
}
