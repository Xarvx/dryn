// SPDX-License-Identifier: Zlib

//! Opens a window with a few shapes, to check drawing, memory and idle cost.
//!
//! `cargo run --release -p dryn-platform --example window [-- --cpu]`
//!
//! It prints what draws, and one line per frame.

use std::io::Write;

use dryn_platform::{Options, PlatformError, run};
use dryn_render::{Color, DrawList, RoundRect};

/// A counter card without its text, which needs `dryn-text`.
fn card(scale: f32) -> DrawList {
    let rect = |x: f32, y: f32, width: f32, height: f32, radius: f32, color| RoundRect {
        x: x * scale,
        y: y * scale,
        width: width * scale,
        height: height * scale,
        radius: radius * scale,
        color,
    };
    DrawList {
        background: Color::rgb(245, 245, 247),
        rects: vec![
            rect(40.0, 40.0, 400.0, 240.0, 16.0, Color::rgb(255, 255, 255)),
            rect(80.0, 180.0, 150.0, 56.0, 28.0, Color::rgb(37, 99, 235)),
            rect(250.0, 180.0, 150.0, 56.0, 28.0, Color::rgb(220, 38, 38)),
            rect(180.0, 80.0, 120.0, 60.0, 8.0, Color::rgb(229, 231, 235)),
        ],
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
    let summary = run(
        options,
        |_, _, scale| {
            frame += 1;
            say(&format!("frame {frame}"));
            #[allow(clippy::cast_possible_truncation)] // Scale factors are small numbers.
            card(scale as f32)
        },
        |backend| say(&format!("{backend:?}")),
    )?;
    say(&format!("{} frames shown", summary.frames));
    Ok(())
}
