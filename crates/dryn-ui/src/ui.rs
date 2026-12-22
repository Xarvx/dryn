// SPDX-License-Identifier: Zlib

//! Draws the widgets of a state and answers to events.

use dryn_core::{Event, Key};
use dryn_layout::{Area, Direction, Node, Style, compute};
use dryn_render::{Color, DrawList, Glyph, Item, RoundRect};
use dryn_text::TextEngine;

use crate::element::{ACCENT, Element, Kind};

const BACKGROUND: Color = Color::rgb(245, 245, 247);
/// Width of the focus ring around a button, in logical pixels.
const RING: f32 = 3.0;

/// What a widget is, for screen readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A piece of text.
    Label,
    /// Something to press.
    Button,
}

/// One entry of the semantic tree, in reading order.
#[derive(Debug, Clone, PartialEq)]
pub struct Semantic {
    /// What it is.
    pub role: Role,
    /// What it says.
    pub name: String,
    /// Its language, if the widget sets one.
    pub lang: Option<String>,
    /// Where it is, in physical pixels.
    pub area: Area,
    /// Whether it has the keyboard focus.
    pub focused: bool,
}

/// A piece of text to measure.
struct Words {
    text: String,
    size: f32,
}

/// The widgets of an app and what the user is doing with them.
pub struct Ui<S, M, V, U> {
    state: S,
    view: V,
    update: U,
    direction: Direction,
    text: TextEngine,
    /// Areas and messages of the buttons of the last frame, in reading order.
    buttons: Vec<(Area, M)>,
    semantics: Vec<Semantic>,
    pointer: Option<(f32, f32)>,
    hovered: Option<usize>,
    pressed: Option<usize>,
    /// The button the keyboard is on.
    focus: Option<usize>,
}

fn scaled(style: &Style, scale: f32) -> Style {
    let mut style = style.clone();
    style.gap *= scale;
    style.padding.start *= scale;
    style.padding.end *= scale;
    style.padding.top *= scale;
    style.padding.bottom *= scale;
    style.width = style.width.map(|v| v * scale);
    style.height = style.height.map(|v| v * scale);
    style
}

fn leaf(text: &str, size: f32) -> Node<Words> {
    Node {
        style: Style::default(),
        content: Some(Words {
            text: text.to_owned(),
            size,
        }),
        children: Vec::new(),
    }
}

/// The layout tree of an element: a button is a box with its label inside.
fn layout_node<M>(element: &Element<M>, scale: f32) -> Node<Words> {
    let style = scaled(&element.style, scale);
    let size = element.size * scale;
    match &element.kind {
        Kind::Text(words) => Node {
            style,
            ..leaf(words, size)
        },
        Kind::Button { label, .. } => Node {
            style: Style {
                align: dryn_layout::Align::Center,
                justify: dryn_layout::Align::Center,
                ..style
            },
            content: None,
            children: vec![leaf(label, size)],
        },
        Kind::Group(children) => Node {
            style,
            content: None,
            children: children.iter().map(|c| layout_node(c, scale)).collect(),
        },
    }
}

/// A color a little darker, for buttons under the pointer.
fn darker(color: Color, percent: u16) -> Color {
    let part = |v: u8| u8::try_from(u16::from(v) * (100 - percent) / 100).unwrap_or(v);
    Color {
        r: part(color.r),
        g: part(color.g),
        b: part(color.b),
        a: color.a,
    }
}

fn rect(area: Area, grow: f32, radius: f32, color: Color) -> Item {
    Item::Rect(RoundRect {
        x: area.x - grow,
        y: area.y - grow,
        width: area.width + 2.0 * grow,
        height: area.height + 2.0 * grow,
        radius: radius + grow,
        color,
    })
}

impl<S, M, V, U> Ui<S, M, V, U>
where
    M: Clone,
    V: Fn(&S) -> Element<M>,
    U: FnMut(&mut S, M),
{
    /// `view` describes the widgets of a state; `update` applies a message to it.
    pub fn new(state: S, view: V, update: U) -> Self {
        Self {
            state,
            view,
            update,
            direction: Direction::default(),
            text: TextEngine::new(),
            buttons: Vec::new(),
            semantics: Vec::new(),
            pointer: None,
            hovered: None,
            pressed: None,
            focus: None,
        }
    }

    /// Sets which way the app reads.
    #[must_use]
    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    /// The state of the app.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// The state of the app, to change it from outside its events.
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.state
    }

    /// Ends the app and returns its state.
    pub fn into_state(self) -> S {
        self.state
    }

    /// The semantic tree of the last frame.
    pub fn semantics(&self) -> &[Semantic] {
        &self.semantics
    }

    /// Describes one frame for a window of `width` x `height` physical pixels.
    pub fn draw(&mut self, width: u32, height: u32, scale: f32) -> DrawList {
        let root = (self.view)(&self.state);
        let tree = layout_node(&root, scale);
        let mut list = DrawList {
            background: BACKGROUND,
            items: Vec::new(),
        };
        self.buttons.clear();
        self.semantics.clear();
        #[allow(clippy::cast_precision_loss)] // Window sizes are far below 2^24.
        let window = (width as f32, height as f32);
        let text = &mut self.text;
        let areas = compute(&tree, window.0, window.1, self.direction, |words, limit| {
            let layout = text.layout(&words.text, words.size, limit);
            (layout.width.ceil(), layout.height)
        });
        // A tree that cannot be laid out shows as an empty window.
        let Ok(areas) = areas else { return list };
        self.paint(&root, scale, &mut areas.into_iter(), &mut list);
        // The widgets may have changed under a still pointer.
        self.hovered = self.pointer.and_then(|p| self.button_at(p));
        self.focus = self.focus.filter(|f| *f < self.buttons.len());
        list
    }

    /// Draws an element whose area is next in `areas`, then its children.
    fn paint(
        &mut self,
        element: &Element<M>,
        scale: f32,
        areas: &mut impl Iterator<Item = Area>,
        list: &mut DrawList,
    ) {
        let Some(area) = areas.next() else { return };
        match &element.kind {
            Kind::Group(children) => {
                if let Some((color, radius)) = element.background {
                    list.items.push(rect(area, 0.0, radius * scale, color));
                }
                for child in children {
                    self.paint(child, scale, areas, list);
                }
            }
            Kind::Text(words) => {
                if let Some((color, radius)) = element.background {
                    list.items.push(rect(area, 0.0, radius * scale, color));
                }
                self.words(words, element.size * scale, area, element.color, list);
                self.describe(Role::Label, words, element, area, false);
            }
            Kind::Button { label, message } => {
                let index = self.buttons.len();
                let focused = self.focus == Some(index);
                let (color, radius) = element.background.unwrap_or((ACCENT, 0.0));
                let shade = match (self.pressed == Some(index), self.hovered == Some(index)) {
                    (true, true) => 25,
                    (_, true) => 10,
                    _ => 0,
                };
                if focused {
                    let ring = RING * scale;
                    list.items
                        .push(rect(area, ring, radius * scale, darker(color, 40)));
                }
                list.items
                    .push(rect(area, 0.0, radius * scale, darker(color, shade)));
                if let Some(inner) = areas.next() {
                    self.words(label, element.size * scale, inner, element.color, list);
                }
                self.buttons.push((area, message.clone()));
                self.describe(Role::Button, label, element, area, focused);
            }
        }
    }

    fn words(&mut self, words: &str, size: f32, area: Area, color: Color, list: &mut DrawList) {
        let layout = self.text.layout(words, size, Some(area.width));
        // Text begins where reading starts.
        let space = match self.direction {
            Direction::LeftToRight => 0.0,
            Direction::RightToLeft => (area.width - layout.width.ceil()).max(0.0),
        };
        #[allow(clippy::cast_possible_truncation)] // Window positions are small.
        let (left, top) = ((area.x + space).round() as i32, area.y.round() as i32);
        list.items.extend(layout.glyphs.into_iter().map(|g| {
            Item::Glyph(Glyph {
                x: left + g.x,
                y: top + g.y,
                image: g.image,
                color,
            })
        }));
    }

    fn describe(
        &mut self,
        role: Role,
        name: &str,
        element: &Element<M>,
        area: Area,
        focused: bool,
    ) {
        self.semantics.push(Semantic {
            role,
            name: name.to_owned(),
            lang: element.lang.clone(),
            area,
            focused,
        });
    }

    fn button_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        self.buttons.iter().position(|(a, _)| a.contains(x, y))
    }

    fn press(&mut self, index: usize) {
        if let Some((_, message)) = self.buttons.get(index) {
            (self.update)(&mut self.state, message.clone());
        }
    }

    /// Handles an event. Returns whether the window must be drawn again.
    pub fn event(&mut self, event: Event) -> bool {
        match event {
            Event::PointerMoved { x, y } => {
                self.pointer = Some((x, y));
                let hovered = self.button_at((x, y));
                std::mem::replace(&mut self.hovered, hovered) != hovered
            }
            Event::PointerLeft => {
                self.pointer = None;
                self.hovered.take().is_some()
            }
            Event::PointerPressed => {
                self.pressed = self.hovered;
                // The pointer takes over from the keyboard: hide the ring.
                let had_focus = self.focus.take().is_some();
                had_focus || self.pressed.is_some()
            }
            Event::PointerReleased => {
                // A click is a press and a release on the same button.
                let pressed = self.pressed.take();
                if let Some(index) = pressed
                    && self.hovered == pressed
                {
                    self.press(index);
                }
                pressed.is_some()
            }
            Event::Key(Key::Tab | Key::BackTab) => {
                let count = self.buttons.len();
                if count == 0 {
                    return false;
                }
                let back = event == Event::Key(Key::BackTab);
                self.focus = Some(match (self.focus, back) {
                    (None, false) => 0,
                    (None, true) => count - 1,
                    (Some(f), false) => (f + 1) % count,
                    (Some(f), true) => (f + count - 1) % count,
                });
                true
            }
            Event::Key(Key::Enter | Key::Space) => match self.focus {
                Some(index) => {
                    self.press(index);
                    true
                }
                None => false,
            },
        }
    }
}
