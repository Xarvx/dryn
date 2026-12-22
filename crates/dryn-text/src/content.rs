// SPDX-License-Identifier: Zlib

//! A text laid out to be edited: its rows and the places where a cursor can be.

use std::ops::Range;
use std::sync::Arc;

use cosmic_text::LayoutGlyph;
use dryn_core::Letter;
use unicode_segmentation::UnicodeSegmentation;

use crate::PlacedGlyph;

/// One row on the screen. Positions in bytes are from the start of its paragraph.
#[derive(Debug, Default)]
pub(crate) struct Row {
    start: usize,
    /// From the top left corner of the row.
    pub(crate) glyphs: Vec<PlacedGlyph>,
    /// Every place for a cursor and its distance from the left, in text order.
    stops: Vec<(usize, f32)>,
    /// Position and left and right edges of each character.
    cells: Vec<(usize, f32, f32)>,
    /// Right edge of its text.
    right: f32,
}

/// The rows of a piece of text without line breaks. There is always one.
#[derive(Debug)]
pub(crate) struct Paragraph {
    pub(crate) rows: Vec<Row>,
    len: usize,
}

impl Row {
    /// Finds the places of the characters of `text` that `glyphs` draw.
    pub(crate) fn new(text: &str, glyphs: &[LayoutGlyph]) -> Self {
        // Several glyphs can draw one character: join them first.
        let mut clusters: Vec<(usize, usize, f32, f32, bool)> = Vec::new();
        for g in glyphs {
            let (left, right) = (g.x, g.x + g.w);
            match clusters.last_mut() {
                Some(last) if last.0 == g.start => last.3 = last.3.max(right),
                _ => clusters.push((g.start, g.end, left, right, g.level.is_rtl())),
            }
        }
        clusters.sort_by_key(|c| c.0);
        let mut row = Self::default();
        let mut end = (0, 0.0);
        for (start, stop, left, right, rtl) in clusters {
            // One glyph can draw several characters, such as `fi`: share its width.
            let letters: Vec<usize> = text.get(start..stop).map_or_else(Vec::new, |piece| {
                piece.grapheme_indices(true).map(|(i, _)| i).collect()
            });
            #[allow(clippy::cast_precision_loss)] // A handful of letters.
            let width = (right - left) / letters.len().max(1) as f32;
            let mut edge = if rtl { right } else { left };
            for i in letters {
                let next = if rtl { edge - width } else { edge + width };
                row.stops.push((start + i, edge));
                row.cells.push((start + i, edge.min(next), edge.max(next)));
                edge = next;
            }
            row.right = row.right.max(right);
            end = (stop, edge);
        }
        row.start = row.stops.first().map_or(0, |(i, _)| *i);
        row.stops.push(end);
        row
    }

    fn x(&self, at: usize) -> f32 {
        let after = self.stops.partition_point(|(i, _)| *i < at);
        let stop = self.stops.get(after).or(self.stops.last());
        stop.map_or(0.0, |(_, x)| *x)
    }

    fn hit(&self, x: f32) -> usize {
        let distance = |stop: &&(usize, f32)| (stop.1 - x).abs();
        let closest = self
            .stops
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        closest.map_or(self.start, |(i, _)| *i)
    }

    /// Moves everything to the right.
    #[allow(clippy::cast_possible_truncation)] // Positions are small numbers.
    fn shift(&mut self, by: f32) {
        let by = by.round();
        self.glyphs.iter_mut().for_each(|g| g.x += by as i32);
        self.stops.iter_mut().for_each(|s| s.1 += by);
        for (_, left, right) in &mut self.cells {
            *left += by;
            *right += by;
        }
        self.right += by;
    }
}

impl Paragraph {
    /// Joins the rows of `text`. `end` is set if they must end there, at the right.
    pub(crate) fn new(text: &str, mut rows: Vec<Row>, end: Option<f32>) -> Self {
        if rows.is_empty() {
            rows.push(Row::new("", &[]));
        }
        // A character split over several glyphs has places inside that are not real.
        let real: Vec<usize> = text.grapheme_indices(true).map(|(i, _)| i).collect();
        let starts: Vec<usize> = rows.iter().skip(1).map(|r| r.start).collect();
        for (i, row) in rows.iter_mut().enumerate() {
            let next = starts.get(i).copied();
            let is_place = |at: &usize| match next {
                // The first place of the next row belongs to it. A space where the text was
                // broken is not drawn, and leaves a place at the end of this one.
                Some(next) => *at < next && real.binary_search(at).is_ok(),
                None => *at == text.len() || real.binary_search(at).is_ok(),
            };
            if next.is_none()
                && let Some(last) = row.stops.last_mut()
            {
                last.0 = text.len();
            }
            if row.stops.len() > 1 || next.is_some() {
                row.stops.retain(|(at, _)| is_place(at));
            }
            if let Some(end) = end {
                row.shift((end - row.right).max(0.0));
            }
        }
        Self {
            rows,
            len: text.len(),
        }
    }
}

/// A text laid out to be edited. Positions in the text are in bytes; positions on the screen
/// are from its top left corner.
#[derive(Debug, Default)]
pub struct Content {
    line_height: f32,
    /// Where each paragraph starts, in bytes and in rows.
    paragraphs: Vec<(usize, usize, Arc<Paragraph>)>,
    rows: usize,
    width: f32,
}

impl Content {
    pub(crate) fn new(line_height: f32) -> Self {
        Self {
            line_height,
            ..Self::default()
        }
    }

    pub(crate) fn push(&mut self, start: usize, paragraph: Arc<Paragraph>) {
        let first = self.rows;
        self.rows += paragraph.rows.len();
        let right = paragraph.rows.iter().map(|r| r.right);
        self.width = right.fold(self.width, f32::max);
        self.paragraphs.push((start, first, paragraph));
    }

    /// Height of a row.
    #[must_use]
    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    /// Width of the widest row.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Number of rows, at least one.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Height of all the rows.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.top(self.rows)
    }

    #[allow(clippy::cast_precision_loss)] // Exact up to 16 million rows.
    fn top(&self, row: usize) -> f32 {
        row as f32 * self.line_height
    }

    /// The row at a height, or the closest one.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Limited to positive.
    fn row_at(&self, y: f32) -> usize {
        let row = (y / self.line_height).max(0.0) as usize;
        row.min(self.rows.saturating_sub(1))
    }

    /// The rows that show between two heights.
    #[must_use]
    pub fn between(&self, top: f32, bottom: f32) -> Range<usize> {
        self.row_at(top)..(self.row_at(bottom) + 1).min(self.rows)
    }

    /// A row, where its paragraph starts, and whether a line break follows it.
    fn row(&self, row: usize) -> Option<(&Row, usize, Option<usize>)> {
        let after = self.paragraphs.partition_point(|p| p.1 <= row);
        let (start, first, paragraph) = self.paragraphs.get(after.checked_sub(1)?)?;
        let last = row - first + 1 == paragraph.rows.len() && after < self.paragraphs.len();
        let line_break = last.then_some(start + paragraph.len);
        Some((paragraph.rows.get(row - first)?, *start, line_break))
    }

    /// The row where a cursor before byte `index` shows.
    #[must_use]
    pub fn row_of(&self, index: usize) -> usize {
        let after = self.paragraphs.partition_point(|p| p.0 <= index);
        let Some((start, first, paragraph)) = self.paragraphs.get(after.saturating_sub(1)) else {
            return 0;
        };
        let at = index.saturating_sub(*start);
        let rows = paragraph.rows.partition_point(|r| r.start <= at);
        first + rows.saturating_sub(1)
    }

    /// Where the cursor before byte `index` shows: its left and the top of its row.
    #[must_use]
    pub fn place(&self, index: usize) -> (f32, f32) {
        let number = self.row_of(index);
        let x = self
            .row(number)
            .map_or(0.0, |(row, start, _)| row.x(index.saturating_sub(start)));
        (x, self.top(number))
    }

    /// The place for a cursor of a row that is closest to `x`, in bytes.
    #[must_use]
    pub fn hit_row(&self, row: usize, x: f32) -> usize {
        self.row(row)
            .map_or(0, |(row, start, _)| start + row.hit(x))
    }

    /// The place for a cursor closest to a point, in bytes.
    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> usize {
        self.hit_row(self.row_at(y), x)
    }

    /// The first and last places for a cursor in a row, in bytes.
    #[must_use]
    pub fn ends(&self, row: usize) -> (usize, usize) {
        self.row(row).map_or((0, 0), |(row, start, _)| {
            let last = row.stops.last().map_or(row.start, |(i, _)| *i);
            (start + row.start, start + last)
        })
    }

    /// The left, right and top of the pieces that the bytes from `start` to `end` take in some
    /// rows. Text of both directions can take several in one row. A line break shows as a
    /// narrow piece.
    #[must_use]
    pub fn spans(&self, start: usize, end: usize, rows: Range<usize>) -> Vec<(f32, f32, f32)> {
        let mut all = Vec::new();
        if start >= end {
            return all;
        }
        for number in rows {
            let Some((row, from, line_break)) = self.row(number) else {
                continue;
            };
            let mut spans: Vec<(f32, f32)> = row
                .cells
                .iter()
                .filter(|(i, _, _)| (start..end).contains(&(from + i)))
                .map(|(_, left, right)| (*left, *right))
                .collect();
            if let Some(at) = line_break.filter(|at| (start..end).contains(at)) {
                let x = row.x(at - from);
                spans.push((x, x + self.line_height / 4.0));
            }
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            spans.dedup_by(|next, last| {
                let joined = next.0 <= last.1 + 0.5;
                if joined {
                    last.1 = last.1.max(next.1);
                }
                joined
            });
            let top = self.top(number);
            all.extend(spans.into_iter().map(|(left, right)| (left, right, top)));
        }
        all
    }

    /// The letters of a row of `text`, the one that was laid out, with the line break that ends
    /// it. Also where the row starts, in bytes.
    #[must_use]
    pub fn letters(&self, text: &str, row: usize) -> (usize, Vec<Letter>) {
        let Some((line, from, _)) = self.row(row) else {
            return (0, Vec::new());
        };
        let start = from + line.start;
        let next = self.row(row + 1);
        let end = next.map_or(text.len(), |(line, from, _)| from + line.start);
        let piece = text.get(start..end).unwrap_or_default();
        let words: Vec<usize> = piece
            .split_word_bound_indices()
            .filter(|(_, word)| word.chars().any(char::is_alphanumeric))
            .map(|(i, _)| i)
            .collect();
        let mut letters = Vec::new();
        for (i, whole) in piece.grapheme_indices(true) {
            let cell = line.cells.binary_search_by_key(&(line.start + i), |c| c.0);
            let cell = cell.ok().and_then(|at| line.cells.get(at));
            // A line break, or a space where the row was broken.
            let end = line.stops.last().map_or(0.0, |s| s.1);
            let (left, right) = cell.map_or((end, end), |(_, left, right)| (*left, *right));
            let mut letter = Letter {
                len: 0,
                x: left,
                width: right - left,
                word: words.binary_search(&i).is_ok(),
            };
            // A letter can carry any number of marks. Its length is in one byte.
            for c in whole.chars() {
                #[allow(clippy::cast_possible_truncation)] // From 1 to 4.
                let more = c.len_utf8() as u8;
                if let Some(len) = letter.len.checked_add(more) {
                    letter.len = len;
                } else {
                    letters.push(letter);
                    letter = Letter {
                        len: more,
                        x: right,
                        width: 0.0,
                        word: false,
                    };
                }
            }
            letters.push(letter);
        }
        (start, letters)
    }

    /// The glyphs of some rows, each with the top of its row.
    pub fn glyphs(&self, rows: Range<usize>) -> impl Iterator<Item = (f32, &PlacedGlyph)> {
        rows.filter_map(|number| Some((self.top(number), self.row(number)?.0)))
            .flat_map(|(top, row)| row.glyphs.iter().map(move |g| (top, g)))
    }
}
