//! Verstecken core: file steganography inside procedural artwork.
//!
//! * [`encode`] paints a fresh Lumen Bloom cover sized to the payload, packs an
//!   authenticated (optionally encrypted) blob into its low RGB bits, and
//!   returns the lossless PNG plus the raw pixels for preview.
//! * [`decode`] reads any PNG produced by Verstecken, authenticates/decrypts the
//!   blob, and returns the original file name and bytes.
//! * [`render_cover`] paints the cover without embedding anything.
//!
//! Everything here is pure Rust with no platform dependencies, so the exact
//! same implementation powers the CLI, the native egui app, and the web build.

mod error;
mod format;
mod pattern;
mod png_io;
mod stream;

// `web-time` is `std::time::Instant` on native and performance.now() on WASM;
// std Instant panics on wasm32-unknown-unknown.
use web_time::Instant;

pub use error::VersteckenError;
pub use format::{
    HEADER_LEN, MAGIC, MAX_NAME_BYTES, MAX_SIDE, MIN_SIDE, StegoHeader, VERSION, inspect_rgb,
    sanitize_file_name,
};
pub use pattern::{Theme, render_cover};
pub use png_io::{decode_png_rgb, encode_png_rgb};
pub use stream::capacity_bytes;

pub(crate) use format::validate_bits;

/// Interactive fidelity presets. Fewer bits per channel preserve more of the
/// artwork; more bits fit larger payloads into the same canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Fidelity {
    /// 1 bit per channel: the most faithful artwork, smallest capacity.
    Gallery,
    /// 2 bits per channel: visually indistinguishable on this artwork.
    #[default]
    Balanced,
    /// 3 bits per channel: highest capacity, slightly softer micro-texture.
    Compact,
}

impl Fidelity {
    pub const ALL: [Fidelity; 3] = [Fidelity::Gallery, Fidelity::Balanced, Fidelity::Compact];

    pub const fn bits(self) -> u8 {
        match self {
            Fidelity::Gallery => 1,
            Fidelity::Balanced => 2,
            Fidelity::Compact => 3,
        }
    }

    pub const fn from_bits(bits: u8) -> Option<Self> {
        match bits {
            1 => Some(Fidelity::Gallery),
            2 => Some(Fidelity::Balanced),
            3 => Some(Fidelity::Compact),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Fidelity::Gallery => "Gallery",
            Fidelity::Balanced => "Balanced",
            Fidelity::Compact => "Compact",
        }
    }
}

/// Canvas capacity in whole bytes for a square carrier.
pub fn capacity_for_side(side: u32, bits: u8) -> usize {
    let pixels = (side as usize).saturating_mul(side as usize);
    capacity_bytes(pixels.saturating_mul(3), bits)
}

/// Smallest square canvas (steps of 64 px, within [`MIN_SIDE`]..=[`MAX_SIDE`])
/// that holds `stream_len` bytes at `bits` per channel.
pub fn choose_side(stream_len: usize, bits: u8) -> Result<u32, VersteckenError> {
    validate_bits(bits)?;
    let required_pixels = (stream_len.saturating_mul(8)).div_ceil(3 * bits as usize) as u64;
    let mut side = (required_pixels as f64).sqrt().ceil() as u32;
    side = side.max(MIN_SIDE).div_ceil(64) * 64;
    if side > MAX_SIDE {
        let capacity = capacity_for_side(MAX_SIDE, bits);
        return Err(VersteckenError::PayloadTooLarge {
            needed: stream_len,
            capacity,
            bits,
        });
    }
    if capacity_for_side(side, bits) < stream_len {
        // Rounding guard (64-px step should already guarantee this).
        side += 64;
        if side > MAX_SIDE {
            return Err(VersteckenError::PayloadTooLarge {
                needed: stream_len,
                capacity: capacity_for_side(MAX_SIDE, bits),
                bits,
            });
        }
    }
    Ok(side)
}

/// Everything the UI needs to show capacity before any pixels are painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanvasPlan {
    pub side: u32,
    pub capacity_bytes: usize,
    pub stream_bytes: usize,
    pub payload_bytes: usize,
    pub bits: u8,
    pub encrypted: bool,
}

impl CanvasPlan {
    /// Fraction of usable stream capacity consumed, in `0.0..=1.0`.
    pub fn fill_ratio(&self) -> f32 {
        if self.capacity_bytes == 0 {
            0.0
        } else {
            (self.stream_bytes as f32 / self.capacity_bytes as f32).clamp(0.0, 1.0)
        }
    }
}

/// Plan the automatic canvas for a payload. `file_name` is sanitized the same
/// way [`encode`] will sanitize it, so the numbers match the final artwork.
pub fn plan_canvas(
    file_name: &str,
    payload_len: usize,
    encrypted: bool,
    bits: u8,
) -> Result<CanvasPlan, VersteckenError> {
    validate_bits(bits)?;
    let name = sanitize_file_name(file_name)?;
    let stream_bytes = format::stream_len_for(name.len(), payload_len, encrypted);
    let side = choose_side(stream_bytes, bits)?;
    Ok(CanvasPlan {
        side,
        capacity_bytes: capacity_for_side(side, bits),
        stream_bytes,
        payload_bytes: payload_len,
        bits,
        encrypted,
    })
}

/// Validate a caller-supplied canvas side against a stream length.
pub fn plan_fixed_side(
    stream_len: usize,
    bits: u8,
    side: u32,
) -> Result<CanvasPlan, VersteckenError> {
    validate_bits(bits)?;
    if !(MIN_SIDE..=MAX_SIDE).contains(&side) || !side.is_multiple_of(64) {
        return Err(VersteckenError::InvalidSide);
    }
    let capacity = capacity_for_side(side, bits);
    if stream_len > capacity {
        return Err(VersteckenError::CanvasTooSmall {
            needed: stream_len,
            capacity,
        });
    }
    Ok(CanvasPlan {
        side,
        capacity_bytes: capacity,
        stream_bytes: stream_len,
        payload_bytes: stream_len.saturating_sub(HEADER_LEN),
        bits,
        encrypted: false,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct EncodeRequest<'a> {
    pub payload: &'a [u8],
    pub file_name: &'a str,
    /// Empty string = no encryption (checksummed only).
    pub password: &'a str,
    pub bits: u8,
    pub theme: Theme,
    /// `None` picks the smallest suitable canvas automatically.
    pub side: Option<u32>,
}

/// Finished artwork plus the data needed by a UI to preview and save it.
#[derive(Clone, Debug)]
pub struct EncodedArt {
    /// Lossless PNG bytes to save or download.
    pub png: Vec<u8>,
    /// The embedded RGB pixels at canvas resolution.
    pub rgb: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub bits: u8,
    pub theme: Theme,
    pub encrypted: bool,
    pub payload_name: String,
    pub payload_bytes: usize,
    pub capacity_bytes: usize,
    pub capacity_used_bytes: usize,
    pub elapsed_ms: f64,
}

/// Plan, paint, embed, and encode a new Verstecken PNG.
pub fn encode(request: EncodeRequest<'_>) -> Result<EncodedArt, VersteckenError> {
    let started = Instant::now();
    validate_bits(request.bits)?;
    let name = sanitize_file_name(request.file_name)?;
    let (stream, header) = format::build_stream(
        request.payload,
        &name,
        request.password,
        request.bits,
        request.theme,
    )?;
    let stream_len = stream.len();
    let side = match request.side {
        Some(side) => {
            if !(MIN_SIDE..=MAX_SIDE).contains(&side) || !side.is_multiple_of(64) {
                return Err(VersteckenError::InvalidSide);
            }
            let capacity = capacity_for_side(side, request.bits);
            if stream_len > capacity {
                return Err(VersteckenError::CanvasTooSmall {
                    needed: stream_len,
                    capacity,
                });
            }
            side
        }
        None => choose_side(stream_len, request.bits)?,
    };

    let mut rgb = pattern::render_cover(request.theme, side, side);
    stream::embed_stream(&mut rgb, &stream, request.bits)?;
    let png = png_io::encode_png_rgb(&rgb, side, side)?;

    Ok(EncodedArt {
        png,
        rgb,
        width: side,
        height: side,
        bits: request.bits,
        theme: request.theme,
        encrypted: header.encrypted,
        payload_name: name,
        payload_bytes: request.payload.len(),
        capacity_bytes: capacity_for_side(side, request.bits),
        capacity_used_bytes: stream_len,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

/// A recovered file and facts about the carrier it came from.
#[derive(Clone, Debug)]
pub struct DecodedFile {
    pub name: String,
    pub data: Vec<u8>,
    pub encrypted: bool,
    pub bits: u8,
    pub theme: Theme,
    pub width: u32,
    pub height: u32,
    pub payload_bytes: usize,
    pub stream_bytes: usize,
    pub capacity_bytes: usize,
    pub elapsed_ms: f64,
}

/// Decode a Verstecken PNG. PNG bytes are lossless; re-encoded JPEG/WEBP/resized
/// copies will not reveal the payload.
pub fn decode(png_bytes: &[u8], password: &str) -> Result<DecodedFile, VersteckenError> {
    let started = Instant::now();
    let (rgb, width, height) = png_io::decode_png_rgb(png_bytes)?;
    let (header, name, data) = format::open_rgb(&rgb, password)?;
    let capacity_bytes = capacity_bytes(rgb.len(), header.bits);
    Ok(DecodedFile {
        name,
        payload_bytes: data.len(),
        data,
        encrypted: header.encrypted,
        bits: header.bits,
        theme: header.theme,
        width,
        height,
        stream_bytes: header.stream_len(),
        capacity_bytes,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Header-only inspection of a Verstecken PNG (does not decrypt or verify content).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inspection {
    pub header: StegoHeader,
    pub width: u32,
    pub height: u32,
    pub capacity_bytes: usize,
}

impl Inspection {
    pub fn stream_bytes(&self) -> usize {
        self.header.stream_len()
    }

    pub fn fill_ratio(&self) -> f32 {
        if self.capacity_bytes == 0 {
            0.0
        } else {
            (self.stream_bytes() as f32 / self.capacity_bytes as f32).clamp(0.0, 1.0)
        }
    }
}

/// Inspect a Verstecken PNG's header without needing a password.
pub fn inspect(png_bytes: &[u8]) -> Result<Inspection, VersteckenError> {
    let (rgb, width, height) = png_io::decode_png_rgb(png_bytes)?;
    let header = format::inspect_rgb(&rgb)?;
    Ok(Inspection {
        header,
        width,
        height,
        capacity_bytes: capacity_bytes(rgb.len(), header.bits),
    })
}

/// Maximum payload size in bytes that fits in a `side` canvas at `bits` per
/// channel, assuming a short file name and the given encryption mode.
pub fn max_payload_for_side(side: u32, bits: u8, encrypted: bool) -> usize {
    let capacity = capacity_for_side(side, bits);
    let overhead = 2 + 16; // conservative name allowance
    let meta = if encrypted { 16 + 16 } else { 8 };
    capacity.saturating_sub(HEADER_LEN + overhead + meta)
}
