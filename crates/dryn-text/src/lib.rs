// SPDX-License-Identifier: Zlib

//! Fonts, text shaping, editing and IME.
//!
//! This version lays out and measures text with the bundled Noto Sans only, so the same text
//! gives the same glyphs on every computer. Other scripts and fonts are still **\[Open\]**
//! (`docs/render-spec.md`); a character the font does not have shows as a box.

mod content;
mod editor;

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache,
    SwashContent, Wrap, fontdb,
};
use dryn_core::GlyphImage;

use content::{Paragraph, Row};

pub use content::Content;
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

/// A glyph picture and its offset from the pen position.
type Cached = Option<(Arc<GlyphImage>, i32, i32)>;

/// Size and width in bits, and whether rows end at the right.
type Form = (u32, Option<u32>, bool);

/// Paragraphs that are laid out, and the last frame that used each one.
type Paragraphs = HashMap<Form, HashMap<Box<str>, (Arc<Paragraph>, u64)>>;

/// Shapes text and draws its glyphs.
pub struct TextEngine {
    fonts: FontSystem,
    rasterizer: SwashCache,
    cache: HashMap<CacheKey, Cached>,
    paragraphs: Paragraphs,
    frame: u64,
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
            paragraphs: HashMap::new(),
            frame: 0,
        }
    }

    /// Lays out `text` at `size` pixels, breaking lines at `max_width` if given.
    ///
    /// A size that is not between 0 and 1024 gives nothing.
    pub fn layout(&mut self, text: &str, size: f32, max_width: Option<f32>) -> TextLayout {
        self.shape(text, size, max_width)
            .map_or_else(TextLayout::default, |buffer| self.place(&buffer))
    }

    /// Width of the longest piece of `text` that has no place to break the line.
    pub fn longest_word(&mut self, text: &str, size: f32) -> f32 {
        let Some(mut buffer) = self.shape(text, size, None) else {
            return 0.0;
        };
        buffer.set_wrap(Wrap::Word);
        buffer.set_size(Some(0.0), None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    }

    /// Height of a line of text at `size` pixels.
    #[must_use]
    pub fn line_height(size: f32) -> f32 {
        (size * LINE_HEIGHT).ceil()
    }

    /// Lays out `text` to edit it at `size` pixels.
    ///
    /// With a `width` its rows are broken there, and each line break starts a new one. Without
    /// it there is one row, and line breaks show as spaces. `from_end` puts the rows at the
    /// right of the width, for apps that read from there.
    ///
    /// Paragraphs that did not change since the last frame are not laid out again.
    pub fn content(
        &mut self,
        text: &str,
        size: f32,
        width: Option<f32>,
        from_end: bool,
    ) -> Content {
        let mut content = Content::new(Self::line_height(size));
        let bits = (size.to_bits(), width.map(f32::to_bits), from_end);
        let mut start = 0;
        loop {
            let rest = text.get(start..).unwrap_or_default();
            let end = width.and_then(|_| rest.find(['\n', '\r']));
            let line = end.map_or(rest, |end| &rest[..end]);
            let known = self
                .paragraphs
                .get_mut(&bits)
                .and_then(|all| all.get_mut(line));
            let paragraph = if let Some((paragraph, frame)) = known {
                *frame = self.frame;
                Arc::clone(paragraph)
            } else {
                let paragraph = Arc::new(self.paragraph(line, size, width, from_end));
                let all = self.paragraphs.entry(bits).or_default();
                all.insert(line.into(), (Arc::clone(&paragraph), self.frame));
                paragraph
            };
            content.push(start, paragraph);
            let Some(end) = end else { return content };
            let line_break = if rest[end..].starts_with("\r\n") {
                2
            } else {
                1
            };
            start += end + line_break;
        }
    }

    /// Forgets the paragraphs that were not used since the last call.
    pub fn end_frame(&mut self) {
        let frame = self.frame;
        self.paragraphs.retain(|_, all| {
            all.retain(|_, (_, used)| *used == frame);
            !all.is_empty()
        });
        self.frame += 1;
    }

    fn paragraph(
        &mut self,
        text: &str,
        size: f32,
        width: Option<f32>,
        from_end: bool,
    ) -> Paragraph {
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
        let mut rows = Vec::new();
        if let Some(buffer) = self.shape(&flat, size, width) {
            for run in buffer.layout_runs() {
                let mut row = Row::new(&flat, run.glyphs);
                #[allow(clippy::cast_possible_truncation)] // Positions are small numbers.
                let baseline = (run.line_y - run.line_top).round() as i32;
                let glyphs = run.glyphs.iter();
                row.glyphs = glyphs.filter_map(|g| self.glyph(g, baseline)).collect();
                rows.push(row);
            }
        }
        Paragraph::new(&flat, rows, width.filter(|_| from_end))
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
                layout.glyphs.extend(self.glyph(glyph, baseline));
            }
        }
        layout
    }

    /// The picture of a glyph, or nothing for a space.
    fn glyph(&mut self, glyph: &LayoutGlyph, baseline: i32) -> Option<PlacedGlyph> {
        let physical = glyph.physical((0.0, 0.0), 1.0);
        let (fonts, rasterizer) = (&mut self.fonts, &mut self.rasterizer);
        let cached = self
            .cache
            .entry(physical.cache_key)
            .or_insert_with(|| rasterize(fonts, rasterizer, physical.cache_key));
        let (image, left, top) = cached.as_ref()?;
        Some(PlacedGlyph {
            x: physical.x + left,
            y: baseline + physical.y - top,
            image: Arc::clone(image),
        })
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
