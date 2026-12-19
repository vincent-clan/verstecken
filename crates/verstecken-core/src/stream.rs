//! Dense low-bit channel packing.
//!
//! The carrier holds one contiguous bit stream in the low `bits` bits of every
//! RGB channel, walking R, G, B in row-major order. Bits are consumed
//! least-significant-bit first, so packing and unpacking are single linear
//! passes with no per-bit pixel searches.

use crate::{VersteckenError, format::validate_bits};

/// Bytes that fit in an RGB buffer when `bits` low bits are used per channel.
#[inline]
pub fn capacity_bytes(rgb_len: usize, bits: u8) -> usize {
    if matches!(bits, 1..=3) {
        rgb_len.saturating_mul(bits as usize) / 8
    } else {
        0
    }
}

/// Number of channel bytes touched by `data_len` bytes at `bits` per channel.
#[inline]
pub fn channels_needed(data_len: usize, bits: u8) -> usize {
    (data_len.saturating_mul(8)).div_ceil(bits as usize)
}

/// Replace the low `bits` bits of each RGB channel with `data`.
pub fn embed_stream(rgb: &mut [u8], data: &[u8], bits: u8) -> Result<(), VersteckenError> {
    validate_bits(bits)?;
    if channels_needed(data.len(), bits) > rgb.len() {
        return Err(VersteckenError::CanvasTooSmall {
            needed: data.len(),
            capacity: capacity_bytes(rgb.len(), bits),
        });
    }

    let mask = ((1u16 << bits) - 1) as u8;
    let keep = !mask;
    let bits = bits as u32;

    let mut buffer = 0u64;
    let mut buffered = 0u32;
    let mut channel = 0usize;

    for &byte in data {
        buffer |= (byte as u64) << buffered;
        buffered += 8;
        while buffered >= bits {
            let chunk = (buffer & mask as u64) as u8;
            let slot = &mut rgb[channel];
            *slot = (*slot & keep) | chunk;
            channel += 1;
            buffer >>= bits;
            buffered -= bits;
        }
    }

    if buffered > 0 {
        let chunk = (buffer & mask as u64) as u8;
        let slot = &mut rgb[channel];
        *slot = (*slot & keep) | chunk;
    }

    Ok(())
}

/// Read `data_len` bytes from the low `bits` bits of each RGB channel.
pub fn extract_stream(rgb: &[u8], data_len: usize, bits: u8) -> Result<Vec<u8>, VersteckenError> {
    validate_bits(bits)?;
    if channels_needed(data_len, bits) > rgb.len() {
        return Err(VersteckenError::Corrupt);
    }

    let mask = ((1u16 << bits) - 1) as u64;
    let bits = bits as u32;

    let mut out = Vec::with_capacity(data_len);
    let mut buffer = 0u64;
    let mut buffered = 0u32;
    let mut channel = 0usize;

    for _ in 0..data_len {
        while buffered < 8 {
            let chunk = (rgb[channel] as u64) & mask;
            buffer |= chunk << buffered;
            buffered += bits;
            channel += 1;
        }
        out.push((buffer & 0xff) as u8);
        buffer >>= 8;
        buffered -= 8;
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_width_roundtrips() {
        let cover: Vec<u8> = (0..16384).map(|i| (i * 73 + 11) as u8).collect();
        let data: Vec<u8> = (0..700).map(|i| (i * 29 + 7) as u8).collect();

        for bits in 1..=3 {
            let mut rgb = cover.clone();
            embed_stream(&mut rgb, &data, bits).unwrap();
            assert_eq!(extract_stream(&rgb, data.len(), bits).unwrap(), data);

            // Only low `bits` bits may change.
            let mask = ((1u16 << bits) - 1) as u8;
            for (after, before) in rgb.iter().zip(&cover) {
                assert_eq!(after & !mask, before & !mask);
            }
        }
    }

    #[test]
    fn capacity_is_exact_for_three_bits() {
        // 3 bits per channel does not divide 8; the bit buffer must still emit
        // exactly capacity_bytes without reading past the buffer.
        for channels in 1..600 {
            let bits = 3;
            let capacity = capacity_bytes(channels, bits);
            let mut rgb = vec![0xA5; channels];
            let data: Vec<u8> = (0..capacity).map(|i| (i * 37 + 3) as u8).collect();
            embed_stream(&mut rgb, &data, bits).unwrap();
            assert_eq!(extract_stream(&rgb, capacity, bits).unwrap(), data);
        }
    }

    #[test]
    fn overflowing_data_is_rejected_without_modifying_the_cover() {
        let original = vec![0x5au8; 32];
        let mut rgb = original.clone();
        let err = embed_stream(&mut rgb, &[1, 2, 3, 4, 5, 6, 7, 8, 9], 2).unwrap_err();
        assert!(matches!(err, VersteckenError::CanvasTooSmall { .. }));
        assert_eq!(rgb, original);
    }
}
