//! PNG encode/decode tuned for speed on both native and WASM targets.

use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};

use crate::VersteckenError;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Decode any PNG into tightly packed RGB8 pixels, discarding alpha.
pub fn decode_png_rgb(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), VersteckenError> {
    if bytes.len() < PNG_SIGNATURE.len() || bytes[..8] != PNG_SIGNATURE {
        return Err(VersteckenError::NotPng);
    }
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| VersteckenError::Image(e.to_string()))?;
    let rgb = img.to_rgb8();
    let (width, height) = (rgb.width(), rgb.height());
    if width == 0 || height == 0 {
        return Err(VersteckenError::Image("image has zero dimensions".into()));
    }
    Ok((rgb.into_raw(), width, height))
}

/// Encode tightly packed RGB8 pixels as a lossless PNG.
///
/// Fast deflate + adaptive row filtering keeps encoding interactive for
/// multi-megapixel canvases while remaining fully lossless.
pub fn encode_png_rgb(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, VersteckenError> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(3))
        .ok_or_else(|| VersteckenError::PngEncode("canvas dimensions overflow".into()))?;
    if rgb.len() != expected {
        return Err(VersteckenError::PngEncode(format!(
            "pixel buffer is {} bytes, expected {expected}",
            rgb.len()
        )));
    }

    let mut out = Vec::with_capacity(expected / 2);
    let encoder =
        PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive);
    encoder
        .write_image(rgb, width, height, ExtendedColorType::Rgb8)
        .map_err(|e| VersteckenError::PngEncode(e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_roundtrip_is_exact() {
        let mut rgb = Vec::new();
        for y in 0..37u32 {
            for x in 0..53u32 {
                rgb.extend_from_slice(&[
                    (x * 7 + y * 3) as u8,
                    ((x * 13) ^ (y * 29)) as u8,
                    (x.wrapping_mul(y) + 91) as u8,
                ]);
            }
        }
        let png = encode_png_rgb(&rgb, 53, 37).unwrap();
        let (decoded, w, h) = decode_png_rgb(&png).unwrap();
        assert_eq!((w, h), (53, 37));
        assert_eq!(decoded, rgb);
    }

    #[test]
    fn non_png_input_is_rejected() {
        let err = decode_png_rgb(b"not an image at all").unwrap_err();
        assert!(matches!(err, VersteckenError::NotPng));
    }
}
