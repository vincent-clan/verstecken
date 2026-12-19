# AGENTS.md

## Scope

Work confined to this repository. Reads, writes, and commands all stay inside the project root; anything above it is off-limits, and reaching outside it is something to ask about first.

Scratch lives in `.tmp/` at the project root — one directory, already gitignored. Every temporary artifact (drafts, generated output, debug logs, probe scripts) goes there, so the worktree ends up exactly as the user left it. Files that are part of the change itself go to their real home in the tree, not to `.tmp/`.

## Project map

**Verstecken** — local file steganography woven into procedural *Lumen Bloom* artwork. One pure-Rust core powers a native egui desktop studio (`verstecken-studio`), a WASM web app (GitHub Pages), and a CLI (`verstecken`). Repo: `github.com/vincent-clan/verstecken`; web: `vincent-clan.github.io/verstecken/`.

### Workspace and entry points

- `Cargo.toml` — workspace root (edition 2024). `[workspace.package].version` (currently `0.1.0`) is the single version source; UI footer reads `CARGO_PKG_VERSION`. Release profile: thin LTO, strip.
- `crates/verstecken-core/` — platform-free logic, no OS/GUI imports:
  - `src/lib.rs` — public API: `encode`, `decode`, `inspect`, `Fidelity` (`Gallery`=1 / `Balanced`=2 / `Compact`=3 bits per channel), `plan_canvas`, `choose_side`, `capacity_for_side`, `max_payload_for_side`. Canvas sides 768..=3072 px in 64 px steps.
  - `src/format.rs` — `VSTK` v1 on-canvas stream: 12-byte header (`magic VSTK`, version, bits, encrypted flag, theme id, `blob_len` u32 LE); plain blob = `name_len u16 | UTF-8 name | file bytes | BLAKE3-64`; encrypted blob = `salt 16 | XChaCha nonce 24 | XChaCha20-Poly1305(bundle, AAD = header)` keyed by Argon2id (19 MiB, t=2, p=1). Filename sanitization lives here; `build_stream` / `open_stream` / `open_rgb` / `inspect_rgb`.
  - `src/stream.rs` — dense low-bit RGB channel packing/extraction (`embed_stream`, `extract_stream`, `capacity_bytes`); one linear pass, bits LSB-first over R,G,B.
  - `src/pattern.rs` — `Theme` (`Nocturne`, `Aurora`, `Ember`, `Tide`) and `render_cover(theme, w, h) -> RGB8`. Deterministic Lumen Bloom painting; native parallel row bands (up to 16 threads), WASM single-thread with polynomial fast math (`fast_sin`, `fast_exp_neg`, `fast_atan2`).
  - `src/png_io.rs` — lossless RGB8 PNG encode (fast deflate + adaptive filter) / decode (`encode_png_rgb`, `decode_png_rgb`).
  - `tests/roundtrip.rs` — plain/encrypted roundtrips, all themes/fidelities/empty payload, pixel tamper detection, non-Verstecken PNG errors, canvas boundaries, max payload rejection, long/Unicode name sanitization.
  - `examples/preview.rs` — renderer benchmark: `cargo run --release -p verstecken-core --example preview -- <theme> <side> <out.png>`.
- `crates/verstecken-cli/` — bin `verstecken` (`src/main.rs`); clap subcommands `encode`/`decode`/`inspect`/`preview`, aliases `hide`/`reveal`; `VERSTECKEN_PASSWORD` env var; output overwrite guard `--force`.
- `crates/verstecken-app/` — shared egui/eframe 0.38 studio; `native` feature gates desktop-only deps (`rfd`):
  - `src/lib.rs` — `VersteckenApp` state (`Tab`, `Lang`, `Pending`, outcomes), job orchestration (`start_cover`, `start_encode`, `start_decode`, `poll`), save/reveal naming, WASM start entry `#[wasm_bindgen(start)] web_start` (hides `#verstecken-loading` when runner starts).
  - `src/ui.rs` — all layout and drawing; bilingual strings via `pick(lang, en, zh)` (keep both in sync); root UI for Hide/Reveal tabs, theme chips, fidelity selector, password fields, toasts/drop overlay, footer.
  - `src/style.rs` — palette constants, dark egui theme, embedded OFL fonts from `assets/fonts/` (Fraunces display, Manrope body/strong, Noto Sans SC), painted gradient/glow background.
  - `src/jobs.rs` — background jobs (`JobDone::{Cover, Encoded, Decoded}`) + `PreviewImage` downscale; native uses `std::thread`, WASM uses `spawn_local` after a 28 ms tick so the busy state paints.
  - `src/platform.rs` — `PlatformEvent::{Picked, Dropped, Error}`. Native: `rfd` file dialogs + egui dropped files + locale from `VERSTECKEN_LANG`/`--zh`. WASM: inline JS bridge for `<input type=file>`, Blob downloads, drag/drop, `navigator.language`.
  - `src/main.rs` — native binary `verstecken-studio` (`required-features = ["native"]`); draws its window icon from `render_cover(Nocturne, 64, 64)`.
- Web shell: `index.html` (canvas `#verstecken_canvas`, CSS loading screen, inline HiDPI canvas resize script; Trunk injects the app) and `Trunk.toml` (`dist/`, relative `public_url = "./"`). `dist/` is generated and ignored.
- Static assets: `assets/` holds `og.png`, README screenshots, and OFL font subsets (`assets/fonts/README.md` provenance/license). `assets/og.png` is copied by Trunk and referenced in meta tags.
- Docs: `README.md` / `README.zh-CN.md` cover format, crypto, limits, CLI reference, build commands, and security notes.

### Data flow and invariants

- Seal: `encode(EncodeRequest)` → sanitize filename → `format::build_stream` (checksummed plain or encrypted) → auto `choose_side` or fixed `side` → `render_cover(theme, side, side)` → `stream::embed_stream` low bits → `encode_png_rgb` → `EncodedArt { png, rgb, ... }`.
- Reveal: PNG bytes → `decode_png_rgb` → `format::open_rgb` (probes 1..=3 bits from `VSTK` magic, extracts header + blob) → verify/decrypt → unpack sanitized basename + file bytes. Wrong password/tamper gives explicit errors (`DecryptFailed` / `Corrupt`), not garbage.
- No password = hidden with BLAKE3-64 checksum only (integrity, not confidentiality). Only lossless PNG keeps payloads; resize/JPEG/re-encode breaks it.
- UI keeps heavy work off the render loop; cover previews paint at 768 px, result textures capped at 1024 px, full RGB only inside the core call. Artwork filename = `<payload-stem>-verstecken.png`.
- `Theme::id()` is stored in header byte 7 and `StegoHeader` carries bits/encryption/theme, so renderer and decoder must keep format constants in `format.rs` in sync.

### Build, test, CI map

- Core/CLI checks: `cargo test -p verstecken-core -p verstecken-cli`; `cargo clippy -p verstecken-core -p verstecken-cli --all-targets -- -D warnings`; `cargo fmt --all -- --check`.
- Native studio: `cargo test -p verstecken-app --features native`; clippy same targets; build `cargo build --release --locked -p verstecken-app --features native --bin verstecken-studio`.
- WASM/web: `cargo check -p verstecken-app --lib --target wasm32-unknown-unknown`; static site `trunk build --release` (CI pins Trunk `0.22.2`, `wasm-bindgen-cli` `0.2.130`; bump together).
- `.github/workflows/ci.yml` — on `main` push, PR, manual: rustfmt (Linux); core+CLI tests/clippy (Linux); native app tests/clippy/release build (Windows); WASM check + Trunk build (Linux) with `dist` artifact.
- `.github/workflows/pages.yml` — on `main` push/manual: Trunk build + `touch dist/.nojekyll` → deploy GitHub Pages.
- `.github/workflows/desktop.yml` — on push to `release` branch or `v*` tags, or manual:
  - matrix builds desktop Linux x86_64 (`ubuntu-22.04`, apt X11/Wayland/EGL deps), Windows x86_64, macOS universal (`lipo` arm64+x86_64 into `Verstecken Studio.app`, ad-hoc `codesign`, Info.plist version read from `Cargo.toml`); uploads platform archives as artifacts.
  - `release` job runs only on `push` to `refs/heads/release` or `refs/tags/v*`: resolves tag from tag name or `v<workspace version>`, downloads artifacts, writes `SHA256SUMS.txt`, creates GitHub Release with `--target $GITHUB_SHA` if missing, uploads assets with `--clobber`.
  - Version/release flow: change `version` in root `Cargo.toml` on `main` → push `main` → fast-forward/push `release` branch (or push a `v<version>` tag) to trigger builds and publish GitHub Release. Current series is `v0.1.0`.
- Web gotchas: preserve the `index.html` HiDPI canvas resize script (otherwise canvas backing store vs CSS/DPR drifts pointer coordinates); keep native-only imports behind `cfg(not(target_arch = "wasm32"))` / `native` feature; update both EN and ZH UI strings together.
