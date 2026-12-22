// SPDX-License-Identifier: Zlib

//! What the widgets mean, for screen readers. Positions are in physical pixels, from the top
//! left corner of the window.

/// A rectangle on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Area {
    /// Whether a point is inside.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// What a widget is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// A piece of text.
    Label,
    /// Something to press.
    Button,
    /// A line of text to edit.
    TextField,
    /// Several lines of text to edit.
    TextArea,
    /// Something that moves what is inside.
    Scroll,
}

/// One entry of the semantic tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Semantic {
    /// What it is.
    pub role: Role,
    /// What it says.
    pub name: String,
    /// The text inside, if it is to edit.
    pub value: Option<String>,
    /// What it shows while it is empty.
    pub placeholder: Option<String>,
    /// Its language, if the widget sets one.
    pub lang: Option<String>,
    /// Where it is, even if a scroll hides it.
    pub area: Area,
    /// Whether it has the keyboard focus.
    pub focused: bool,
    /// The entry it is inside of, which comes before.
    pub parent: Option<usize>,
}

/// The smallest part of a text that can be selected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letter {
    /// Length in bytes.
    pub len: u8,
    /// Left edge.
    pub x: f32,
    /// Width, which can be nothing.
    pub width: f32,
    /// Whether a word starts here.
    pub word: bool,
}

/// A part of a row of a text being edited.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Its text, with the line break that ends it.
    pub text: String,
    /// Where it is.
    pub area: Area,
    /// Its letters, in text order.
    pub letters: Vec<Letter>,
    /// Whether it follows the piece before on the same row.
    pub continues: bool,
}

/// The text of a field.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldText {
    /// Its entry in the semantic tree.
    pub entry: usize,
    /// The whole text, in order. There is always one.
    pub pieces: Vec<Piece>,
    /// Where the selection starts and where the cursor is, in bytes, if it has the keyboard.
    pub selection: Option<(usize, usize)>,
}

/// Everything a screen reader needs to know about a window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Semantics {
    /// The widgets, in reading order.
    pub entries: Vec<Semantic>,
    /// The text of each field.
    pub texts: Vec<FieldText>,
}

/// Something that a screen reader asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Press it.
    Press,
    /// Give it the keyboard.
    Focus,
    /// Move the scrolls around it until it shows.
    Show,
    /// Select part of its text, in bytes.
    Select {
        /// Where the selection starts.
        anchor: usize,
        /// Where the cursor stays.
        caret: usize,
    },
    /// Write over the selected text.
    Insert(String),
    /// Change the whole text.
    SetText(String),
}
