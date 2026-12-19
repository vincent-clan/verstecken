use verstecken_core::{
    EncodeRequest, Fidelity, Theme, VersteckenError, capacity_for_side, decode, decode_png_rgb,
    encode, encode_png_rgb, inspect, plan_canvas, plan_fixed_side, render_cover,
    sanitize_file_name,
};

fn deterministic_bytes(len: usize, seed: u32) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9e37_79b9).wrapping_add(1);
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        out.push((x & 0xff) as u8);
    }
    out
}

#[test]
fn plain_roundtrip_preserves_bytes_name_and_art() {
    let payload = deterministic_bytes(180_000, 7);
    let art = encode(EncodeRequest {
        payload: &payload,
        file_name: "field-notes.bin",
        password: "",
        bits: Fidelity::Balanced.bits(),
        theme: Theme::Nocturne,
        side: None,
    })
    .unwrap();

    assert!(!art.encrypted);
    assert_eq!(art.width, art.height);
    assert_eq!(art.bits, 2);
    assert!(art.capacity_used_bytes <= art.capacity_bytes);
    assert!(art.capacity_used_bytes as f32 / art.capacity_bytes as f32 > 0.35);

    // The PNG is lossless and matches the in-memory pixels exactly.
    let (png_rgb, w, h) = decode_png_rgb(&art.png).unwrap();
    assert_eq!((w, h), (art.width, art.height));
    assert_eq!(png_rgb, art.rgb);

    // The embedded pixels differ from the untouched cover in their low bits only.
    let cover = render_cover(Theme::Nocturne, art.width, art.height);
    let mask = !((1u8 << art.bits) - 1);
    for (after, before) in art.rgb.iter().zip(&cover) {
        assert_eq!(after & mask, before & mask);
    }
    assert_ne!(art.rgb, cover);

    let decoded = decode(&art.png, "").unwrap();
    assert_eq!(decoded.name, "field-notes.bin");
    assert_eq!(decoded.data, payload);
    assert_eq!(decoded.theme, Theme::Nocturne);
    assert_eq!(decoded.bits, 2);
    assert!(!decoded.encrypted);
    assert_eq!(decoded.width, art.width);

    let info = inspect(&art.png).unwrap();
    assert_eq!(info.header.bits, 2);
    assert_eq!(info.header.theme, Theme::Nocturne);
    assert_eq!(
        info.header.blob_len as usize + verstecken_core::HEADER_LEN,
        art.capacity_used_bytes
    );
}

#[test]
fn encrypted_roundtrip_requires_the_right_password() {
    let payload = deterministic_bytes(40_000, 99);
    let art = encode(EncodeRequest {
        payload: &payload,
        file_name: "../../secrets/plan.pdf",
        password: "correct horse battery staple",
        bits: Fidelity::Balanced.bits(),
        theme: Theme::Tide,
        side: None,
    })
    .unwrap();

    assert!(art.encrypted);
    // Stored name is basename-only.
    assert_eq!(art.payload_name, "plan.pdf");

    let decoded = decode(&art.png, "correct horse battery staple").unwrap();
    assert_eq!(decoded.name, "plan.pdf");
    assert_eq!(decoded.data, payload);
    assert!(decoded.encrypted);

    assert!(matches!(
        decode(&art.png, ""),
        Err(VersteckenError::PasswordRequired)
    ));
    assert!(matches!(
        decode(&art.png, "wrong password"),
        Err(VersteckenError::DecryptFailed)
    ));

    // The plaintext must not appear anywhere in the carrier pixels or PNG.
    let needle = &payload[..64];
    assert!(!art.rgb.windows(needle.len()).any(|w| w == needle));
    assert!(!art.png.windows(needle.len()).any(|w| w == needle));
}

#[test]
fn every_theme_and_fidelity_roundtrips_including_empty_payload() {
    for theme in Theme::ALL {
        for fidelity in Fidelity::ALL {
            let payload = deterministic_bytes(2_500, 11);
            let art = encode(EncodeRequest {
                payload: &payload,
                file_name: "tiny.dat",
                password: "",
                bits: fidelity.bits(),
                theme,
                side: None,
            })
            .unwrap();
            let out = decode(&art.png, "").unwrap();
            assert_eq!(out.theme, theme);
            assert_eq!(out.bits, fidelity.bits());
            assert_eq!(out.data, payload);

            // Zero-byte files are valid payloads.
            let empty = encode(EncodeRequest {
                payload: &[],
                file_name: "empty.txt",
                password: "",
                bits: fidelity.bits(),
                theme,
                side: None,
            })
            .unwrap();
            let out = decode(&empty.png, "").unwrap();
            assert_eq!(out.name, "empty.txt");
            assert!(out.data.is_empty());
        }
    }
}

#[test]
fn tampering_with_pixels_is_detected() {
    for password in ["", "hunter2"] {
        let payload = deterministic_bytes(5_000, 3);
        let art = encode(EncodeRequest {
            payload: &payload,
            file_name: "doc.txt",
            password,
            bits: 2,
            theme: Theme::Aurora,
            side: None,
        })
        .unwrap();

        // Flip one payload-carrying bit in the blob (past the 12-byte header:
        // inside the checksummed bundle in plain mode, inside the nonce in
        // encrypted mode).
        let mut rgb = art.rgb.clone();
        let channel = (verstecken_core::HEADER_LEN + 20) * (8 / 2);
        rgb[channel] ^= 0x01;
        let tampered = encode_png_rgb(&rgb, art.width, art.height).unwrap();
        assert_eq!(
            decode(&tampered, password).unwrap_err().to_string(),
            if password.is_empty() {
                "the hidden data is damaged (integrity check failed)"
            } else {
                "wrong password, or the hidden data is damaged"
            }
        );

        // Corrupting the magic itself is rejected as "no payload" rather than
        // silently returning garbage.
        let mut rgb = art.rgb.clone();
        rgb[0] ^= 0x01;
        let tampered = encode_png_rgb(&rgb, art.width, art.height).unwrap();
        assert!(decode(&tampered, password).is_err());
    }
}

#[test]
fn non_verstecken_pngs_and_garbage_are_reported_cleanly() {
    let cover = render_cover(Theme::Aurora, 96, 96);
    let png = encode_png_rgb(&cover, 96, 96).unwrap();
    assert!(matches!(decode(&png, ""), Err(VersteckenError::NoPayload)));
    assert!(matches!(inspect(&png), Err(VersteckenError::NoPayload)));

    assert!(matches!(
        decode(b"GIF89a", ""),
        Err(VersteckenError::NotPng)
    ));
    assert!(matches!(decode(b"", ""), Err(VersteckenError::NotPng)));
}

#[test]
fn auto_canvas_plan_matches_encode_and_respects_step_boundaries() {
    // Capacity at 2 bpc: 768 -> 442368 bytes, 832 -> 519168 bytes.
    let cap_768 = capacity_for_side(768, 2);
    let cap_832 = capacity_for_side(832, 2);
    let name = "a.bin";
    let overhead = 12 + 2 + name.len() + 8;
    for (payload_len, expected_side) in [
        (0usize, 768u32),
        (cap_768 - overhead, 768),
        (cap_768 - overhead + 1, 832),
        (cap_832 - overhead, 832),
        (cap_832 - overhead + 1, 896),
    ] {
        let plan = plan_canvas(name, payload_len, false, 2).unwrap();
        assert_eq!(plan.side, expected_side, "payload_len={payload_len}");
        assert!(plan.stream_bytes <= plan.capacity_bytes);
        assert_eq!(plan.payload_bytes, payload_len);

        let payload = vec![0u8; payload_len];
        let art = encode(EncodeRequest {
            payload: &payload,
            file_name: name,
            password: "",
            bits: 2,
            theme: Theme::Ember,
            side: None,
        })
        .unwrap();
        assert_eq!(art.width, expected_side);
        assert_eq!(art.capacity_bytes, plan.capacity_bytes);
        assert_eq!(art.capacity_used_bytes, plan.stream_bytes);
        let out = decode(&art.png, "").unwrap();
        assert_eq!(out.data.len(), payload_len);
    }
}

#[test]
fn payloads_beyond_the_maximum_canvas_are_rejected() {
    let huge_len = capacity_for_side(verstecken_core::MAX_SIDE, 3) + 1024;
    let err = plan_canvas("huge.bin", huge_len, false, 3).unwrap_err();
    assert!(matches!(
        err,
        VersteckenError::PayloadTooLarge { bits: 3, .. }
    ));

    // Fixed canvases are validated too.
    assert!(matches!(
        plan_fixed_side(100, 2, 700),
        Err(VersteckenError::InvalidSide)
    ));
    assert!(matches!(
        plan_fixed_side(100, 2, 7000),
        Err(VersteckenError::InvalidSide)
    ));
    let err = encode(EncodeRequest {
        payload: &[0u8; 500],
        file_name: "x.bin",
        password: "",
        bits: 1,
        theme: Theme::Tide,
        side: None,
    });
    // 500 bytes actually fits at 768, so use an explicitly tiny-but-invalid side.
    assert!(err.is_ok());
    let err = encode(EncodeRequest {
        payload: &[0u8; 10],
        file_name: "x.bin",
        password: "",
        bits: 4,
        theme: Theme::Tide,
        side: None,
    })
    .unwrap_err();
    assert!(matches!(err, VersteckenError::InvalidBits(4)));
}

#[test]
fn long_and_unicode_names_are_bounded_without_breaking_utf8() {
    let long = format!("{}.txt", "数据-".repeat(120));
    let name = sanitize_file_name(&long).unwrap();
    assert!(name.len() <= verstecken_core::MAX_NAME_BYTES);
    assert!(std::str::from_utf8(name.as_bytes()).is_ok());

    let art = encode(EncodeRequest {
        payload: b"unicode name",
        file_name: &long,
        password: "",
        bits: 2,
        theme: Theme::Tide,
        side: None,
    })
    .unwrap();
    let out = decode(&art.png, "").unwrap();
    assert_eq!(out.name, name);
    assert_eq!(out.data, b"unicode name");

    assert!(matches!(
        sanitize_file_name(".."),
        Err(VersteckenError::InvalidFileName)
    ));
}
