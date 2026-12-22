// SPDX-License-Identifier: Zlib

//! Own renderer: display list, GPU and CPU backends.
//!
//! The same [`DrawList`] can be drawn by [`cpu::render`] or by [`gpu::Gpu`]. This version draws
//! filled rounded rectangles only; text arrives with `dryn-text`.

pub mod cpu;
pub mod gpu;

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

/// What to draw in one frame. It does not change once handed to a backend.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawList {
    /// Color behind everything.
    pub background: Color,
    /// Drawn in order.
    pub rects: Vec<RoundRect>,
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
