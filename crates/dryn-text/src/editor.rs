// SPDX-License-Identifier: Zlib

//! Editing of one line of text: cursor, selection and undo.

use dryn_core::Move;
use unicode_segmentation::UnicodeSegmentation;

use crate::breaks;

/// Most changes that can be undone.
const MAX_UNDO: usize = 200;

/// A text and its cursor at some moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Moment {
    text: String,
    caret: usize,
    anchor: usize,
}

/// One line of text being edited. Positions are in bytes, always between characters.
#[derive(Debug, Clone, Default)]
pub struct Editor {
    now: Moment,
    undo: Vec<Moment>,
    redo: Vec<Moment>,
    /// The next letter belongs to the same undo step.
    typing: bool,
}

impl Editor {
    /// Edits `text`, with the cursor at the end.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            now: Moment {
                text,
                caret: end,
                anchor: end,
            },
            ..Self::default()
        }
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.now.text
    }

    /// Where the cursor is.
    #[must_use]
    pub fn caret(&self) -> usize {
        self.now.caret
    }

    /// Start and end of the selection. They are equal if nothing is selected.
    #[must_use]
    pub fn selection(&self) -> (usize, usize) {
        let (a, b) = (self.now.anchor, self.now.caret);
        (a.min(b), a.max(b))
    }

    /// The selected text.
    #[must_use]
    pub fn selected(&self) -> &str {
        let (start, end) = self.selection();
        self.now.text.get(start..end).unwrap_or_default()
    }

    /// Accepts the text that the app shows. If it is not the edited one, the cursor stays as
    /// close as it can and nothing can be undone.
    pub fn sync(&mut self, text: &str) {
        if self.now.text == text {
            return;
        }
        let place = |at: usize| boundary_before(text, at);
        self.now = Moment {
            text: text.to_owned(),
            caret: place(self.now.caret),
            anchor: place(self.now.anchor),
        };
        self.undo.clear();
        self.redo.clear();
        self.typing = false;
    }

    /// Where a move goes, leaving from `from`.
    fn target(&self, from: usize, to: Move) -> usize {
        let text = &self.now.text;
        let (before, after) = text.split_at_checked(from).unwrap_or((text, ""));
        let is_word = |piece: &str| piece.chars().any(char::is_alphanumeric);
        match to {
            Move::Left => before
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            Move::Right => from + after.graphemes(true).next().map_or(0, str::len),
            Move::WordLeft => before
                .split_word_bound_indices()
                .rev()
                .find(|(_, piece)| is_word(piece))
                .map_or(0, |(i, _)| i),
            Move::WordRight => after
                .split_word_bound_indices()
                .skip(1)
                .find(|(_, piece)| is_word(piece))
                .map_or(text.len(), |(i, _)| from + i),
            Move::Start => 0,
            Move::End => text.len(),
        }
    }

    /// Moves the cursor. Returns whether anything changed.
    pub fn go(&mut self, to: Move, select: bool) -> bool {
        let (start, end) = self.selection();
        let to = match to {
            // The first arrow after selecting leaves the selection.
            Move::Left if !select && start != end => start,
            Move::Right if !select && start != end => end,
            _ => self.target(self.now.caret, to),
        };
        self.place(to, select)
    }

    /// Puts the cursor at a position, such as one that was clicked. Returns whether anything
    /// changed.
    pub fn place(&mut self, at: usize, select: bool) -> bool {
        let caret = boundary_before(&self.now.text, at);
        let anchor = if select { self.now.anchor } else { caret };
        let changed = (caret, anchor) != (self.now.caret, self.now.anchor);
        (self.now.caret, self.now.anchor) = (caret, anchor);
        self.typing &= !changed;
        changed
    }

    /// Selects the whole text. Returns whether anything changed.
    pub fn select_all(&mut self) -> bool {
        self.typing = false;
        let all = (self.now.text.len(), 0);
        let changed = (self.now.caret, self.now.anchor) != all;
        (self.now.caret, self.now.anchor) = all;
        changed
    }

    /// Replaces the selection. Line breaks become spaces. Returns whether the text changed.
    ///
    /// Letters that follow each other are undone together, up to each space.
    pub fn insert(&mut self, piece: &str) -> bool {
        let piece: String = piece
            .replace("\r\n", "\n")
            .chars()
            .filter_map(|c| match c {
                '\n' | '\r' | '\t' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some(' '),
                c => (!breaks(c)).then_some(c),
            })
            .collect();
        if piece.is_empty() {
            return false;
        }
        let one = piece.graphemes(true).nth(1).is_none();
        let (start, end) = self.selection();
        let joins = self.typing && one && start == end && !piece.starts_with(' ');
        self.replace(start, end, &piece, joins);
        self.typing = one;
        true
    }

    /// Erases the selection or, if there is none, up to a place. Returns whether the text
    /// changed.
    pub fn erase(&mut self, to: Move) -> bool {
        let (mut start, mut end) = self.selection();
        if start == end {
            let to = self.target(self.now.caret, to);
            (start, end) = (start.min(to), end.max(to));
        }
        if start == end {
            return false;
        }
        self.replace(start, end, "", false);
        self.typing = false;
        true
    }

    fn replace(&mut self, start: usize, end: usize, piece: &str, joins: bool) {
        let (Some(before), Some(after)) = (self.now.text.get(..start), self.now.text.get(end..))
        else {
            return;
        };
        let text = [before, piece, after].concat();
        let caret = start + piece.len();
        let next = Moment {
            text,
            caret,
            anchor: caret,
        };
        let last = std::mem::replace(&mut self.now, next);
        self.redo.clear();
        if !joins {
            if self.undo.len() == MAX_UNDO {
                self.undo.remove(0);
            }
            self.undo.push(last);
        }
    }

    /// Goes back one change. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        Self::travel(
            &mut self.now,
            &mut self.undo,
            &mut self.redo,
            &mut self.typing,
        )
    }

    /// Repeats the last change undone. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        Self::travel(
            &mut self.now,
            &mut self.redo,
            &mut self.undo,
            &mut self.typing,
        )
    }

    fn travel(
        now: &mut Moment,
        from: &mut Vec<Moment>,
        to: &mut Vec<Moment>,
        typing: &mut bool,
    ) -> bool {
        *typing = false;
        let Some(moment) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(now, moment));
        true
    }
}

/// The last position between characters that is not after `at`.
fn boundary_before(text: &str, at: usize) -> usize {
    if at >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .take_while(|i| *i <= at)
        .last()
        .unwrap_or(0)
}
