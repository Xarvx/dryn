// SPDX-License-Identifier: Zlib

//! Input events, the same on every platform. Positions are in physical pixels.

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

/// Something the user did.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// A key went down.
    Key(Key),
}
