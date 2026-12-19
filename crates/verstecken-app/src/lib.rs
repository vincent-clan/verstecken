//! Verstecken Studio — the shared egui application for desktop and web.

mod jobs;
mod platform;
mod style;
mod ui;

use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use verstecken_core::{
    EncodeRequest, Fidelity, Theme, VersteckenError, decode, decode_png_rgb, encode, render_cover,
};

use jobs::{JobDone, PreviewImage, make_preview, spawn_job};
use platform::{PickKind, Platform, PlatformEvent};

/// The gallery and live cover previews are painted at this bounded size so
/// switching palettes stays fast on the web. Full-resolution artwork is
/// painted only when sealing.
pub(crate) const COVER_PREVIEW_SIDE: u32 = 768;
/// Largest texture uploaded for a finished or incoming carrier.
pub(crate) const RESULT_PREVIEW_MAX: u32 = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

impl Lang {
    pub fn toggle(&mut self) {
        *self = match self {
            Lang::En => Lang::Zh,
            Lang::Zh => Lang::En,
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Hide,
    Reveal,
}

#[derive(Clone, Debug)]
pub struct LoadedFile {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Everything about a finished seal that the UI needs. The full-resolution
/// pixels have already been turned into a preview texture and dropped.
#[derive(Clone, Debug)]
pub struct HideOutcome {
    pub png: Vec<u8>,
    pub png_bytes: usize,
    pub width: u32,
    pub height: u32,
    pub bits: u8,
    pub theme: Theme,
    pub payload_name: String,
    pub payload_bytes: usize,
    pub capacity_bytes: usize,
    pub stream_bytes: usize,
    pub elapsed_ms: f64,
    pub encrypted: bool,
}

#[derive(Clone, Debug)]
pub struct RevealOutcome {
    pub name: String,
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub bits: u8,
    pub theme: Theme,
    pub encrypted: bool,
    pub payload_bytes: usize,
    pub stream_bytes: usize,
    pub capacity_bytes: usize,
    pub elapsed_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pending {
    Cover(Theme),
    Encode,
    Decode,
}

impl Pending {
    pub(crate) fn is_busy(self) -> bool {
        matches!(self, Pending::Encode | Pending::Decode)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToastKind {
    Info,
    Error,
}

#[derive(Clone, Debug)]
pub(crate) struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub until: f64,
}

pub struct VersteckenApp {
    pub(crate) lang: Lang,
    pub(crate) tab: Tab,
    platform: Platform,
    tx: Sender<JobDone>,
    rx: Receiver<JobDone>,
    pub(crate) pending: Option<Pending>,
    pub(crate) tex_seq: u64,

    // Hide studio
    pub(crate) payload: Option<LoadedFile>,
    pub(crate) theme: Theme,
    pub(crate) fidelity: Fidelity,
    pub(crate) password: String,
    pub(crate) show_password: bool,
    pub(crate) hide_error: Option<VersteckenError>,
    pub(crate) hide_result: Option<HideOutcome>,

    // Reveal studio
    pub(crate) reveal_file: Option<LoadedFile>,
    pub(crate) reveal_password: String,
    pub(crate) reveal_show_password: bool,
    pub(crate) reveal_error: Option<VersteckenError>,
    pub(crate) reveal_result: Option<RevealOutcome>,

    // Preview textures
    pub(crate) cover_textures: [Option<egui::TextureHandle>; 4],
    pub(crate) sealed_tex: Option<egui::TextureHandle>,
    pub(crate) reveal_tex: Option<egui::TextureHandle>,

    pub(crate) toast: Option<Toast>,
}

impl VersteckenApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        style::install(&cc.egui_ctx);
        let platform = Platform::new(cc);
        let lang = if platform.preferred_zh() {
            Lang::Zh
        } else {
            Lang::En
        };
        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            lang,
            tab: Tab::Hide,
            platform,
            tx,
            rx,
            pending: None,
            tex_seq: 0,
            payload: None,
            theme: Theme::Nocturne,
            fidelity: Fidelity::Balanced,
            password: String::new(),
            show_password: false,
            hide_error: None,
            hide_result: None,
            reveal_file: None,
            reveal_password: String::new(),
            reveal_show_password: false,
            reveal_error: None,
            reveal_result: None,
            cover_textures: std::array::from_fn(|_| None),
            sealed_tex: None,
            reveal_tex: None,
            toast: None,
        };
        app.ensure_cover(&cc.egui_ctx);
        app
    }

    pub(crate) fn is_web() -> bool {
        Platform::is_web()
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.pending.is_some_and(Pending::is_busy)
    }

    pub(crate) fn any_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(crate) fn active_pending(&self) -> Option<Pending> {
        self.pending
    }

    fn upload_texture(
        &mut self,
        ctx: &egui::Context,
        prefix: &str,
        image: &PreviewImage,
    ) -> Option<egui::TextureHandle> {
        if image.width == 0 || image.height == 0 || image.rgb.is_empty() {
            return None;
        }
        self.tex_seq += 1;
        let color =
            egui::ColorImage::from_rgb([image.width as usize, image.height as usize], &image.rgb);
        Some(ctx.load_texture(
            format!("{prefix}-{}", self.tex_seq),
            color,
            egui::TextureOptions::LINEAR,
        ))
    }

    pub(crate) fn set_toast(
        &mut self,
        ctx: &egui::Context,
        kind: ToastKind,
        text: impl Into<String>,
    ) {
        let now = ctx.input(|i| i.time);
        self.toast = Some(Toast {
            text: text.into(),
            kind,
            until: now + 3.2,
        });
    }

    fn clear_hide_result(&mut self) {
        self.hide_result = None;
        self.sealed_tex = None;
    }

    pub(crate) fn clear_hide_error(&mut self) {
        self.hide_error = None;
    }

    fn set_payload(&mut self, name: String, bytes: Vec<u8>) {
        self.payload = Some(LoadedFile { name, bytes });
        self.hide_error = None;
        self.clear_hide_result();
    }

    fn set_reveal_file(&mut self, name: String, bytes: Vec<u8>) {
        self.reveal_file = Some(LoadedFile { name, bytes });
        self.reveal_password.clear();
        self.reveal_show_password = false;
        self.reveal_error = None;
        self.reveal_result = None;
        self.reveal_tex = None;
    }

    pub(crate) fn pick_payload(&mut self, ctx: &egui::Context) {
        if !self.any_pending() {
            self.platform.pick_file(ctx, PickKind::Payload);
        }
    }

    pub(crate) fn pick_stego(&mut self, ctx: &egui::Context) {
        if !self.any_pending() {
            self.platform.pick_file(ctx, PickKind::Stego);
        }
    }

    // --- Jobs ---------------------------------------------------------------

    pub(crate) fn start_cover(&mut self, ctx: &egui::Context, theme: Theme) {
        if self.any_pending() || self.cover_textures[theme.id() as usize].is_some() {
            return;
        }
        self.pending = Some(Pending::Cover(theme));
        let tx = self.tx.clone();
        spawn_job(ctx, tx, move || {
            let rgb = render_cover(theme, COVER_PREVIEW_SIDE, COVER_PREVIEW_SIDE);
            JobDone::Cover {
                theme,
                preview: PreviewImage {
                    rgb,
                    width: COVER_PREVIEW_SIDE,
                    height: COVER_PREVIEW_SIDE,
                },
            }
        });
    }

    /// Make sure the gallery has a live cover to show on the current tab.
    pub(crate) fn ensure_cover(&mut self, ctx: &egui::Context) {
        if self.any_pending() {
            return;
        }
        let need = match self.tab {
            Tab::Hide => self.hide_result.is_none(),
            Tab::Reveal => self.reveal_tex.is_none(),
        };
        if need && self.cover_textures[self.theme.id() as usize].is_none() {
            self.start_cover(ctx, self.theme);
        }
    }

    pub(crate) fn start_encode(&mut self, ctx: &egui::Context) {
        if self.any_pending() {
            return;
        }
        let Some(payload) = self.payload.clone() else {
            return;
        };
        self.hide_error = None;
        self.clear_hide_result();
        self.pending = Some(Pending::Encode);

        let file_name = payload.name.clone();
        let bytes = payload.bytes;
        let password = self.password.clone();
        let bits = self.fidelity.bits();
        let theme = self.theme;
        let tx = self.tx.clone();
        spawn_job(ctx, tx, move || {
            JobDone::Encoded(encode(EncodeRequest {
                payload: &bytes,
                file_name: &file_name,
                password: &password,
                bits,
                theme,
                side: None,
            }))
        });
    }

    pub(crate) fn start_decode(&mut self, ctx: &egui::Context) {
        if self.any_pending() {
            return;
        }
        let Some(file) = self.reveal_file.clone() else {
            return;
        };
        self.reveal_error = None;
        self.reveal_result = None;
        self.pending = Some(Pending::Decode);

        let png = file.bytes;
        let password = self.reveal_password.clone();
        let tx = self.tx.clone();
        spawn_job(ctx, tx, move || {
            // Decode once for the preview even when the password is wrong.
            let preview = decode_png_rgb(&png)
                .ok()
                .map(|(rgb, w, h)| make_preview(&rgb, w, h, RESULT_PREVIEW_MAX))
                .filter(|p| !p.rgb.is_empty());
            let result = decode(&png, &password);
            JobDone::Decoded { result, preview }
        });
    }

    pub(crate) fn poll(&mut self, ctx: &egui::Context) {
        let events = self.platform.poll(ctx);
        for event in events {
            match event {
                PlatformEvent::Picked { kind, name, bytes } => match kind {
                    PickKind::Payload => self.set_payload(name, bytes),
                    PickKind::Stego => self.set_reveal_file(name, bytes),
                },
                PlatformEvent::Dropped { name, bytes } => match self.tab {
                    Tab::Hide => self.set_payload(name, bytes),
                    Tab::Reveal => self.set_reveal_file(name, bytes),
                },
                PlatformEvent::Error(message) => {
                    self.set_toast(ctx, ToastKind::Error, message);
                }
            }
        }

        while let Ok(done) = self.rx.try_recv() {
            self.pending = None;
            match done {
                JobDone::Cover { theme, preview } => {
                    if let Some(tex) = self.upload_texture(ctx, "cover", &preview) {
                        self.cover_textures[theme.id() as usize] = Some(tex);
                    }
                }
                JobDone::Encoded(result) => {
                    self.hide_result = None;
                    self.sealed_tex = None;
                    match result {
                        Ok(art) => {
                            let preview =
                                make_preview(&art.rgb, art.width, art.height, RESULT_PREVIEW_MAX);
                            self.sealed_tex = self.upload_texture(ctx, "sealed", &preview);
                            self.hide_result = Some(HideOutcome {
                                png: art.png,
                                png_bytes: 0,
                                width: art.width,
                                height: art.height,
                                bits: art.bits,
                                theme: art.theme,
                                payload_name: art.payload_name,
                                payload_bytes: art.payload_bytes,
                                capacity_bytes: art.capacity_bytes,
                                stream_bytes: art.capacity_used_bytes,
                                elapsed_ms: art.elapsed_ms,
                                encrypted: art.encrypted,
                            });
                            if let Some(outcome) = self.hide_result.as_mut() {
                                outcome.png_bytes = outcome.png.len();
                            }
                            self.hide_error = None;
                        }
                        Err(err) => self.hide_error = Some(err),
                    }
                }
                JobDone::Decoded { result, preview } => {
                    if let Some(tex) = preview
                        .as_ref()
                        .and_then(|p| self.upload_texture(ctx, "reveal", p))
                    {
                        self.reveal_tex = Some(tex);
                    }
                    match result {
                        Ok(file) => {
                            self.reveal_result = Some(RevealOutcome {
                                name: file.name,
                                data: file.data,
                                width: file.width,
                                height: file.height,
                                bits: file.bits,
                                theme: file.theme,
                                encrypted: file.encrypted,
                                payload_bytes: file.payload_bytes,
                                stream_bytes: file.stream_bytes,
                                capacity_bytes: file.capacity_bytes,
                                elapsed_ms: file.elapsed_ms,
                            });
                            self.reveal_error = None;
                        }
                        Err(err) => {
                            self.reveal_result = None;
                            self.reveal_error = Some(err);
                        }
                    }
                }
            }
        }
    }

    // --- Saving -------------------------------------------------------------

    pub(crate) fn save_artwork(&mut self, ctx: &egui::Context) {
        let Some(result) = self.hide_result.as_ref() else {
            return;
        };
        let filename = artwork_filename(&result.payload_name);
        let png = result.png.clone();
        match self.platform.save_file(&filename, &png, ctx) {
            Ok(true) => {
                let text = match self.lang {
                    Lang::En => {
                        if Self::is_web() {
                            format!("Download started · {filename}")
                        } else {
                            format!("Saved {filename}")
                        }
                    }
                    Lang::Zh => {
                        if Self::is_web() {
                            format!("已开始下载 · {filename}")
                        } else {
                            format!("已保存 {filename}")
                        }
                    }
                };
                self.set_toast(ctx, ToastKind::Info, text);
            }
            Ok(false) => {}
            Err(err) => self.set_toast(ctx, ToastKind::Error, err),
        }
    }

    pub(crate) fn save_revealed(&mut self, ctx: &egui::Context) {
        let Some(result) = self.reveal_result.as_ref() else {
            return;
        };
        let filename = result.name.clone();
        let data = result.data.clone();
        match self.platform.save_file(&filename, &data, ctx) {
            Ok(true) => {
                let text = match self.lang {
                    Lang::En => {
                        if Self::is_web() {
                            format!("Download started · {filename}")
                        } else {
                            format!("Saved {filename}")
                        }
                    }
                    Lang::Zh => {
                        if Self::is_web() {
                            format!("已开始下载 · {filename}")
                        } else {
                            format!("已保存 {filename}")
                        }
                    }
                };
                self.set_toast(ctx, ToastKind::Info, text);
            }
            Ok(false) => {}
            Err(err) => self.set_toast(ctx, ToastKind::Error, err),
        }
    }

    pub(crate) fn reset_hide(&mut self) {
        self.payload = None;
        self.password.clear();
        self.show_password = false;
        self.hide_error = None;
        self.clear_hide_result();
    }

    pub(crate) fn reset_reveal(&mut self) {
        self.reveal_file = None;
        self.reveal_password.clear();
        self.reveal_show_password = false;
        self.reveal_error = None;
        self.reveal_result = None;
        self.reveal_tex = None;
    }
}

fn artwork_filename(payload_name: &str) -> String {
    let path = std::path::Path::new(payload_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("artwork");
    format!("{stem}-verstecken.png")
}

impl eframe::App for VersteckenApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(style::BG_TOP))
            .show(ui, |ui| {
                style::paint_background(ui.painter(), ui.max_rect());
                self.ui_root(ui, &ctx);
            });

        self.ensure_cover(&ctx);

        if self.is_busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        if let Some(toast) = &self.toast {
            let now = ctx.input(|i| i.time);
            if now >= toast.until {
                self.toast = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_names_are_derived_from_payload() {
        assert_eq!(artwork_filename("report.pdf"), "report-verstecken.png");
        assert_eq!(
            artwork_filename("photo.final.jpg"),
            "photo.final-verstecken.png"
        );
        assert_eq!(artwork_filename(".env"), ".env-verstecken.png");
        assert_eq!(artwork_filename(""), "artwork-verstecken.png");
    }

    #[test]
    fn language_toggles() {
        let mut lang = Lang::En;
        lang.toggle();
        assert_eq!(lang, Lang::Zh);
        lang.toggle();
        assert_eq!(lang, Lang::En);
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn web_start() {
    use wasm_bindgen::JsCast;

    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        let Some(canvas) = document
            .get_element_by_id("verstecken_canvas")
            .and_then(|el| el.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        else {
            return;
        };
        let runner = eframe::WebRunner::new();
        let started = runner
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(VersteckenApp::new(cc)))),
            )
            .await;
        match started {
            Ok(()) => {
                if let Some(loading) = document.get_element_by_id("verstecken-loading") {
                    let _ = loading.set_attribute("style", "display:none");
                }
                // The runner drives the app for the lifetime of the page.
                std::mem::forget(runner);
            }
            Err(err) => {
                web_sys::console::error_1(&err);
            }
        }
    });
}
