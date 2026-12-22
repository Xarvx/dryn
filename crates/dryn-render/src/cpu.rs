// SPDX-License-Identifier: Zlib

//! CPU backend, used when the GPU fails and for image tests.

use tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

use crate::{DrawList, RenderError, RoundRect};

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
    for rect in list.rects.iter().filter(|r| r.visible()) {
        let Some(path) = outline(rect) else { continue };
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
    Ok(pixmap.take())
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
