// SPDX-License-Identifier: Zlib

//! Editing of a text: cursor, selection and undo.

use dryn_core::Move;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

use crate::breaks;

/// Most changes that can be undone.
const MAX_UNDO: usize = 1000;

/// A piece of the text that was replaced.
#[derive(Debug, Clone)]
struct Change {
    at: usize,
    removed: String,
    inserted: String,
    /// Cursor and other end of the selection before it.
    before: (usize, usize),
}

/// A text being edited. Positions are in bytes, always between characters.
#[derive(Debug, Clone, Default)]
pub struct Editor {
    text: String,
    /// Whether it can have several lines.
    multiline: bool,
    caret: usize,
    /// The end of the selection that does not move.
    anchor: usize,
    undo: Vec<Change>,
    redo: Vec<Change>,
    /// The next letter belongs to the same undo step.
    typing: bool,
}

impl Editor {
    /// Edits one line of text, with the cursor at the end.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            caret: end,
            anchor: end,
            ..Self::default()
        }
    }

    /// Edits several lines of text, with the cursor at the start.
    #[must_use]
    pub fn multiline(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            multiline: true,
            ..Self::default()
        }
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the cursor is.
    #[must_use]
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Where the selection starts, which can be after the cursor.
    #[must_use]
    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// Start and end of the selection. They are equal if nothing is selected.
    #[must_use]
    pub fn selection(&self) -> (usize, usize) {
        let (a, b) = (self.anchor, self.caret);
        (a.min(b), a.max(b))
    }

    /// The selected text.
    #[must_use]
    pub fn selected(&self) -> &str {
        let (start, end) = self.selection();
        self.text.get(start..end).unwrap_or_default()
    }

    /// Accepts the text that the app shows. If it is not the edited one, the cursor stays as
    /// close as it can and nothing can be undone.
    pub fn sync(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        text.clone_into(&mut self.text);
        self.caret = boundary_before(text, self.caret);
        self.anchor = boundary_before(text, self.anchor);
        self.undo.clear();
        self.redo.clear();
        self.typing = false;
    }

    /// Where a move goes, leaving from `from`. Moves between rows depend on how they show, so
    /// here they stay, and a line goes from one break to the next.
    fn target(&self, from: usize, to: Move) -> usize {
        let text = &self.text;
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
            Move::LineStart if self.multiline => before.rfind(['\n', '\r']).map_or(0, |i| i + 1),
            Move::LineEnd if self.multiline => {
                after.find(['\n', '\r']).map_or(text.len(), |i| from + i)
            }
            Move::Start | Move::LineStart => 0,
            Move::End | Move::LineEnd => text.len(),
            Move::Up | Move::Down | Move::PageUp | Move::PageDown => from,
        }
    }

    /// Moves the cursor. Returns whether anything changed.
    pub fn go(&mut self, to: Move, select: bool) -> bool {
        let (start, end) = self.selection();
        let to = match to {
            // The first arrow after selecting leaves the selection.
            Move::Left if !select && start != end => start,
            Move::Right if !select && start != end => end,
            _ => self.target(self.caret, to),
        };
        self.place(to, select)
    }

    /// Puts the cursor at a position, such as one that was clicked. Returns whether anything
    /// changed.
    pub fn place(&mut self, at: usize, select: bool) -> bool {
        let caret = boundary_before(&self.text, at);
        let anchor = if select { self.anchor } else { caret };
        let changed = (caret, anchor) != (self.caret, self.anchor);
        (self.caret, self.anchor) = (caret, anchor);
        self.typing &= !changed;
        changed
    }

    /// Selects the whole text. Returns whether anything changed.
    pub fn select_all(&mut self) -> bool {
        self.typing = false;
        let all = (self.text.len(), 0);
        let changed = (self.caret, self.anchor) != all;
        (self.caret, self.anchor) = all;
        changed
    }

    /// Replaces the selection. In one line, line breaks become spaces. Returns whether the
    /// text changed.
    ///
    /// Letters that follow each other are undone together, up to each space.
    pub fn insert(&mut self, piece: &str) -> bool {
        let multiline = self.multiline;
        let piece: String = piece
            .replace("\r\n", "\n")
            .chars()
            .filter_map(|c| match c {
                '\t' if multiline => Some('\t'),
                '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' if multiline => Some('\n'),
                '\n' | '\r' | '\t' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some(' '),
                c => (!breaks(c)).then_some(c),
            })
            .collect();
        if piece.is_empty() {
            return false;
        }
        let one = piece.graphemes(true).nth(1).is_none();
        let (start, end) = self.selection();
        let joins = self.typing && one && start == end && !piece.starts_with(char::is_whitespace);
        self.replace(start, end, piece, joins);
        self.typing = one;
        true
    }

    /// Erases the selection or, if there is none, up to a place. Returns whether the text
    /// changed.
    pub fn erase(&mut self, to: Move) -> bool {
        let (mut start, mut end) = self.selection();
        if start == end {
            let to = self.target(self.caret, to);
            (start, end) = (start.min(to), end.max(to));
        }
        if start == end {
            return false;
        }
        self.replace(start, end, String::new(), false);
        self.typing = false;
        true
    }

    fn replace(&mut self, start: usize, end: usize, piece: String, joins: bool) {
        let Some(removed) = self.text.get(start..end).map(str::to_owned) else {
            return;
        };
        let before = (self.caret, self.anchor);
        self.text.replace_range(start..end, &piece);
        self.caret = start + piece.len();
        self.anchor = self.caret;
        self.redo.clear();
        if joins && let Some(last) = self.undo.last_mut() {
            last.inserted.push_str(&piece);
            return;
        }
        if self.undo.len() == MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(Change {
            at: start,
            removed,
            inserted: piece,
            before,
        });
    }

    /// Goes back one change. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        self.typing = false;
        let Some(change) = self.undo.pop() else {
            return false;
        };
        let end = change.at + change.inserted.len();
        self.text.replace_range(change.at..end, &change.removed);
        (self.caret, self.anchor) = change.before;
        self.redo.push(change);
        true
    }

    /// Repeats the last change undone. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        self.typing = false;
        let Some(change) = self.redo.pop() else {
            return false;
        };
        let end = change.at + change.removed.len();
        self.text.replace_range(change.at..end, &change.inserted);
        self.caret = change.at + change.inserted.len();
        self.anchor = self.caret;
        self.undo.push(change);
        true
    }
}

/// The last position between characters that is not after `at`.
fn boundary_before(text: &str, at: usize) -> usize {
    if at >= text.len() {
        return text.len();
    }
    let at = text.floor_char_boundary(at);
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    // The whole text is given, so neither can ask for more of it.
    match cursor.is_boundary(text, 0) {
        Ok(true) => at,
        _ => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
    }
}
