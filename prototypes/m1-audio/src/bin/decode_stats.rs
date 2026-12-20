// SPDX-License-Identifier: Zlib

//! `decode_stats <file>`: decodes the whole file without playing it and prints statistics.

use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("path");
    let t = Instant::now();
    let mut d = m1_audio::Decoder::open(std::path::Path::new(&path)).expect("open");
    let (rate, ch) = (d.rate, d.channels);
    let (mut frames, mut peak, mut bad, mut clipped) = (0u64, 0.0f32, 0u64, 0u64);
    let mut energy = 0.0f64;
    while let Some(chunk) = d.next_chunk().expect("chunk") {
        frames += (chunk.len() / ch) as u64;
        for s in chunk {
            if !s.is_finite() {
                bad += 1;
                continue;
            }
            peak = peak.max(s.abs());
            clipped += u64::from(s.abs() > 1.0);
            energy += f64::from(*s) * f64::from(*s);
        }
    }
    let secs = frames as f64 / f64::from(rate);
    let dt = t.elapsed().as_secs_f64();
    println!(
        "{rate} Hz, {ch} ch, {frames} frames = {secs:.2} s of audio; decoded in {dt:.3} s ({:.0}x real time)",
        secs / dt
    );
    println!("peak {peak:.3}, rms {:.4}, non-finite {bad}, over 1.0: {clipped}", (energy / (frames as f64 * ch as f64)).sqrt());
}
