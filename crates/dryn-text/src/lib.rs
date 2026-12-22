// SPDX-License-Identifier: Zlib

//! Fonts, text shaping, editing and IME.
//!
//! This version lays out and measures text with the bundled Noto Sans only, so the same text
//! gives the same glyphs on every computer. Other scripts and fonts are still **\[Open\]**
//! (`docs/render-spec.md`); a character the font does not have shows as a box.

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, fontdb,
};
use dryn_core::GlyphImage;

const NOTO_SANS: &[u8] = include_bytes!("../fonts/NotoSans-Regular.ttf");

/// Line height, as a multiple of the font size.
const LINE_HEIGHT: f32 = 1.4;

/// Largest font size in pixels.
const MAX_SIZE: f32 = 1024.0;

/// Glyph images kept before starting over.
const MAX_CACHED: usize = 4096;

/// One glyph and where it goes, from the top left corner of the text.
#[derive(Debug, Clone)]
pub struct PlacedGlyph {
    /// Left pixel.
    pub x: i32,
    /// Top pixel.
    pub y: i32,
    /// Its picture.
    pub image: Arc<GlyphImage>,
}

/// Text that has been shaped and measured.
#[derive(Debug, Clone, Default)]
pub struct TextLayout {
    /// Width of the longest line, in pixels.
    pub width: f32,
    /// Height of all the lines, in pixels.
    pub height: f32,
    /// Visible glyphs.
    pub glyphs: Vec<PlacedGlyph>,
}

/// A glyph picture and its offset from the pen position.
type Cached = Option<(Arc<GlyphImage>, i32, i32)>;

/// Shapes text and draws its glyphs.
pub struct TextEngine {
    fonts: FontSystem,
    rasterizer: SwashCache,
    cache: HashMap<CacheKey, Cached>,
}

impl TextEngine {
    /// An engine with the bundled font.
    #[must_use]
    pub fn new() -> Self {
        let mut database = fontdb::Database::new();
        database.load_font_data(NOTO_SANS.to_vec());
        database.set_sans_serif_family("Noto Sans");
        Self {
            fonts: FontSystem::new_with_locale_and_db("en-US".to_owned(), database),
            rasterizer: SwashCache::new(),
            cache: HashMap::new(),
        }
    }

    /// Lays out `text` at `size` pixels, breaking lines at `max_width` if given.
    ///
    /// A size that is not between 0 and 1024 gives nothing.
    pub fn layout(&mut self, text: &str, size: f32, max_width: Option<f32>) -> TextLayout {
        if !(size > 0.0 && size <= MAX_SIZE) {
            return TextLayout::default();
        }
        let line_height = (size * LINE_HEIGHT).ceil();
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, line_height));
        buffer.set_size(max_width, None);
        let attributes = Attrs::new().family(Family::SansSerif);
        buffer.set_text(text, &attributes, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);

        if self.cache.len() > MAX_CACHED {
            self.cache.clear();
        }
        let mut layout = TextLayout::default();
        for run in buffer.layout_runs() {
            layout.width = layout.width.max(run.line_w);
            layout.height = layout.height.max(run.line_top + run.line_height);
            #[allow(clippy::cast_possible_truncation)] // Positions are small numbers.
            let baseline = run.line_y.round() as i32;
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                let (fonts, rasterizer) = (&mut self.fonts, &mut self.rasterizer);
                let cached = self
                    .cache
                    .entry(physical.cache_key)
                    .or_insert_with(|| rasterize(fonts, rasterizer, physical.cache_key));
                if let Some((image, left, top)) = cached {
                    layout.glyphs.push(PlacedGlyph {
                        x: physical.x + *left,
                        y: baseline + physical.y - *top,
                        image: Arc::clone(image),
                    });
                }
            }
        }
        layout
    }
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// `None` for glyphs with nothing to draw, such as spaces.
fn rasterize(fonts: &mut FontSystem, rasterizer: &mut SwashCache, key: CacheKey) -> Cached {
    let image = rasterizer.get_image_uncached(fonts, key)?;
    // Color glyphs (emoji) are not supported yet.
    if image.content != SwashContent::Mask {
        return None;
    }
    let place = image.placement;
    let glyph = GlyphImage::new(place.width, place.height, image.data)?;
    Some((Arc::new(glyph), place.left, place.top))
}
