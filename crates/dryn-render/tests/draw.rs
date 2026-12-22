// SPDX-License-Identifier: Zlib

//! The CPU backend draws what is asked, and the GPU backend looks the same.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_render::{Color, DrawList, RoundRect, cpu, gpu};

fn scene() -> DrawList {
    let rect = |x, y, width, height, radius, color| RoundRect {
        x,
        y,
        width,
        height,
        radius,
        color,
    };
    DrawList {
        background: Color::rgb(245, 245, 247),
        rects: vec![
            rect(10.0, 10.0, 140.0, 80.0, 16.0, Color::rgb(37, 99, 235)),
            rect(
                60.0,
                40.0,
                60.0,
                60.0,
                500.0,
                Color {
                    r: 220,
                    g: 38,
                    b: 38,
                    a: 128,
                },
            ),
            // Not drawn.
            rect(0.0, 0.0, -5.0, 10.0, 0.0, Color::rgb(0, 0, 0)),
            rect(f32::NAN, 0.0, 5.0, 10.0, 0.0, Color::rgb(0, 0, 0)),
        ],
    }
}

fn pixel(image: &[u8], x: usize, y: usize) -> [u8; 4] {
    let at = (y * 160 + x) * 4;
    image[at..at + 4].try_into().unwrap()
}

#[test]
fn cpu_draws_shapes_and_is_repeatable() {
    let image = cpu::render(&scene(), 160, 120).unwrap();
    assert_eq!(image.len(), 160 * 120 * 4);
    assert_eq!(pixel(&image, 0, 0), [245, 245, 247, 255]);
    assert_eq!(pixel(&image, 30, 30), [37, 99, 235, 255]);
    // The rounded corner leaves the background showing.
    assert_eq!(pixel(&image, 11, 11), [245, 245, 247, 255]);
    // Translucent red over blue.
    let [r, _, b, a] = pixel(&image, 90, 70);
    assert!(r > 100 && b > 100 && a == 255, "{r} {b} {a}");
    assert_eq!(cpu::render(&scene(), 160, 120).unwrap(), image);
    assert!(cpu::render(&scene(), 0, 10).is_err());
}

#[test]
fn gpu_matches_cpu() {
    let accelerated = match gpu::render_to_image(&scene(), 160, 120) {
        Ok(image) => image,
        Err(why) => {
            // Machines without a GPU, such as some CI runners.
            eprintln!("skipped: {why}");
            return;
        }
    };
    let reference = cpu::render(&scene(), 160, 120).unwrap();
    let differences: Vec<u8> = accelerated
        .iter()
        .zip(&reference)
        .map(|(a, b)| a.abs_diff(*b))
        .collect();
    // Only the soft edges may differ (P1 measured 35 of 255 at most).
    let large = differences.iter().filter(|d| **d > 8).count();
    assert!(
        differences.iter().all(|d| *d <= 48) && large * 100 < differences.len(),
        "max {:?}, {large} channels differ",
        differences.iter().max()
    );
}
