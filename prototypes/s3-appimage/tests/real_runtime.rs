// SPDX-License-Identifier: Zlib

//! Uses the official AppImage type 2 runtime when `DRYN_APPIMAGE_RUNTIME` points to it.

use s3_appimage::{build_image, read_file, replace_payload, squashfs_offset};

#[test]
fn rebuild_with_official_runtime() {
    let Ok(path) = std::env::var("DRYN_APPIMAGE_RUNTIME") else {
        eprintln!("DRYN_APPIMAGE_RUNTIME not set; skipped");
        return;
    };
    let runtime = std::fs::read(path).expect("runtime");
    let off = squashfs_offset(&runtime).expect("offset");
    println!("runtime {} bytes, squashfs offset {off}", runtime.len());
    let mut img = runtime.clone();
    img.extend_from_slice(&build_image(&[("AppRun", b"#!/bin/sh\n"), ("payload.dpk", b"v1")]).expect("build"));
    // Note: the runtime may be padded; the offset must equal its length for a clean append.
    assert_eq!(off, runtime.len(), "offset differs from runtime size");
    let a = replace_payload(&img, "payload.dpk", b"v2").expect("replace");
    assert_eq!(read_file(&a, "payload.dpk").expect("read"), b"v2");
    assert_eq!(a, replace_payload(&a, "payload.dpk", b"v2").expect("again"));
    assert_eq!(&a[..off], &runtime[..]);
}
