// SPDX-License-Identifier: Zlib

use s3_appimage::{build_image, fake_runtime, read_file, replace_payload};

fn base() -> Vec<u8> {
    let mut img = fake_runtime();
    let fs = build_image(&[
        ("AppRun", b"#!/bin/sh\nexec ./usr/bin/app\n"),
        ("app.desktop", b"[Desktop Entry]\nName=Demo\nExec=app\nType=Application\n"),
        ("usr/bin/app", &[0x7f, b'E', b'L', b'F', 1, 2, 3]),
        ("payload.dpk", b"old payload"),
    ])
    .expect("build");
    img.extend_from_slice(&fs);
    img
}

#[test]
fn replace_and_read_back() {
    let new = replace_payload(&base(), "payload.dpk", b"new payload v2").expect("replace");
    assert_eq!(read_file(&new, "payload.dpk").expect("read"), b"new payload v2");
    assert_eq!(read_file(&new, "AppRun").expect("read"), b"#!/bin/sh\nexec ./usr/bin/app\n");
    assert!(new.starts_with(&fake_runtime()));
}

#[test]
fn rebuild_is_deterministic() {
    let a = replace_payload(&base(), "payload.dpk", b"same").expect("a");
    let b = replace_payload(&base(), "payload.dpk", b"same").expect("b");
    assert_eq!(a, b);
    let c = replace_payload(&a, "payload.dpk", b"same").expect("c");
    assert_eq!(a, c, "rebuilding an already rebuilt image changes bytes");
}

#[test]
fn large_payload_roundtrip() {
    let big: Vec<u8> = (0..5_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let new = replace_payload(&base(), "payload.dpk", &big).expect("replace");
    assert_eq!(read_file(&new, "payload.dpk").expect("read"), big);
}

#[test]
fn bad_inputs_are_errors_not_panics() {
    assert!(replace_payload(b"not an elf", "x", b"y").is_err());
    let mut broken = base();
    broken.truncate(192 + 100);
    assert!(replace_payload(&broken, "payload.dpk", b"y").is_err());
}
