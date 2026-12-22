// SPDX-License-Identifier: Zlib

//! CPU backend, used when the GPU fails and for image tests.

use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

use crate::{DrawList, Glyph, Item, RenderError, RoundRect};

/// How far a cubic control point sits to draw a quarter circle.
const KAPPA: f32 = 0.552_284_8;

/// Draws `list` into `width * height * 4` bytes of premultiplied RGBA.
///
/// # Errors
///
/// Returns [`RenderError::Size`] if no image of that size can be made.
pub fn render(list: &DrawList, width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
    let mut pixmap = Pixmap::new(width, height).ok_or(RenderError::Size(width, height))?;
    let back = list.background;
    pixmap.fill(tiny_skia::Color::from_rgba8(back.r, back.g, back.b, back.a));
    for item in &list.items {
        match item {
            Item::Rect(rect) => fill(&mut pixmap, rect),
            Item::Glyph(glyph) => blend(&mut pixmap, glyph),
        }
    }
    Ok(pixmap.take())
}

fn fill(pixmap: &mut Pixmap, rect: &RoundRect) {
    if !rect.visible() {
        return;
    }
    let Some(path) = outline(rect) else { return };
    let mut paint = Paint::default();
    let color = rect.color;
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

/// `a * b / 255`, rounded.
fn scale(a: u32, b: u32) -> u32 {
    (a * b + 127) / 255
}

/// Paints a glyph over the premultiplied pixels.
fn blend(pixmap: &mut Pixmap, glyph: &Glyph) {
    let (width, height) = (i64::from(pixmap.width()), i64::from(pixmap.height()));
    let columns = glyph.image.width() as usize;
    let color = glyph.color;
    let data = pixmap.data_mut();
    for (row, line) in (0..).zip(glyph.image.coverage().chunks(columns)) {
        let y = i64::from(glyph.y) + row;
        if y < 0 || y >= height {
            continue;
        }
        for (column, &coverage) in (0..).zip(line) {
            let x = i64::from(glyph.x) + column;
            if x < 0 || x >= width {
                continue;
            }
            let alpha = scale(u32::from(coverage), u32::from(color.a));
            let Ok(at) = usize::try_from((y * width + x) * 4) else {
                continue;
            };
            let Some(pixel) = data.get_mut(at..at + 4) else {
                continue;
            };
            for (out, source) in pixel.iter_mut().zip([color.r, color.g, color.b, 255]) {
                let mixed = scale(u32::from(source), alpha) + scale(u32::from(*out), 255 - alpha);
                *out = u8::try_from(mixed).unwrap_or(u8::MAX);
            }
        }
    }
}

fn outline(rect: &RoundRect) -> Option<Path> {
    let radius = rect.limited_radius();
    let (left, top) = (rect.x, rect.y);
    let (right, bottom) = (left + rect.width, top + rect.height);
    let k = radius * KAPPA;
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(
        right - radius + k,
        top,
        right,
        top + radius - k,
        right,
        top + radius,
    );
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - radius + k,
        right - radius + k,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(left + radius, bottom);
    path.cubic_to(
        left + radius - k,
        bottom,
        left,
        bottom - radius + k,
        left,
        bottom - radius,
    );
    path.line_to(left, top + radius);
    path.cubic_to(
        left,
        top + radius - k,
        left + radius - k,
        top,
        left + radius,
        top,
    );
    path.close();
    path.finish()
}
