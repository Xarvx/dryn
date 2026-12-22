// SPDX-License-Identifier: Zlib

//! The CPU backend draws what is asked, and the GPU backend looks the same.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use dryn_core::GlyphImage;
use dryn_render::{Clip, Color, DrawList, Glyph, Item, RoundRect, cpu, gpu};

fn scene() -> DrawList {
    let rect = |x, y, width, height, radius, color| {
        Item::Rect(RoundRect {
            x,
            y,
            width,
            height,
            radius,
            color,
        })
    };
    // A 4 x 3 block: full coverage but for one half-covered pixel.
    let mut coverage = vec![255; 12];
    coverage[11] = 128;
    let image = Arc::new(GlyphImage::new(4, 3, coverage).unwrap());
    let glyph = |x, y| {
        Item::Glyph(Glyph {
            x,
            y,
            image: Arc::clone(&image),
            color: Color::rgb(0, 0, 0),
        })
    };
    DrawList {
        background: Color::rgb(245, 245, 247),
        items: vec![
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
            glyph(20, 20),
            // Partly and fully outside the image.
            glyph(-2, 100),
            glyph(5000, -5000),
            // Only the part inside shows, for rectangles and glyphs.
            Item::Clip(Some(Clip {
                x: 130,
                y: 100,
                width: 10,
                height: 10,
            })),
            rect(120.0, 95.0, 15.0, 40.0, 0.0, Color::rgb(0, 128, 0)),
            glyph(138, 104),
            // Nothing shows through an empty clip or one outside the image.
            Item::Clip(Some(Clip {
                x: -50,
                y: 0,
                width: 20,
                height: 500,
            })),
            rect(0.0, 0.0, 160.0, 120.0, 0.0, Color::rgb(0, 0, 0)),
            glyph(0, 0),
            Item::Clip(None),
            glyph(150, 110),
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
    // Glyphs paint over what came before, at exact pixels.
    assert_eq!(pixel(&image, 20, 20), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 19, 20), [37, 99, 235, 255]);
    let [r, g, b, _] = pixel(&image, 23, 22);
    assert!(r.abs_diff(18) <= 1 && g.abs_diff(49) <= 1 && b.abs_diff(117) <= 1);
    assert_eq!(pixel(&image, 0, 100), [0, 0, 0, 255]);
    let (green, back) = ([0, 128, 0, 255], [245, 245, 247, 255]);
    assert_eq!(pixel(&image, 130, 100), green);
    assert_eq!(pixel(&image, 134, 109), green);
    for (x, y) in [(129, 105), (132, 99), (132, 110), (140, 104)] {
        assert_eq!(pixel(&image, x, y), back, "{x} {y}");
    }
    assert_eq!(pixel(&image, 139, 104), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 150, 110), [0, 0, 0, 255]);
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
    // Glyph pixels are placed exactly, so they match to within rounding.
    for (x, y) in [
        (20, 20),
        (23, 22),
        (19, 20),
        (0, 100),
        (2, 100),
        (130, 100),
        (129, 105),
        (139, 104),
        (140, 104),
        (150, 110),
    ] {
        let (a, b) = (pixel(&accelerated, x, y), pixel(&reference, x, y));
        assert!(
            a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 2),
            "{a:?} {b:?}"
        );
    }
    let large = differences.iter().filter(|d| **d > 8).count();
    assert!(
        differences.iter().all(|d| *d <= 48) && large * 100 < differences.len(),
        "max {:?}, {large} channels differ",
        differences.iter().max()
    );
}
