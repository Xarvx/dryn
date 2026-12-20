// SPDX-License-Identifier: Zlib

//! `mem <file.jpg> <mode> [target_w]`; modes: `full`, `reduced`. Prints time and peak extra memory.

use std::time::Instant;

use m2_image::{Counting, decode_full, decode_reduced, live_bytes, peak_bytes, reset_peak};

#[global_allocator]
static A: Counting = Counting;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).expect("read");
    let target: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(800);
    let base = live_bytes();
    reset_peak();
    let t = Instant::now();
    let img = match a[2].as_str() {
        "full" => decode_full(&bytes),
        _ => decode_reduced(&bytes, target),
    }
    .expect("decode");
    let dt = t.elapsed().as_secs_f64();
    println!(
        "{:>7}: {}x{} in {dt:.3} s; peak extra {:.1} MB; result {:.1} MB (file {:.1} MB)",
        a[2],
        img.w,
        img.h,
        (peak_bytes() - base) as f64 / 1e6,
        img.data.len() as f64 / 1e6,
        bytes.len() as f64 / 1e6
    );
}
