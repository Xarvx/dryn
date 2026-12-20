// SPDX-License-Identifier: Zlib

//! CPU backend: `tiny-skia` for shapes, integer compositing for glyphs.

use crate::scene::{Color, RoundRect, Scene};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

const KAPPA: f32 = 0.552_284_75;

fn rounded_path(r: &RoundRect) -> Option<tiny_skia::Path> {
    let rad = r.r.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    let k = rad * KAPPA;
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + rad, y0);
    pb.line_to(x1 - rad, y0);
    pb.cubic_to(x1 - rad + k, y0, x1, y0 + rad - k, x1, y0 + rad);
    pb.line_to(x1, y1 - rad);
    pb.cubic_to(x1, y1 - rad + k, x1 - rad + k, y1, x1 - rad, y1);
    pb.line_to(x0 + rad, y1);
    pb.cubic_to(x0 + rad - k, y1, x0, y1 - rad + k, x0, y1 - rad);
    pb.line_to(x0, y0 + rad);
    pb.cubic_to(x0, y0 + rad - k, x0 + rad - k, y0, x0 + rad, y0);
    pb.close();
    pb.finish()
}

/// Renders the scene into straight-alpha-free premultiplied RGBA8 bytes (`width * height * 4`).
///
/// # Errors
///
/// Returns a message if the canvas cannot be created.
pub fn render(scene: &Scene) -> Result<Vec<u8>, String> {
    let mut pm = Pixmap::new(scene.width, scene.height).ok_or("bad canvas size")?;
    if let Some(Color(r, g, b, a)) = scene.background {
        pm.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
    }
    for rect in &scene.rects {
        let Some(path) = rounded_path(rect) else { continue };
        let mut paint = Paint::default();
        let Color(r, g, b, a) = rect.color;
        paint.set_color_rgba8(r, g, b, a);
        paint.anti_alias = true;
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    let w = i64::from(scene.width);
    let h = i64::from(scene.height);
    let data = pm.data_mut();
    for g in &scene.glyphs {
        let Color(cr, cg, cb, ca) = g.color;
        for gy in 0..g.h {
            for gx in 0..g.w {
                let px = i64::from(g.x) + i64::from(gx);
                let py = i64::from(g.y) + i64::from(gy);
                if px < 0 || py < 0 || px >= w || py >= h {
                    continue;
                }
                let cov = u32::from(g.coverage[(gy * g.w + gx) as usize]);
                // alpha = coverage * color alpha / 255 (rounded)
                let a = (cov * u32::from(ca) + 127) / 255;
                if a == 0 {
                    continue;
                }
                let idx = usize::try_from((py * w + px) * 4).unwrap_or(0);
                let inv = 255 - a;
                for (c, src) in [(0, cr), (1, cg), (2, cb)] {
                    let s = (u32::from(src) * a + 127) / 255; // premultiplied source
                    let d = u32::from(data[idx + c]);
                    data[idx + c] = u8::try_from(s + (d * inv + 127) / 255).unwrap_or(255);
                }
                let d = u32::from(data[idx + 3]);
                data[idx + 3] = u8::try_from(a + (d * inv + 127) / 255).unwrap_or(255);
            }
        }
    }
    Ok(pm.take())
}
