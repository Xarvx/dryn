// SPDX-License-Identifier: Zlib

//! Opens a window with a counter card, to check drawing, text, memory and idle cost.
//!
//! `cargo run --release -p dryn-platform --example window [-- --cpu]`
//!
//! It prints what draws, and one line per frame.

use std::io::Write;

use dryn_platform::{Options, PlatformError, run};
use dryn_render::{Color, DrawList, Glyph, Item, RoundRect};
use dryn_text::TextEngine;

/// A counter card. The buttons do nothing yet: events come with `dryn-ui`.
fn card(text: &mut TextEngine, scale: f32) -> DrawList {
    let rect = |x: f32, y: f32, width: f32, height: f32, radius: f32, color| {
        Item::Rect(RoundRect {
            x: x * scale,
            y: y * scale,
            width: width * scale,
            height: height * scale,
            radius: radius * scale,
            color,
        })
    };
    let white = Color::rgb(255, 255, 255);
    let ink = Color::rgb(17, 24, 39);
    let mut items = vec![
        rect(40.0, 40.0, 400.0, 240.0, 16.0, white),
        rect(80.0, 200.0, 150.0, 48.0, 24.0, Color::rgb(37, 99, 235)),
        rect(250.0, 200.0, 150.0, 48.0, 24.0, Color::rgb(220, 38, 38)),
    ];
    // Each line is centered on a point.
    let mut line = |words: &str, size: f32, x: f32, y: f32, color| {
        let layout = text.layout(words, size * scale, None);
        #[allow(clippy::cast_possible_truncation)] // Window positions are small.
        let (left, top) = (
            (x * scale - layout.width / 2.0).round() as i32,
            (y * scale - layout.height / 2.0).round() as i32,
        );
        items.extend(layout.glyphs.into_iter().map(|g| {
            Item::Glyph(Glyph {
                x: left + g.x,
                y: top + g.y,
                image: g.image,
                color,
            })
        }));
    };
    line(
        "Contador · año, ¿qué tal?",
        18.0,
        240.0,
        78.0,
        Color::rgb(75, 85, 99),
    );
    line("0", 64.0, 240.0, 138.0, ink);
    line("Restar", 16.0, 155.0, 224.0, white);
    line("Sumar", 16.0, 325.0, 224.0, white);
    DrawList {
        background: Color::rgb(245, 245, 247),
        items,
    }
}

/// Prints and flushes, so a script can read it while the window is open.
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    // Nothing useful can be done if the output is closed.
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn main() -> Result<(), PlatformError> {
    let options = Options {
        title: "Dryn".to_owned(),
        width: 480,
        height: 320,
        force_cpu: std::env::args().any(|a| a == "--cpu"),
    };
    let mut frame = 0u64;
    let mut text = TextEngine::new();
    let summary = run(
        options,
        |_, _, scale| {
            frame += 1;
            say(&format!("frame {frame}"));
            #[allow(clippy::cast_possible_truncation)] // Scale factors are small numbers.
            card(&mut text, scale as f32)
        },
        |backend| say(&format!("{backend:?}")),
    )?;
    say(&format!("{} frames shown", summary.frames));
    Ok(())
}
