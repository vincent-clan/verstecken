<div align="center">

# Verstecken

**Hide files in light.**

File steganography woven into *Lumen Bloom* — original procedural artwork painted in Rust,
shared by a native egui desktop studio and a browser app.

[Web app](https://vincent-clan.github.io/verstecken/) · [中文](README.zh-CN.md) · [CLI](#command-line) · [Format](#format--security)

[![CI](https://github.com/vincent-clan/verstecken/actions/workflows/ci.yml/badge.svg)](https://github.com/vincent-clan/verstecken/actions/workflows/ci.yml)
[![Desktop](https://github.com/vincent-clan/verstecken/actions/workflows/desktop.yml/badge.svg)](https://github.com/vincent-clan/verstecken/actions/workflows/desktop.yml)
[![Pages](https://github.com/vincent-clan/verstecken/actions/workflows/pages.yml/badge.svg)](https://github.com/vincent-clan/verstecken/actions/workflows/pages.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-7de8d3.svg)](LICENSE)

</div>

![Verstecken Studio — hiding a file in Lumen Bloom](assets/screenshot.png)

*Verstecken* is German for **to hide**. It seals any file inside the low bits of a freshly
painted Lumen Bloom PNG, encrypts it when you give it a password, and reveals it again — all
locally, with no server, uploads, or telemetry.

The project is a ground-up **Rust** rewrite of the LSB image-steganography idea: a single pure
Rust core powers a native **egui/eframe** desktop app, a **WASM** web app, and a **CLI**. Instead
of reusing a duck cartoon, every carrier is an original painting generated at the exact
resolution needed for your payload.

## Highlights

- **Beautiful original carrier art.** Lumen Bloom is a six-petal iridescent flower around a
  pearl, with four palettes: *Nocturne*, *Aurora*, *Ember*, and *Tide*. It is rendered purely in
  Rust with polynomial fast-math, so native and web produce bit-identical pixels.
- **Fast by construction.** Bit packing is one linear pass over the payload (no per-bit pixel
  search). A 1 MiB file seals in roughly **0.2 s** in the native CLI, including painting a
  960 × 960 carrier and writing the PNG. PNG encoding uses fast deflate + adaptive filtering
  (≈ 12 ms for a 1024² cover on the development machine).
- **Adaptive canvas.** The square canvas grows in 64 px steps from 768 to 3072 px, just large
  enough for the payload at the selected fidelity. Small files stay small; large files fit
  without a separate “pixel container” mode.
- **Real encryption, not XOR.** Passwords derive a 256-bit key with **Argon2id** (19 MiB,
  t = 2, p = 1) and encrypt the file name plus contents with **XChaCha20-Poly1305**. The 12-byte
  carrier header is authenticated as AAD, and a fresh random salt and 24-byte nonce are used for
  every seal.
- **Integrity in plain mode too.** Without a password, a keyless **BLAKE3-64** checksum covers
  the header and bundle, so damaged or mistaken images fail cleanly instead of yielding garbage.
- **Native + web, one UI.** The same egui studio runs as a desktop window (`verstecken-studio`)
  and in the browser. The web build handles file picking, drag-and-drop, and downloads entirely
  client-side.
- **Bilingual studio.** English and 中文, with embedded Fraunces, Manrope, and Noto Sans SC
  (subset) fonts so the UI looks identical on every OS.
- **Scriptable CLI.** `verstecken encode | decode | inspect | preview` for automation and
  benchmarks.

## Quick start

### Web

Open **<https://vincent-clan.github.io/verstecken/>**. Everything — painting, Argon2id,
encryption, PNG encoding — runs in your browser tab. Files never leave the device.

### Native desktop studio

Requires a recent stable Rust toolchain (developed with Rust 1.100 / edition 2024).

```bash
cargo run --release -p verstecken-app --features native --bin verstecken-studio
```

The release binary is `target/release/verstecken-studio` (`.exe` on Windows). The window icon is
painted from the same Lumen Bloom generator as the carriers.

Prebuilt desktop archives for Windows x86_64, Linux x86_64, and macOS (universal `.app`) are
built by the [Desktop build workflow](https://github.com/vincent-clan/verstecken/actions/workflows/desktop.yml).
Pushing to the `release` branch (or a `v*` tag) builds them and publishes them to
[GitHub Releases](https://github.com/vincent-clan/verstecken/releases) with `SHA256SUMS.txt`; the
`release` branch derives its tag as `v<version>` from `Cargo.toml` (currently `v0.1.0`). Every run
also uploads the archives as workflow artifacts, and `workflow_dispatch` builds them without
publishing a release. The macOS app is ad-hoc signed, not notarized — on first launch, right-click
it and choose **Open**.

### Command line

```bash
cargo install --path crates/verstecken-cli --locked
# binary: verstecken
```

```text
verstecken encode <INPUT> [-o OUT.png] [--theme nocturne|aurora|ember|tide]
                  [--fidelity gallery|balanced|compact] [--bits 1..=3]
                  [--password <PW>] [--size 768..=3072] [--force]
verstecken decode <CARRIER.png> [-o FILE_OR_DIR] [--password <PW>] [--force]
verstecken inspect <CARRIER.png>
verstecken preview <OUT.png> [--theme ...] [--size 1024] [--force]
```

Examples:

```bash
# Hide a report, encrypted, into Tide at the default 2-bit fidelity.
export VERSTECKEN_PASSWORD='correct horse battery staple'   # avoids shell history
verstecken encode ./report.pdf -o ./report-art.png --theme tide
verstecken inspect ./report-art.png
verstecken decode ./report-art.png -o ./recovered/            # writes recovered/report.pdf
```

On Windows PowerShell: `$env:VERSTECKEN_PASSWORD = "…"`. `--password` also works, and
`VERSTECKEN_LANG=zh` or `--zh` starts the desktop app in Chinese.

`encode` prints the canvas, capacity used, security mode and elapsed time. Without a password it
explicitly warns that the payload is only obfuscated and checksummed, not confidential.

## The studio

1. **Hide** — drop or choose any file, pick one of four palettes and a fidelity preset. The
   panel shows the canvas that will be painted, a live capacity bar, and whether the payload is
   encrypted. Add an optional password and press **Seal inside artwork**. The finished PNG can be
   saved from the gallery footer; the in-memory result includes the exact pixels that were
   encoded.
2. **Reveal** — choose or drop a Verstecken PNG (original, untouched), enter the password if one
   was set, and press **Reveal hidden file**. The hidden file name and bytes are restored and can
   be saved. Wrong passwords, missing passwords, and damaged carriers produce specific,
   actionable messages.

Native builds support drag-and-drop onto the window with a drop overlay. The web build supports
click-to-browse, drag-and-drop, and Blob downloads. The layout is responsive: a two-column studio
on wide screens and a stacked flow below 1000 px.

### Carrier: Lumen Bloom

| Theme | Mood |
| --- | --- |
| **Nocturne** | Midnight teal and orchid light |
| **Aurora** | Polar jade dissolving into pale gold |
| **Ember** | Coral heat over deep plum dusk |
| **Tide** | Glacier blue with a shell-pink afterglow |

<p align="center">
  <img src="assets/themes.png" alt="Lumen Bloom in Nocturne, Aurora, Ember and Tide" width="840">
</p>

The artwork is deterministic, fully opaque RGB, and resolution-independent: 768 px previews and
3072 px carriers share the same composition, with anti-aliasing, grain, and star dust scaled to
the pixel grid. Fine grain and continuous gradients give the low-bit edits good cover; the 2-bit
default is visually lossless, while 3-bit trades a little micro-texture for 1.5× capacity.

## Fidelity & capacity

| Preset | Bits / channel | Max payload (3072²) | Notes |
| --- | --- | --- | --- |
| Gallery | 1 | ≈ 3.3 MiB | Most faithful artwork, smallest capacity |
| **Balanced** (default) | 2 | ≈ 6.7 MiB | Visually indistinguishable on Lumen Bloom |
| Compact | 3 | ≈ 10.1 MiB | Highest capacity, slightly softer micro-texture |

The minimum 768² canvas holds 216 KiB / 432 KiB / 648 KiB respectively. The canvas is the
smallest multiple of 64 px that fits the stream (header + blob), then rounded to 64 px steps.
`--size` (CLI) allows a fixed canvas; it must be 768–3072 px and a multiple of 64.

## Format & security

The payload lives in the low `bits` bits of every RGB byte (alpha is never used), walking pixels
row-major and channels R → G → B. Bits are consumed **LSB-first** and packed densely across byte
boundaries, so the mapping is a single linear pass. Everything is little-endian.

```text
Carrier stream
┌──────────────── 12-byte header ────────────────┐┌──────────── blob_len bytes ────────────┐
│ "VSTK" │ ver=1 │ bits │ flags │ theme │ blob_len (u32) │ blob …                              │
└───────────────────────────────────────────────┘└─────────────────────────────────────────┘

flags bit 0 = encrypted, theme = 0 Nocturne / 1 Aurora / 2 Ember / 3 Tide

Bundle (plaintext of the blob):
  name_len (u16) │ file name (UTF-8, ≤ 255 bytes) │ file bytes …

Plain blob:
  bundle │ BLAKE3-64( "verstecken-v1-checksum\0" │ header │ bundle )

Encrypted blob:
  salt (16) │ XChaCha20 nonce (24) │ AEAD ciphertext(bundle, AAD = header, tag 16)
```

- **Key derivation:** Argon2id v0x13, memory 19 MiB, iterations 2, parallelism 1, 32-byte output.
- **AEAD:** XChaCha20-Poly1305 with a fresh 16-byte salt and 24-byte nonce per seal from the OS
  CSPRNG (`getrandom`). The header is authenticated, so tampering with theme, bits, length, etc.
  is detected before decryption succeeds.
- **File names:** only the basename is stored; control characters are stripped, Windows-reserved
  characters become `_`, and names are capped at 255 UTF-8 bytes without splitting code points.
  On reveal the name is sanitized again before it is ever offered to a save dialog.
- **Error reporting:** missing password (`PasswordRequired`), wrong key/tampered ciphertext
  (`DecryptFailed`), bad checksum (`Corrupt`), non-PNG, not-a-carrier (`NoPayload`), and
  malformed headers are distinct errors in the library, translated in the studio.

### Honest limitations

- **PNG only, and fragile to editing.** This is spatial-domain LSB steganography, not watermarking.
  Re-saving a carrier as JPEG/WebP, resizing, cropping, colour-managing, or applying a filter
  destroys or scrambles the payload. Keep the original PNG exactly as Verstecken wrote it.
  Integrity checks detect this; they cannot repair it.
- **Steganography is not invisibility.** LSB embedding changes low bits of real pixels; a
  determined analyst with the original cover or strong statistical tools may detect that *some*
  data is embedded. Encryption protects *what* is hidden, and a wrong password reveals nothing
  about the plaintext beyond the header fields (version, bits, theme, blob length).
- **Password strength matters.** Argon2id is memory-hard, but a weak password remains weak.
  There is no key escrow or recovery.
- **No password = no confidentiality.** Plain mode only hides and checksums; anyone who knows the
  format can extract the file. The studio labels this state and the CLI warns.
- **Size bounds.** Payloads larger than the Compact maximum on a 3072² canvas are rejected with a
  clear error; split the file or increase capacity in a future format version.

## Command line reference

`verstecken encode`

| Flag | Meaning |
| --- | --- |
| `-o, --output <PATH>` | Output PNG (default `<stem>-verstecken.png` in the current directory) |
| `--password <PW>` | Encrypt with password; `VERSTECKEN_PASSWORD` env is read automatically |
| `--theme <THEME>` | `nocturne` (default), `aurora`, `ember`, `tide` |
| `--fidelity <PRESET>` | `gallery`, `balanced` (default), `compact` |
| `--bits <1..=3>` | Explicit bits per channel (conflicts with `--fidelity`) |
| `--size <PX>` | Fixed canvas side, 768–3072, multiple of 64 (default auto) |
| `--force` | Overwrite an existing output |

`verstecken decode` accepts `-o <FILE_OR_DIR>` (an existing directory, a path ending in a
separator, or a non-existent extension-less name means directory), `--password` /
`VERSTECKEN_PASSWORD`, and `--force`. `verstecken inspect` prints header facts without needing a
password. `verstecken preview` paints a cover with no payload.

## Building the web app

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # matches Cargo.lock
trunk serve --open            # http://127.0.0.1:8080
trunk build --release         # static site in dist/ (relative URLs, Pages-ready)
```

`index.html` loads the `verstecken-app` cdylib crate through Trunk. The wasm-bindgen bridge lives
in `crates/verstecken-app/src/platform.rs` (file input, Blob download, drag-and-drop, locale
detection); `#[wasm_bindgen(start)] web_start` in `src/lib.rs` boots the eframe `WebRunner`.

If you change dependencies and Cargo updates `wasm-bindgen`, install the matching
`wasm-bindgen-cli` version (Trunk normally downloads it automatically).

## Repository layout

```text
crates/
  verstecken-core/   format, crypto (Argon2id + XChaCha20-Poly1305 + BLAKE3), bit stream, PNG I/O,
                     Lumen Bloom renderer, round-trip + tamper tests
  verstecken-cli/    `verstecken` command-line tool
  verstecken-app/    shared egui/eframe studio + native entry (`verstecken-studio`)
                     + web platform bridge and wasm start
assets/fonts/        OFL-licensed embedded fonts (Fraunces, Manrope, Noto Sans SC subsets)
index.html           Trunk entry + styled loading screen
Trunk.toml           Trunk build config (relative public URL)
.github/workflows/   CI + Desktop builds/releases + GitHub Pages deployment
```

## Development

```bash
# Core + CLI unit/integration tests (format, crypto, tamper detection, PNG, bit packing)
cargo test -p verstecken-core -p verstecken-cli

# Studio: native UI tests + clippy
cargo test -p verstecken-app --features native
cargo clippy -p verstecken-core -p verstecken-cli --all-targets -- -D warnings
cargo clippy -p verstecken-app --features native --all-targets -- -D warnings

# WASM compile check
rustup target add wasm32-unknown-unknown
cargo check -p verstecken-app --lib --target wasm32-unknown-unknown

# Static web build
trunk build --release
```

Benchmark a cover render + PNG encode (release):

```bash
cargo run --release -p verstecken-core --example preview -- nocturne 1024 /tmp/cover.png
```

The native renderer parallelises independent row bands across available CPU cores and uses
polynomial fast-math (`sin`, `exp2`, `atan2`) to keep WASM rendering interactive. PNG output is
lossless RGB8; the preview gallery downscales large finished canvases only for the GPU texture.

## Fonts & licenses

- Code and generated artwork: **MIT** (see [LICENSE](LICENSE)).
- Embedded fonts are **SIL Open Font License 1.1**: Fraunces, Manrope, and Noto Sans SC, subset
  to Latin/CJK ranges used by the studio. License texts and provenance live in
  [`assets/fonts/`](assets/fonts/README.md).

## Responsible use

Verstecken is built for personal privacy: keeping sensitive files inside a picture you control,
or sending a file inside a lossless image without a cloud service. Do not use it to violate local
laws, infringe copyrights or others’ rights, or harm others. You are responsible for how you use
it.
