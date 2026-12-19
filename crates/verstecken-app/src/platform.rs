//! Platform glue: file pickers, save dialogs/downloads, drag-and-drop, and
//! locale detection. Native uses rfd + egui's dropped-file API; web uses a
//! small inline JS bridge for `<input type=file>`, Blob downloads and drops.

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    Payload,
    Stego,
}

#[derive(Debug)]
pub enum PlatformEvent {
    Picked {
        kind: PickKind,
        name: String,
        bytes: Vec<u8>,
    },
    Dropped {
        name: String,
        bytes: Vec<u8>,
    },
    #[allow(dead_code)]
    Error(String),
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::collections::VecDeque;

    use super::*;

    pub struct PlatformImpl {
        events: VecDeque<PlatformEvent>,
    }

    impl PlatformImpl {
        pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
            Self {
                events: VecDeque::new(),
            }
        }

        pub fn is_web() -> bool {
            false
        }

        pub fn preferred_zh(&self) -> bool {
            let env_zh = std::env::var("VERSTECKEN_LANG")
                .map(|v| v.to_ascii_lowercase().starts_with("zh"))
                .unwrap_or(false);
            let arg_zh =
                std::env::args().any(|a| a == "--zh" || a == "--lang=zh" || a == "--lang=zh-CN");
            env_zh || arg_zh
        }

        pub fn pick_file(&mut self, _ctx: &egui::Context, kind: PickKind) {
            let mut dialog = rfd::FileDialog::new().set_title(match kind {
                PickKind::Payload => "Choose a file to hide",
                PickKind::Stego => "Choose a Verstecken PNG to reveal",
            });
            if kind == PickKind::Stego {
                dialog = dialog.add_filter("PNG image", &["png"]);
            }
            let Some(path) = dialog.pick_file() else {
                return;
            };
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "file".into());
            match std::fs::read(&path) {
                Ok(bytes) => self
                    .events
                    .push_back(PlatformEvent::Picked { kind, name, bytes }),
                Err(err) => self.events.push_back(PlatformEvent::Error(format!(
                    "Could not read {name}: {err}"
                ))),
            }
        }

        pub fn save_file(
            &mut self,
            filename: &str,
            bytes: &[u8],
            _ctx: &egui::Context,
        ) -> Result<bool, String> {
            let Some(path) = rfd::FileDialog::new().set_file_name(filename).save_file() else {
                return Ok(false);
            };
            std::fs::write(&path, bytes)
                .map_err(|e| format!("Could not save {}: {e}", path.display()))?;
            Ok(true)
        }

        pub fn poll(&mut self, ctx: &egui::Context) -> Vec<PlatformEvent> {
            let mut out: Vec<PlatformEvent> = self.events.drain(..).collect();

            // egui 0.38 exposes dropped files as handles with native byte access.
            let dropped = ctx.input(|i| i.raw.dropped_files.clone());
            for file in dropped {
                let name = file
                    .path()
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".into());
                match file.bytes() {
                    Ok(bytes) => out.push(PlatformEvent::Dropped { name, bytes }),
                    Err(err) => out.push(PlatformEvent::Error(format!(
                        "Could not read {name}: {err}"
                    ))),
                }
            }
            out
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;

    use super::*;

    #[wasm_bindgen(inline_js = r#"
export function verstecken_pick_file(png_only, callback) {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = png_only ? '.png,image/png' : '';
  input.style.position = 'fixed';
  input.style.left = '-9999px';
  input.style.top = '0';
  input.setAttribute('aria-hidden', 'true');
  document.body.appendChild(input);
  input.addEventListener('change', async () => {
    const f = input.files && input.files[0];
    try {
      if (!f) { callback(null, null); return; }
      const buf = new Uint8Array(await f.arrayBuffer());
      callback(buf, f.name);
    } catch (_) {
      callback(null, null);
    } finally {
      input.remove();
    }
  });
  input.click();
}

export function verstecken_save_file(name, bytes) {
  const ext = (name.split('.').pop() || '').toLowerCase();
  const types = {
    png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif',
    webp: 'image/webp', svg: 'image/svg+xml', pdf: 'application/pdf',
    txt: 'text/plain;charset=utf-8', md: 'text/markdown;charset=utf-8',
    json: 'application/json', csv: 'text/csv', html: 'text/html',
    css: 'text/css', js: 'text/javascript', zip: 'application/zip',
    mp3: 'audio/mpeg', mp4: 'video/mp4', wav: 'audio/wav'
  };
  const blob = new Blob([bytes], { type: types[ext] || 'application/octet-stream' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.rel = 'noopener';
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 5000);
}

export function verstecken_install_drop(callback) {
  window.__versteckenDropCb = callback;
  if (window.__versteckenDropInstalled) return;
  window.__versteckenDropInstalled = true;
  window.addEventListener('dragover', (e) => { e.preventDefault(); });
  window.addEventListener('drop', async (e) => {
    if (!e.dataTransfer || !e.dataTransfer.files || !e.dataTransfer.files.length) return;
    e.preventDefault();
    const f = e.dataTransfer.files[0];
    try {
      const buf = new Uint8Array(await f.arrayBuffer());
      if (window.__versteckenDropCb) window.__versteckenDropCb(buf, f.name);
    } catch (_) {}
  });
}

export function verstecken_language() {
  return (navigator.language || navigator.userLanguage || 'en').toLowerCase();
}
"#)]
    extern "C" {
        fn verstecken_pick_file(png_only: bool, callback: &js_sys::Function);
        fn verstecken_save_file(name: &str, bytes: &[u8]);
        fn verstecken_install_drop(callback: &js_sys::Function);
        fn verstecken_language() -> String;
    }

    type Callback = Closure<dyn FnMut(Option<Vec<u8>>, Option<String>)>;

    pub struct PlatformImpl {
        queue: Rc<RefCell<VecDeque<PlatformEvent>>>,
        ctx: egui::Context,
        pick_cb: Rc<RefCell<Option<Callback>>>,
        drop_cb: Rc<RefCell<Option<Callback>>>,
    }

    impl PlatformImpl {
        pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
            let queue: Rc<RefCell<VecDeque<PlatformEvent>>> =
                Rc::new(RefCell::new(VecDeque::new()));
            let ctx = cc.egui_ctx.clone();
            let drop_cb = Rc::new(RefCell::new(None));

            {
                let q = queue.clone();
                let c = ctx.clone();
                let cb = Closure::wrap(Box::new(
                    move |bytes: Option<Vec<u8>>, name: Option<String>| {
                        if let (Some(bytes), Some(name)) = (bytes, name) {
                            q.borrow_mut()
                                .push_back(PlatformEvent::Dropped { name, bytes });
                            c.request_repaint();
                        }
                    },
                )
                    as Box<dyn FnMut(Option<Vec<u8>>, Option<String>)>);
                verstecken_install_drop(cb.as_ref().unchecked_ref());
                *drop_cb.borrow_mut() = Some(cb);
            }

            Self {
                queue,
                ctx,
                pick_cb: Rc::new(RefCell::new(None)),
                drop_cb,
            }
        }

        pub fn is_web() -> bool {
            true
        }

        pub fn preferred_zh(&self) -> bool {
            verstecken_language().starts_with("zh")
        }

        pub fn pick_file(&mut self, _ctx: &egui::Context, kind: PickKind) {
            let q = self.queue.clone();
            let c = self.ctx.clone();
            let cb = Closure::wrap(
                Box::new(move |bytes: Option<Vec<u8>>, name: Option<String>| {
                    if let (Some(bytes), Some(name)) = (bytes, name) {
                        q.borrow_mut()
                            .push_back(PlatformEvent::Picked { kind, name, bytes });
                        c.request_repaint();
                    }
                }) as Box<dyn FnMut(Option<Vec<u8>>, Option<String>)>,
            );
            verstecken_pick_file(kind == PickKind::Stego, cb.as_ref().unchecked_ref());
            *self.pick_cb.borrow_mut() = Some(cb);
        }

        pub fn save_file(
            &mut self,
            filename: &str,
            bytes: &[u8],
            _ctx: &egui::Context,
        ) -> Result<bool, String> {
            verstecken_save_file(filename, bytes);
            Ok(true)
        }

        pub fn poll(&mut self, _ctx: &egui::Context) -> Vec<PlatformEvent> {
            self.queue.borrow_mut().drain(..).collect()
        }
    }

    // Keep the drop callback alive for the lifetime of the platform.
    impl Drop for PlatformImpl {
        fn drop(&mut self) {
            let _ = self.drop_cb.borrow_mut().take();
        }
    }
}

pub struct Platform {
    inner: imp::PlatformImpl,
}

impl Platform {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            inner: imp::PlatformImpl::new(cc),
        }
    }

    pub fn is_web() -> bool {
        imp::PlatformImpl::is_web()
    }

    pub fn preferred_zh(&self) -> bool {
        self.inner.preferred_zh()
    }

    pub fn pick_file(&mut self, ctx: &egui::Context, kind: PickKind) {
        self.inner.pick_file(ctx, kind);
    }

    /// Returns `Ok(false)` when the user cancelled the dialog.
    pub fn save_file(
        &mut self,
        filename: &str,
        bytes: &[u8],
        ctx: &egui::Context,
    ) -> Result<bool, String> {
        self.inner.save_file(filename, bytes, ctx)
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<PlatformEvent> {
        self.inner.poll(ctx)
    }
}
