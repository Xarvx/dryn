// SPDX-License-Identifier: Zlib

//! Backend-independent scene: rounded rectangles and laid-out glyph bitmaps.
//!
//! Text layout and glyph rasterization happen once here (with `fontdue`) so both backends
//! composite exactly the same coverage bitmaps at the same integer positions.

/// Straight (non-premultiplied) RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

/// A filled rounded rectangle.
#[derive(Debug, Clone, Copy)]
pub struct RoundRect {
    /// Left edge in pixels.
    pub x: f32,
    /// Top edge in pixels.
    pub y: f32,
    /// Width in pixels.
    pub w: f32,
    /// Height in pixels.
    pub h: f32,
    /// Corner radius in pixels.
    pub r: f32,
    /// Fill color.
    pub color: Color,
}

/// One rasterized glyph placed at integer pixel coordinates.
#[derive(Debug, Clone)]
pub struct Glyph {
    /// Left pixel.
    pub x: i32,
    /// Top pixel.
    pub y: i32,
    /// Bitmap width.
    pub w: u32,
    /// Bitmap height.
    pub h: u32,
    /// Coverage, `w * h` bytes.
    pub coverage: Vec<u8>,
    /// Text color.
    pub color: Color,
}

/// A scene to draw.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Clear color.
    pub background: Option<Color>,
    /// Rounded rectangles, drawn in order.
    pub rects: Vec<RoundRect>,
    /// Glyphs, drawn after all rectangles.
    pub glyphs: Vec<Glyph>,
}

impl Scene {
    /// Lays out a single line of `text` with its baseline at `y`, starting at `x`.
    pub fn add_text(&mut self, font: &fontdue::Font, text: &str, size: f32, x: f32, y: f32, color: Color) {
        let mut pen = x;
        for ch in text.chars() {
            let (m, bitmap) = font.rasterize(ch, size);
            if m.width > 0 && m.height > 0 {
                #[allow(clippy::cast_possible_truncation)]
                let gx = (pen + m.xmin as f32).round() as i32;
                #[allow(clippy::cast_possible_truncation)]
                let gy = (y - m.height as f32 - m.ymin as f32).round() as i32;
                self.glyphs.push(Glyph {
                    x: gx,
                    y: gy,
                    w: u32::try_from(m.width).unwrap_or(0),
                    h: u32::try_from(m.height).unwrap_or(0),
                    coverage: bitmap,
                    color,
                });
            }
            pen += m.advance_width;
        }
    }
}

/// Loads a font from a file.
///
/// # Errors
///
/// Returns a message when the file cannot be read or parsed.
pub fn load_font(path: &str) -> Result<fontdue::Font, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).map_err(str::to_owned)
}

/// Finds a usable font: `DRYN_TEST_FONT`, then common system paths.
#[must_use]
pub fn find_font() -> Option<String> {
    let candidates = [
        std::env::var("DRYN_TEST_FONT").unwrap_or_default(),
        "C:/Windows/Fonts/segoeui.ttf".to_owned(),
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_owned(),
        "/System/Library/Fonts/Supplemental/Arial.ttf".to_owned(),
    ];
    candidates.into_iter().find(|p| !p.is_empty() && std::path::Path::new(p).exists())
}

/// The demo scene used by the prototype.
#[must_use]
pub fn demo_scene(font: &fontdue::Font) -> Scene {
    let mut s = Scene { width: 480, height: 320, background: Some(Color(245, 245, 247, 255)), ..Scene::default() };
    s.rects.push(RoundRect { x: 20.0, y: 20.0, w: 440.0, h: 280.0, r: 16.0, color: Color(255, 255, 255, 255) });
    s.rects.push(RoundRect { x: 40.0, y: 40.0, w: 200.0, h: 48.0, r: 24.0, color: Color(37, 99, 235, 255) });
    s.rects.push(RoundRect { x: 260.0, y: 40.0, w: 180.0, h: 48.0, r: 8.0, color: Color(220, 38, 38, 200) });
    s.rects.push(RoundRect { x: 40.0, y: 110.0, w: 400.0, h: 3.0, r: 1.5, color: Color(200, 200, 205, 255) });
    s.rects.push(RoundRect { x: 40.0, y: 130.0, w: 120.0, h: 120.0, r: 60.0, color: Color(16, 185, 129, 255) });
    s.rects.push(RoundRect { x: 180.0, y: 130.0, w: 260.0, h: 120.0, r: 12.0, color: Color(243, 244, 246, 255) });
    s.add_text(font, "Dryn", 28.0, 56.0, 74.0, Color(255, 255, 255, 255));
    s.add_text(font, "Rounded rectangles", 18.0, 272.0, 70.0, Color(255, 255, 255, 255));
    s.add_text(font, "Text drawn by both backends", 20.0, 196.0, 170.0, Color(17, 24, 39, 255));
    s.add_text(font, "CPU and GPU, same scene.", 16.0, 196.0, 200.0, Color(75, 85, 99, 255));
    s.add_text(font, "0123456789 ñ é ü", 16.0, 196.0, 228.0, Color(75, 85, 99, 255));
    s
}
