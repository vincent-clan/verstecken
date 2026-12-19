use thiserror::Error;

use crate::format::MAX_SIDE;

/// Everything that can go wrong while sealing or revealing a file.
#[derive(Debug, Error)]
pub enum VersteckenError {
    #[error("file name is empty")]
    InvalidFileName,
    #[error("bits per channel must be 1, 2 or 3 (got {0})")]
    InvalidBits(u8),
    #[error("canvas side must be between 768 and {MAX_SIDE} pixels, in steps of 64")]
    InvalidSide,
    #[error("canvas is too small: {needed} bytes needed, {capacity} bytes available")]
    CanvasTooSmall { needed: usize, capacity: usize },
    #[error(
        "payload needs {needed} bytes but a {bits}-bit canvas holds at most {capacity} bytes; use a higher-capacity fidelity or split the file"
    )]
    PayloadTooLarge {
        needed: usize,
        capacity: usize,
        bits: u8,
    },
    #[error("not a PNG image")]
    NotPng,
    #[error("could not decode PNG: {0}")]
    Image(String),
    #[error("could not encode PNG: {0}")]
    PngEncode(String),
    #[error("this PNG does not contain a Verstecken payload")]
    NoPayload,
    #[error("unsupported Verstecken format version {0}")]
    UnsupportedVersion(u8),
    #[error("invalid Verstecken header")]
    InvalidHeader,
    #[error("a password is required to reveal this file")]
    PasswordRequired,
    #[error("wrong password, or the hidden data is damaged")]
    DecryptFailed,
    #[error("the hidden data is damaged (integrity check failed)")]
    Corrupt,
    #[error("hidden file name is invalid")]
    InvalidBundle,
    #[error("random number generator failed: {0}")]
    Random(String),
    #[error("key derivation failed: {0}")]
    KeyDerivation(String),
}
