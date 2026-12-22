// SPDX-License-Identifier: Zlib

//! What the app describes: a tree of texts, buttons, rows and columns. Sizes are logical
//! pixels.

use dryn_layout::{Align, Axis, Edges, Style};
use dryn_render::Color;

pub(crate) const INK: Color = Color::rgb(17, 24, 39);
pub(crate) const ACCENT: Color = Color::rgb(37, 99, 235);

#[derive(Debug, Clone)]
pub(crate) enum Kind<M> {
    Text(String),
    Button { label: String, message: M },
    Group(Vec<Element<M>>),
}

/// One widget. `M` is the message a button sends.
#[derive(Debug, Clone)]
pub struct Element<M> {
    pub(crate) kind: Kind<M>,
    pub(crate) style: Style,
    pub(crate) size: f32,
    pub(crate) color: Color,
    pub(crate) background: Option<(Color, f32)>,
    pub(crate) lang: Option<String>,
}

fn element<M>(kind: Kind<M>, style: Style) -> Element<M> {
    Element {
        kind,
        style,
        size: 16.0,
        color: INK,
        background: None,
        lang: None,
    }
}

/// A piece of text.
pub fn text<M>(words: impl Into<String>) -> Element<M> {
    element(Kind::Text(words.into()), Style::default())
}

/// A button that sends `message` when pressed.
pub fn button<M>(label: impl Into<String>, message: M) -> Element<M> {
    let style = Style {
        padding: Edges {
            start: 24.0,
            end: 24.0,
            top: 10.0,
            bottom: 10.0,
        },
        ..Style::default()
    };
    let mut button = element(
        Kind::Button {
            label: label.into(),
            message,
        },
        style,
    );
    button.color = Color::rgb(255, 255, 255);
    button.background = Some((ACCENT, 8.0));
    button
}

fn group<M>(axis: Axis, children: impl IntoIterator<Item = Element<M>>) -> Element<M> {
    element(
        Kind::Group(children.into_iter().collect()),
        Style {
            axis,
            ..Style::default()
        },
    )
}

/// Widgets side by side.
pub fn row<M>(children: impl IntoIterator<Item = Element<M>>) -> Element<M> {
    group(Axis::Row, children)
}

/// Widgets top to bottom.
pub fn column<M>(children: impl IntoIterator<Item = Element<M>>) -> Element<M> {
    group(Axis::Column, children)
}

impl<M> Element<M> {
    /// Font size.
    #[must_use]
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Text color.
    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// A filled rectangle behind, with rounded corners.
    #[must_use]
    pub fn background(mut self, color: Color, radius: f32) -> Self {
        self.background = Some((color, radius));
        self
    }

    /// The language of its text, as a BCP 47 tag such as `es`.
    #[must_use]
    pub fn lang(mut self, lang: impl Into<String>) -> Self {
        self.lang = Some(lang.into());
        self
    }

    /// Space between children.
    #[must_use]
    pub fn gap(mut self, gap: f32) -> Self {
        self.style.gap = gap;
        self
    }

    /// The same space on the four sides.
    #[must_use]
    pub fn padding(mut self, space: f32) -> Self {
        self.style.padding = Edges {
            start: space,
            end: space,
            top: space,
            bottom: space,
        };
        self
    }

    /// Changes how it is sized and places its children.
    #[must_use]
    pub fn layout(mut self, change: impl FnOnce(&mut Style)) -> Self {
        change(&mut self.style);
        self
    }

    /// Children in the middle, both ways.
    #[must_use]
    pub fn centered(mut self) -> Self {
        self.style.align = Align::Center;
        self.style.justify = Align::Center;
        self
    }
}
