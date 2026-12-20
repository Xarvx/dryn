// SPDX-License-Identifier: Zlib

//! `gen <out.jpg> <width> <height>`: writes a large test JPEG (gradients, rings and light noise).

use image::codecs::jpeg::JpegEncoder;
use image::ExtendedColorType;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h): (usize, usize) = (a[2].parse().expect("w"), a[3].parse().expect("h"));
    let mut px = vec![0u8; w * h * 3];
    let mut seed = 12345u32;
    for y in 0..h {
        for x in 0..w {
            let d = (((x as f32 - w as f32 / 2.0).powi(2) + (y as f32 - h as f32 / 2.0).powi(2)).sqrt() / 60.0).sin();
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (seed >> 28) as i32 - 8;
            let i = (y * w + x) * 3;
            px[i] = ((x * 255 / w) as i32 + n).clamp(0, 255) as u8;
            px[i + 1] = ((y * 255 / h) as i32 + n).clamp(0, 255) as u8;
            px[i + 2] = (128.0 + 100.0 * d) as u8;
        }
    }
    let file = std::fs::File::create(&a[1]).expect("create");
    JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 85)
        .encode(&px, w as u32, h as u32, ExtendedColorType::Rgb8)
        .expect("encode");
}
