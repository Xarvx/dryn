// SPDX-License-Identifier: Zlib

//! Input events, the same on every platform. Positions are in physical pixels.

use crate::{Request, Role};

/// A key the widgets understand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Moves the focus to the next widget.
    Tab,
    /// Moves the focus back (Shift and Tab).
    BackTab,
    /// Activates the focused widget.
    Enter,
    /// Activates the focused widget.
    Space,
}

/// A place in a text to go to, or to erase up to, from the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// The character before.
    Left,
    /// The character after.
    Right,
    /// The start of this word, or of the one before.
    WordLeft,
    /// The start of the next word.
    WordRight,
    /// The row above.
    Up,
    /// The row below.
    Down,
    /// As many rows above as fit on the screen.
    PageUp,
    /// As many rows below as fit on the screen.
    PageDown,
    /// The start of this row.
    LineStart,
    /// The end of this row.
    LineEnd,
    /// The start of the text.
    Start,
    /// The end of the text.
    End,
}

/// Something the user did.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The pointer is at a place in the window.
    PointerMoved {
        /// From the left edge.
        x: f32,
        /// From the top edge.
        y: f32,
    },
    /// The pointer left the window.
    PointerLeft,
    /// The main button went down.
    PointerPressed,
    /// The main button came up.
    PointerReleased,
    /// The wheel turned: move what is under the pointer this many pixels towards its end, or
    /// towards its start if negative.
    Scroll(f32),
    /// A key went down.
    Key(Key),
    /// Text was typed, or an input method finished composing it.
    Text(String),
    /// An input method is composing text that is not final. Empty text ends it.
    Compose {
        /// What it shows.
        text: String,
        /// The part it is converting, in bytes; empty if it is only its cursor.
        part: Option<(usize, usize)>,
    },
    /// Move the text cursor.
    Caret {
        /// Where to.
        to: Move,
        /// Select what it passes over.
        select: bool,
    },
    /// Erase the selected text or, if there is none, up to a place.
    Erase(Move),
    /// Select the whole text.
    SelectAll,
    /// Copy the selected text.
    Copy,
    /// Copy the selected text and erase it.
    Cut,
    /// Put this text from the clipboard at the cursor.
    Paste(String),
    /// Undo the last change of the text.
    Undo,
    /// Do again what was undone.
    Redo,
    /// A screen reader asks something of a widget.
    Request {
        /// What the widget is.
        role: Role,
        /// Its place among those that are the same, from 0.
        nth: usize,
        /// What it asks.
        request: Request,
    },
}
