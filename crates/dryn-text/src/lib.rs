// SPDX-License-Identifier: Zlib

//! Fonts, text shaping, editing and IME.
//!
//! This version lays out and measures text with the bundled Noto Sans only, so the same text
//! gives the same glyphs on every computer. Other scripts and fonts are still **\[Open\]**
//! (`docs/render-spec.md`); a character the font does not have shows as a box.

mod editor;

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, fontdb,
};
use dryn_core::GlyphImage;
use unicode_segmentation::UnicodeSegmentation;

pub use editor::Editor;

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

/// One line of text and the places where a cursor can be.
#[derive(Debug, Clone, Default)]
pub struct Line {
    /// The text, shaped.
    pub layout: TextLayout,
    /// Every place for a cursor: its position in bytes and its distance from the left, in
    /// text order.
    stops: Vec<(usize, f32)>,
    /// Bytes and left and right edges of each character.
    cells: Vec<(usize, f32, f32)>,
}

impl Line {
    /// Distance from the left of a cursor before byte `index`.
    #[must_use]
    pub fn x(&self, index: usize) -> f32 {
        let after = self.stops.partition_point(|(i, _)| *i < index);
        let stop = self.stops.get(after).or(self.stops.last());
        stop.map_or(0.0, |(_, x)| *x)
    }

    /// The place for a cursor closest to `x`, in bytes.
    #[must_use]
    pub fn hit(&self, x: f32) -> usize {
        let distance = |stop: &&(usize, f32)| (stop.1 - x).abs();
        let closest = self
            .stops
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        closest.map_or(0, |(i, _)| *i)
    }

    /// The left and right edges of the pieces that the bytes from `start` to `end` take. Text
    /// of both directions can take several.
    #[must_use]
    pub fn spans(&self, start: usize, end: usize) -> Vec<(f32, f32)> {
        let mut spans: Vec<(f32, f32)> = self
            .cells
            .iter()
            .filter(|(i, _, _)| *i >= start && *i < end)
            .map(|(_, left, right)| (*left, *right))
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        spans.dedup_by(|next, last| {
            let joined = next.0 <= last.1 + 0.5;
            if joined {
                last.1 = last.1.max(next.1);
            }
            joined
        });
        spans
    }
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
        self.shape(text, size, max_width)
            .map_or_else(TextLayout::default, |buffer| self.place(&buffer))
    }

    /// Height of a line of text at `size` pixels.
    #[must_use]
    pub fn line_height(size: f32) -> f32 {
        (size * LINE_HEIGHT).ceil()
    }

    /// Lays out `text` in one line, to edit it. Line breaks show as spaces.
    pub fn line(&mut self, text: &str, size: f32) -> Line {
        // Each one becomes a space with the same number of bytes, so positions do not change.
        let flat: String = text
            .chars()
            .map(|c| match (breaks(c), c.len_utf8()) {
                (false, _) => c,
                (true, 1) => ' ',
                (true, 2) => '\u{a0}',
                (true, _) => '\u{2003}',
            })
            .collect();
        let Some(buffer) = self.shape(&flat, size, None) else {
            return Line::default();
        };
        let mut line = Line {
            layout: self.place(&buffer),
            ..Line::default()
        };
        let mut end = 0.0;
        for run in buffer.layout_runs().take(1) {
            // Several glyphs can draw one character: join them first.
            let mut clusters: Vec<(usize, usize, f32, f32, bool)> = Vec::new();
            for g in run.glyphs {
                let (left, right) = (g.x, g.x + g.w);
                match clusters.last_mut() {
                    Some(last) if last.0 == g.start => last.3 = last.3.max(right),
                    _ => clusters.push((g.start, g.end, left, right, g.level.is_rtl())),
                }
            }
            clusters.sort_by_key(|c| c.0);
            for (start, stop, left, right, rtl) in clusters {
                // One glyph can draw several characters, such as `fi`: share its width.
                let letters: Vec<usize> = flat.get(start..stop).map_or_else(Vec::new, |piece| {
                    piece.grapheme_indices(true).map(|(i, _)| i).collect()
                });
                #[allow(clippy::cast_precision_loss)] // A handful of letters.
                let width = (right - left) / letters.len().max(1) as f32;
                let mut edge = if rtl { right } else { left };
                for i in letters {
                    let next = if rtl { edge - width } else { edge + width };
                    line.stops.push((start + i, edge));
                    line.cells.push((start + i, edge.min(next), edge.max(next)));
                    edge = next;
                }
                end = edge;
            }
        }
        // A character split over several glyphs has places inside that are not real.
        let real: Vec<usize> = flat.grapheme_indices(true).map(|(i, _)| i).collect();
        line.stops.retain(|(i, _)| real.binary_search(i).is_ok());
        line.stops.push((flat.len(), end));
        line
    }

    /// `None` for a size that is not between 0 and 1024.
    fn shape(&mut self, text: &str, size: f32, max_width: Option<f32>) -> Option<Buffer> {
        if !(size > 0.0 && size <= MAX_SIZE) {
            return None;
        }
        let metrics = Metrics::new(size, Self::line_height(size));
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_size(max_width, None);
        let attributes = Attrs::new().family(Family::SansSerif);
        buffer.set_text(text, &attributes, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        Some(buffer)
    }

    fn place(&mut self, buffer: &Buffer) -> TextLayout {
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

/// Whether a character ends a line, or does nothing visible in one.
pub(crate) fn breaks(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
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
