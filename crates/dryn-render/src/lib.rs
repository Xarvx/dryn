// SPDX-License-Identifier: Zlib

//! Own renderer: display list, GPU and CPU backends.
//!
//! The same [`DrawList`] can be drawn by [`cpu::render`] or by [`gpu::Gpu`]. This version draws
//! filled rounded rectangles and glyphs shaped by `dryn-text`.

mod atlas;
pub mod cpu;
pub mod gpu;

use std::sync::Arc;

use dryn_core::GlyphImage;

/// A color, not premultiplied by its alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha: 255 is opaque.
    pub a: u8,
}

impl Color {
    /// An opaque color.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
}

/// A filled rectangle with rounded corners, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
    /// Corner radius; limited to half of the shorter side.
    pub radius: f32,
    /// Fill color.
    pub color: Color,
}

impl RoundRect {
    fn limited_radius(&self) -> f32 {
        self.radius
            .min(self.width / 2.0)
            .min(self.height / 2.0)
            .max(0.0)
    }

    /// Whether it covers any area. Anything else is not drawn.
    fn visible(&self) -> bool {
        [self.x, self.y, self.width, self.height, self.radius]
            .iter()
            .all(|v| v.is_finite())
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// One glyph picture painted in a color, with its top left corner at a whole pixel.
#[derive(Debug, Clone)]
pub struct Glyph {
    /// Left pixel.
    pub x: i32,
    /// Top pixel.
    pub y: i32,
    /// Its picture.
    pub image: Arc<GlyphImage>,
    /// Text color.
    pub color: Color,
}

/// A rectangle of whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    /// Left pixel.
    pub x: i32,
    /// Top pixel.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

impl Clip {
    /// What two rectangles share, which can be nothing.
    #[must_use]
    pub fn intersect(self, other: Self) -> Self {
        let side = |a: i32, a_size: u32, b: i32, b_size: u32| {
            let start = a.max(b);
            let end = (i64::from(a) + i64::from(a_size)).min(i64::from(b) + i64::from(b_size));
            let size = (end - i64::from(start)).max(0);
            (start, u32::try_from(size).unwrap_or(u32::MAX))
        };
        let (x, width) = side(self.x, self.width, other.x, other.width);
        let (y, height) = side(self.y, self.height, other.y, other.height);
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The columns and rows of a `width` x `height` image it lets through, as start and end.
    fn within(self, width: u32, height: u32) -> [(u32, u32); 2] {
        let side = |at: i32, size: u32, limit: u32| {
            let place = |v: i64| u32::try_from(v.clamp(0, i64::from(limit))).unwrap_or(0);
            let start = i64::from(at);
            (place(start), place(start + i64::from(size)))
        };
        [
            side(self.x, self.width, width),
            side(self.y, self.height, height),
        ]
    }
}

/// Something to draw.
#[derive(Debug, Clone)]
pub enum Item {
    /// A rounded rectangle.
    Rect(RoundRect),
    /// A glyph.
    Glyph(Glyph),
    /// From here on, only what is inside this rectangle shows. `None` shows everything again.
    Clip(Option<Clip>),
}

/// What to draw in one frame. It does not change once handed to a backend.
#[derive(Debug, Clone)]
pub struct DrawList {
    /// Color behind everything.
    pub background: Color,
    /// Drawn in order, later ones on top.
    pub items: Vec<Item>,
}

/// Why something could not be drawn.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The size is zero or too large.
    #[error("cannot draw at {0} x {1}")]
    Size(u32, u32),
    /// The GPU could not be used.
    #[error("the GPU cannot be used: {0}")]
    Gpu(String),
}
