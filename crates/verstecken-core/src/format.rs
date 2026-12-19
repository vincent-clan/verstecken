//! On-canvas format and authenticated envelope.
//!
//! Stream layout (all bytes little-endian):
//!
//! ```text
//! header (12 bytes)
//!   0..4   magic "VSTK"
//!   4      version (1)
//!   5      bits per channel (1..=3)
//!   6      flags: bit 0 = encrypted
//!   7      artwork theme id
//!   8..12  blob length (u32)
//! blob (blob_len bytes)
//!   plain:     name_len(u16) | name(UTF-8) | file bytes | blake3-64(header || bundle)
//!   encrypted: salt(16) | nonce(24) | XChaCha20-Poly1305(bundle, aad = header)
//! ```

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use zeroize::Zeroizing;

use crate::{Theme, VersteckenError, stream};

pub const MAGIC: [u8; 4] = *b"VSTK";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 12;
pub const MIN_SIDE: u32 = 768;
pub const MAX_SIDE: u32 = 3072;
pub const MAX_NAME_BYTES: usize = 255;

pub(crate) const TAG_LEN: usize = 16;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const CHECK_LEN: usize = 8;
const ENCRYPTED_PREFIX_LEN: usize = SALT_LEN + NONCE_LEN;

// Argon2id parameters tuned for interactive use in both native and WASM builds.
const KDF_MEMORY_KIB: u32 = 19 * 1024;
const KDF_PASSES: u32 = 2;
const KDF_LANES: u32 = 1;

const FLAG_ENCRYPTED: u8 = 1 << 0;

#[inline]
pub(crate) fn validate_bits(bits: u8) -> Result<(), VersteckenError> {
    if matches!(bits, 1..=3) {
        Ok(())
    } else {
        Err(VersteckenError::InvalidBits(bits))
    }
}

/// Stego header stored at the start of the pixel stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StegoHeader {
    pub version: u8,
    pub bits: u8,
    pub encrypted: bool,
    pub theme: Theme,
    pub blob_len: u32,
}

impl StegoHeader {
    pub fn new(
        bits: u8,
        encrypted: bool,
        theme: Theme,
        blob_len: usize,
    ) -> Result<Self, VersteckenError> {
        let blob_len = u32::try_from(blob_len).map_err(|_| VersteckenError::InvalidHeader)?;
        Ok(Self {
            version: VERSION,
            bits,
            encrypted,
            theme,
            blob_len,
        })
    }

    pub fn to_bytes(self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[0..4].copy_from_slice(&MAGIC);
        out[4] = self.version;
        out[5] = self.bits;
        out[6] = if self.encrypted { FLAG_ENCRYPTED } else { 0 };
        out[7] = self.theme.id();
        out[8..12].copy_from_slice(&self.blob_len.to_le_bytes());
        out
    }

    pub fn from_bytes(bytes: &[u8; HEADER_LEN]) -> Result<Self, VersteckenError> {
        if bytes[0..4] != MAGIC {
            return Err(VersteckenError::NoPayload);
        }
        if bytes[4] != VERSION {
            return Err(VersteckenError::UnsupportedVersion(bytes[4]));
        }
        validate_bits(bytes[5])?;
        if bytes[6] & !FLAG_ENCRYPTED != 0 {
            return Err(VersteckenError::InvalidHeader);
        }
        let theme = Theme::from_id(bytes[7]).ok_or(VersteckenError::InvalidHeader)?;
        let blob_len = u32::from_le_bytes(bytes[8..12].try_into().expect("4-byte slice"));
        if blob_len == 0 {
            return Err(VersteckenError::InvalidHeader);
        }
        Ok(Self {
            version: bytes[4],
            bits: bytes[5],
            encrypted: bytes[6] & FLAG_ENCRYPTED != 0,
            theme,
            blob_len,
        })
    }

    /// Bytes of stream consumed by header plus blob.
    pub fn stream_len(&self) -> usize {
        HEADER_LEN + self.blob_len as usize
    }
}

/// Keep only the final path component and restrict it to a safe, UTF-8-bounded
/// length. The name is metadata, never a path the decoder is allowed to trust.
pub fn sanitize_file_name(raw: &str) -> Result<String, VersteckenError> {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw)
        .trim_matches(|c: char| c.is_control() || c == '\0');
    let mut cleaned = String::with_capacity(base.len().min(MAX_NAME_BYTES));
    for ch in base.chars() {
        if ch.is_control() {
            continue;
        }
        let replacement = matches!(ch, ':' | '*' | '?' | '"' | '<' | '>' | '|');
        let ch = if replacement { '_' } else { ch };
        if cleaned.len() + ch.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        cleaned.push(ch);
    }
    let cleaned = cleaned.trim();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return Err(VersteckenError::InvalidFileName);
    }
    Ok(cleaned.to_owned())
}

fn pack_bundle(name: &str, payload: &[u8]) -> Result<Vec<u8>, VersteckenError> {
    let name_bytes = name.as_bytes();
    let name_len = u16::try_from(name_bytes.len()).map_err(|_| VersteckenError::InvalidFileName)?;
    let mut bundle = Vec::with_capacity(2 + name_bytes.len() + payload.len());
    bundle.extend_from_slice(&name_len.to_le_bytes());
    bundle.extend_from_slice(name_bytes);
    bundle.extend_from_slice(payload);
    Ok(bundle)
}

fn unpack_bundle(bundle: &[u8]) -> Result<(String, Vec<u8>), VersteckenError> {
    if bundle.len() < 2 {
        return Err(VersteckenError::InvalidBundle);
    }
    let name_len = u16::from_le_bytes([bundle[0], bundle[1]]) as usize;
    if name_len == 0 || name_len > MAX_NAME_BYTES || 2 + name_len > bundle.len() {
        return Err(VersteckenError::InvalidBundle);
    }
    let name = std::str::from_utf8(&bundle[2..2 + name_len])
        .map_err(|_| VersteckenError::InvalidBundle)?;
    // Re-sanitize: a hostile carrier must not smuggle path traversal into a save dialog.
    let name = sanitize_file_name(name).map_err(|_| VersteckenError::InvalidBundle)?;
    Ok((name, bundle[2 + name_len..].to_vec()))
}

/// Plain blob length for a bundle.
pub fn plain_blob_len(bundle_len: usize) -> usize {
    bundle_len + CHECK_LEN
}

/// Encrypted blob length for a bundle.
pub fn encrypted_blob_len(bundle_len: usize) -> usize {
    ENCRYPTED_PREFIX_LEN + bundle_len + TAG_LEN
}

/// Exact stream length (header + blob) for a file with `name_len` UTF-8 bytes.
pub fn stream_len_for(name_len: usize, payload_len: usize, encrypted: bool) -> usize {
    let bundle_len = 2 + name_len + payload_len;
    let blob_len = if encrypted {
        encrypted_blob_len(bundle_len)
    } else {
        plain_blob_len(bundle_len)
    };
    HEADER_LEN + blob_len
}

fn derive_key(password: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, VersteckenError> {
    let params = Params::new(KDF_MEMORY_KIB, KDF_PASSES, KDF_LANES, Some(32))
        .map_err(|e| VersteckenError::KeyDerivation(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| VersteckenError::KeyDerivation(e.to_string()))?;
    Ok(key)
}

fn random_bytes(out: &mut [u8]) -> Result<(), VersteckenError> {
    getrandom::getrandom(out).map_err(|e| VersteckenError::Random(e.to_string()))
}

fn plain_checksum(header: &[u8; HEADER_LEN], bundle: &[u8]) -> [u8; CHECK_LEN] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"verstecken-v1-checksum\0");
    hasher.update(header);
    hasher.update(bundle);
    let digest = hasher.finalize();
    let mut out = [0u8; CHECK_LEN];
    out.copy_from_slice(&digest.as_bytes()[..CHECK_LEN]);
    out
}

/// Build the complete stream (header + blob) for a payload.
///
/// Returns the stream and its parsed header. With an empty password the payload
/// is plain (checksummed); with a non-empty password the bundle is encrypted
/// with XChaCha20-Poly1305 using an Argon2id-derived key.
pub fn build_stream(
    payload: &[u8],
    file_name: &str,
    password: &str,
    bits: u8,
    theme: Theme,
) -> Result<(Vec<u8>, StegoHeader), VersteckenError> {
    validate_bits(bits)?;
    let name = sanitize_file_name(file_name)?;
    let bundle = pack_bundle(&name, payload)?;
    let encrypted = !password.is_empty();

    if encrypted {
        let blob_len = encrypted_blob_len(bundle.len());
        let header = StegoHeader::new(bits, true, theme, blob_len)?;
        let header_bytes = header.to_bytes();

        let mut salt = [0u8; SALT_LEN];
        let mut nonce = [0u8; NONCE_LEN];
        random_bytes(&mut salt)?;
        random_bytes(&mut nonce)?;
        let key = derive_key(password, &salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&*key)
            .map_err(|e| VersteckenError::KeyDerivation(e.to_string()))?;
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &bundle,
                    aad: &header_bytes,
                },
            )
            .map_err(|_| VersteckenError::DecryptFailed)?;

        let mut stream = Vec::with_capacity(HEADER_LEN + blob_len);
        stream.extend_from_slice(&header_bytes);
        stream.extend_from_slice(&salt);
        stream.extend_from_slice(&nonce);
        stream.extend_from_slice(&ciphertext);
        debug_assert_eq!(stream.len(), header.stream_len());
        Ok((stream, header))
    } else {
        let blob_len = plain_blob_len(bundle.len());
        let header = StegoHeader::new(bits, false, theme, blob_len)?;
        let header_bytes = header.to_bytes();
        let checksum = plain_checksum(&header_bytes, &bundle);

        let mut stream = Vec::with_capacity(HEADER_LEN + blob_len);
        stream.extend_from_slice(&header_bytes);
        stream.extend_from_slice(&bundle);
        stream.extend_from_slice(&checksum);
        debug_assert_eq!(stream.len(), header.stream_len());
        Ok((stream, header))
    }
}

/// Parse stream length and header from the first bytes of an RGB carrier.
pub fn inspect_rgb(rgb: &[u8]) -> Result<StegoHeader, VersteckenError> {
    if rgb.len() < stream::channels_needed(HEADER_LEN, 1) {
        return Err(VersteckenError::NoPayload);
    }
    // The bit width is stored inside the header, so try each supported width.
    // A valid header has a 4-byte magic, which makes false positives negligible.
    for bits in 1..=3u8 {
        let stream_len = stream::channels_needed(HEADER_LEN, bits);
        if rgb.len() < stream_len {
            continue;
        }
        let raw = stream::extract_stream(rgb, HEADER_LEN, bits)?;
        let bytes: [u8; HEADER_LEN] = raw.try_into().expect("header length");
        if bytes[0..4] != MAGIC {
            continue;
        }
        let header = StegoHeader::from_bytes(&bytes)?;
        if header.bits != bits {
            return Err(VersteckenError::InvalidHeader);
        }
        if stream::channels_needed(header.stream_len(), header.bits) > rgb.len() {
            return Err(VersteckenError::Corrupt);
        }
        return Ok(header);
    }
    Err(VersteckenError::NoPayload)
}

/// Read the stream header using the candidate bit width and return both.
fn read_stream(rgb: &[u8], bits: u8) -> Result<(StegoHeader, Vec<u8>), VersteckenError> {
    let raw = stream::extract_stream(rgb, HEADER_LEN, bits)?;
    let bytes: [u8; HEADER_LEN] = raw.try_into().expect("header length");
    let header = StegoHeader::from_bytes(&bytes)?;
    if header.bits != bits {
        return Err(VersteckenError::InvalidHeader);
    }
    if stream::channels_needed(header.stream_len(), header.bits) > rgb.len() {
        return Err(VersteckenError::Corrupt);
    }
    let blob = stream::extract_stream(rgb, header.stream_len(), bits)?;
    Ok((header, blob))
}

/// Authenticate/decrypt a complete stream, returning the parsed file name and bytes.
pub fn open_stream(
    stream: &[u8],
    password: &str,
) -> Result<(StegoHeader, String, Vec<u8>), VersteckenError> {
    let bytes: [u8; HEADER_LEN] = stream
        .get(..HEADER_LEN)
        .ok_or(VersteckenError::Corrupt)?
        .try_into()
        .expect("header length");
    let header = StegoHeader::from_bytes(&bytes)?;
    let blob = stream.get(HEADER_LEN..).ok_or(VersteckenError::Corrupt)?;
    if blob.len() != header.blob_len as usize {
        return Err(VersteckenError::Corrupt);
    }

    let bundle = if header.encrypted {
        if password.is_empty() {
            return Err(VersteckenError::PasswordRequired);
        }
        if blob.len() < ENCRYPTED_PREFIX_LEN + TAG_LEN {
            return Err(VersteckenError::Corrupt);
        }
        let (salt, rest) = blob.split_at(SALT_LEN);
        let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
        let key = derive_key(password, salt)?;
        let cipher = XChaCha20Poly1305::new_from_slice(&*key)
            .map_err(|e| VersteckenError::KeyDerivation(e.to_string()))?;
        cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: &bytes,
                },
            )
            .map_err(|_| VersteckenError::DecryptFailed)?
    } else {
        if blob.len() < CHECK_LEN {
            return Err(VersteckenError::Corrupt);
        }
        let (bundle, checksum) = blob.split_at(blob.len() - CHECK_LEN);
        let expected = plain_checksum(&bytes, bundle);
        // Constant-time comparison is unnecessary for an unkeyed checksum, but cheap.
        if checksum != expected.as_slice() {
            return Err(VersteckenError::Corrupt);
        }
        bundle.to_vec()
    };

    let (name, payload) = unpack_bundle(&bundle)?;
    Ok((header, name, payload))
}

/// Extract and open a carrier, probing each supported bit width.
pub fn open_rgb(
    rgb: &[u8],
    password: &str,
) -> Result<(StegoHeader, String, Vec<u8>), VersteckenError> {
    let header = inspect_rgb(rgb)?;
    let (_, stream) = read_stream(rgb, header.bits)?;
    open_stream(&stream, password)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_roundtrips_and_rejects_bad_magic() {
        let header = StegoHeader::new(2, true, Theme::Tide, 1234).unwrap();
        let bytes = header.to_bytes();
        assert_eq!(StegoHeader::from_bytes(&bytes).unwrap(), header);
        let mut bad = bytes;
        bad[0] = b'X';
        assert!(matches!(
            StegoHeader::from_bytes(&bad),
            Err(VersteckenError::NoPayload)
        ));
    }

    #[test]
    fn file_names_are_reduced_to_safe_basenames() {
        assert_eq!(
            sanitize_file_name("C:\\Users\\me\\report.pdf").unwrap(),
            "report.pdf"
        );
        assert_eq!(sanitize_file_name("../../etc/passwd").unwrap(), "passwd");
        assert_eq!(sanitize_file_name("a:b?.txt").unwrap(), "a_b_.txt");
        assert!(sanitize_file_name("..").is_err());
        assert!(sanitize_file_name("   ").is_err());
    }

    #[test]
    fn plain_stream_roundtrips() {
        let (stream, header) =
            build_stream(b"hello verstecken", "notes.txt", "", 2, Theme::Nocturne).unwrap();
        assert!(!header.encrypted);
        let (parsed, name, data) = open_stream(&stream, "").unwrap();
        assert_eq!(parsed, header);
        assert_eq!(name, "notes.txt");
        assert_eq!(data, b"hello verstecken");
    }

    #[test]
    fn encrypted_stream_roundtrips_and_requires_password() {
        let (stream, header) = build_stream(
            b"top secret bytes",
            "secret.bin",
            "correct horse",
            2,
            Theme::Ember,
        )
        .unwrap();
        assert!(header.encrypted);

        let (_, name, data) = open_stream(&stream, "correct horse").unwrap();
        assert_eq!(name, "secret.bin");
        assert_eq!(data, b"top secret bytes");

        assert!(matches!(
            open_stream(&stream, ""),
            Err(VersteckenError::PasswordRequired)
        ));
        assert!(matches!(
            open_stream(&stream, "wrong horse"),
            Err(VersteckenError::DecryptFailed)
        ));
    }

    #[test]
    fn tampering_is_detected_in_both_modes() {
        let (plain, _) = build_stream(b"integrity matters", "a.txt", "", 2, Theme::Aurora).unwrap();
        let mut flipped = plain.clone();
        flipped[HEADER_LEN + 3] ^= 0x40;
        assert!(matches!(
            open_stream(&flipped, ""),
            Err(VersteckenError::Corrupt)
        ));

        let (encrypted, _) =
            build_stream(b"integrity matters", "a.txt", "pw", 2, Theme::Aurora).unwrap();
        let mut flipped = encrypted.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 0x01;
        assert!(matches!(
            open_stream(&flipped, "pw"),
            Err(VersteckenError::DecryptFailed)
        ));

        // Header is authenticated as AAD for encrypted payloads.
        let mut header_flip = encrypted.clone();
        header_flip[7] = Theme::Tide.id();
        assert!(matches!(
            open_stream(&header_flip, "pw"),
            Err(VersteckenError::DecryptFailed)
        ));
    }
}
