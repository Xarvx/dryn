// SPDX-License-Identifier: Zlib

//! Draws the widgets of a state and answers to events.

use std::ops::Range;
use std::sync::Arc;

use dryn_core::{Event, Key, Move};
use dryn_layout::{Area, Direction, Node, Style, compute};
use dryn_render::{Clip, Color, DrawList, Glyph, Item, RoundRect};
use dryn_text::{Content, Editor, PlacedGlyph, TextEngine};

use crate::element::{ACCENT, Change, Element, Kind};

const BACKGROUND: Color = Color::rgb(245, 245, 247);
/// Width of the focus ring around a button, in logical pixels.
const RING: f32 = 3.0;
/// Width of the edge of a text field, and when it has the keyboard focus.
const EDGE: f32 = 1.0;
const FOCUSED_EDGE: f32 = 2.0;
const EDGE_COLOR: Color = Color::rgb(156, 163, 175);
/// Width of a text field that nothing else sizes.
const FIELD_WIDTH: f32 = 200.0;
/// Rows of a text area that nothing else sizes.
const AREA_ROWS: f32 = 4.0;
/// Width and shortest length of the bar that shows how far a text has moved.
const BAR: f32 = 4.0;
const SHORTEST_BAR: f32 = 24.0;
/// Width of the text cursor.
const CARET: f32 = 1.5;
/// Dark enough to read on white.
const PLACEHOLDER_COLOR: Color = Color::rgb(107, 114, 128);
const SELECTION: Color = Color::rgb(191, 215, 254);

/// What a widget is, for screen readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A piece of text.
    Label,
    /// Something to press.
    Button,
    /// A line of text to edit.
    TextField,
    /// Several lines of text to edit.
    TextArea,
}

/// One entry of the semantic tree, in reading order.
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
    /// Where it is, in physical pixels.
    pub area: Area,
    /// Whether it has the keyboard focus.
    pub focused: bool,
}

/// A piece of text to measure.
struct Words {
    text: String,
    size: f32,
    /// Width and rows of a field, whose text does not change its size.
    field: Option<(f32, f32)>,
    /// Lines only break between words, even if it has to take more space.
    unbroken: bool,
}

/// What a widget does with the pointer and the keyboard.
enum Action<M> {
    Press(M),
    Edit {
        value: String,
        /// Font size, in physical pixels.
        size: f32,
        /// Where the text shows.
        inner: Area,
        /// Where the text begins, which can be outside if it has moved.
        origin: (f32, f32),
        multiline: bool,
        /// How far it can move down.
        overflow: f32,
        change: Change<M>,
    },
}

/// A widget of the last frame that answers to the user.
struct Control<M> {
    area: Area,
    action: Action<M>,
}

impl<M> Control<M> {
    fn is_field(&self) -> bool {
        matches!(self.action, Action::Edit { .. })
    }
}

/// The text field that is being edited.
#[derive(Default)]
struct Editing {
    editor: Editor,
    /// Text that an input method has not finished, and the part it is converting.
    compose: Option<(String, Option<(usize, usize)>)>,
    /// How far one line of text has moved to the left to show the cursor.
    scroll: f32,
    /// The text must move to show the cursor.
    follow: bool,
    /// Where the cursor wants to be when it changes row, from the left of the text.
    goal: Option<f32>,
    /// The pointer is selecting.
    dragging: bool,
}

/// The widgets of an app and what the user is doing with them.
pub struct Ui<S, M, V, U> {
    state: S,
    view: V,
    update: U,
    direction: Direction,
    text: TextEngine,
    /// Buttons and fields of the last frame, in reading order.
    controls: Vec<Control<M>>,
    semantics: Vec<Semantic>,
    pointer: Option<(f32, f32)>,
    hovered: Option<usize>,
    pressed: Option<usize>,
    /// The control the keyboard is on.
    focus: Option<usize>,
    /// Set while the focus is on a field.
    editing: Option<Editing>,
    /// Where the text cursor is drawn.
    caret: Option<Area>,
    copied: Option<String>,
    /// How far each field has moved down, in reading order. Only text areas move.
    offsets: Vec<f32>,
    /// Size and scale of the last frame.
    frame: (u32, u32, f32),
    /// The state changed after the last frame.
    stale: bool,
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
            field: None,
            unbroken: false,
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
        Kind::Button { label, .. } => {
            let mut label = leaf(label, size);
            if let Some(words) = &mut label.content {
                words.unbroken = true;
            }
            Node {
                style: Style {
                    align: dryn_layout::Align::Center,
                    justify: dryn_layout::Align::Center,
                    ..style
                },
                content: None,
                children: vec![label],
            }
        }
        Kind::Field { multiline, .. } => Node {
            style,
            content: Some(Words {
                text: String::new(),
                size,
                field: Some((
                    FIELD_WIDTH * scale,
                    if *multiline { AREA_ROWS } else { 1.0 },
                )),
                unbroken: false,
            }),
            children: Vec::new(),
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

/// Where a line of text begins inside a field.
fn origin(inner: Area, width: f32, scroll: f32, direction: Direction) -> f32 {
    let space = match direction {
        Direction::LeftToRight => 0.0,
        Direction::RightToLeft => (inner.width - width).max(0.0),
    };
    inner.x + space - scroll
}

/// The whole pixels that an area touches, with some more at the right.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Limited to positive.
fn clip(area: Area, more: f32) -> Clip {
    let (x, y) = (area.x.floor(), area.y.floor());
    Clip {
        x: x as i32,
        y: y as i32,
        width: (area.x + area.width + more - x).ceil().max(0.0) as u32,
        height: (area.y + area.height - y).ceil().max(0.0) as u32,
    }
}

fn glyphs(placed: Vec<PlacedGlyph>, x: f32, y: f32, color: Color, list: &mut DrawList) {
    #[allow(clippy::cast_possible_truncation)] // Window positions are small.
    let (left, top) = (x.round() as i32, y.round() as i32);
    list.items.extend(placed.into_iter().map(|g| {
        Item::Glyph(Glyph {
            x: left + g.x,
            y: top + g.y,
            image: g.image,
            color,
        })
    }));
}

/// A frame being drawn.
struct Painting<'a> {
    scale: f32,
    /// Position among the fields of the one with the keyboard.
    editing: Option<usize>,
    list: &'a mut DrawList,
}

impl Painting<'_> {
    fn push(&mut self, item: Item) {
        self.list.items.push(item);
    }

    /// Draws some rows of a text that begins at `origin`.
    #[allow(clippy::cast_possible_truncation)] // Window positions are small.
    fn text(&mut self, content: &Content, rows: Range<usize>, origin: (f32, f32), color: Color) {
        let left = origin.0.round() as i32;
        self.list.items.extend(content.glyphs(rows).map(|(top, g)| {
            Item::Glyph(Glyph {
                x: left + g.x,
                y: (origin.1 + top).round() as i32 + g.y,
                image: Arc::clone(&g.image),
                color,
            })
        }));
    }

    /// Draws how far a text has moved, from 0 to 1, at the end of its field.
    fn bar(&mut self, area: Area, inner: Area, moved: f32, overflow: f32, from_end: bool) {
        let scale = self.scale;
        let part = inner.height / (inner.height + overflow);
        let length = (inner.height * part)
            .max(SHORTEST_BAR * scale)
            .min(inner.height);
        let bar = Area {
            x: if from_end {
                area.x + BAR * scale
            } else {
                area.x + area.width - 2.0 * BAR * scale
            },
            y: inner.y + (inner.height - length) * moved,
            width: BAR * scale,
            height: length,
        };
        self.push(rect(bar, 0.0, BAR * scale / 2.0, EDGE_COLOR));
    }
}

/// A field being drawn.
struct Field<'a> {
    value: &'a str,
    area: Area,
    multiline: bool,
    /// Position among the fields.
    nth: usize,
    focused: bool,
}

/// A piece of text, from one byte to another.
type Span = (usize, usize);

impl Editing {
    /// The text on the screen, with what is being composed in place of the selection. Also the
    /// selection, the composed part and the part being converted, and the cursor.
    fn shown(&self) -> (String, Span, [Span; 2], usize) {
        let text = self.editor.text();
        let (start, end) = self.editor.selection();
        let Some((composed, part)) = &self.compose else {
            let caret = self.editor.caret();
            return (text.to_owned(), (start, end), [(0, 0); 2], caret);
        };
        let before = text.get(..start).unwrap_or_default();
        let after = text.get(end..).unwrap_or_default();
        let (from, to) = part.unwrap_or((composed.len(), composed.len()));
        let place = |at: usize| start + at.min(composed.len());
        let whole = (start, start + composed.len());
        let shown = [before, composed, after].concat();
        let part = (place(from), place(to));
        (shown, (0, 0), [whole, part], part.0)
    }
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
            controls: Vec::new(),
            semantics: Vec::new(),
            pointer: None,
            hovered: None,
            pressed: None,
            focus: None,
            editing: None,
            caret: None,
            copied: None,
            offsets: Vec::new(),
            frame: (0, 0, 1.0),
            stale: false,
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
        self.stale = true;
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

    /// Where the text cursor was drawn, if a field has the keyboard, in physical pixels. The
    /// system shows its input method there.
    pub fn caret(&self) -> Option<Area> {
        self.caret
    }

    /// The text that the last event copied, for the clipboard.
    pub fn take_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    /// Describes one frame for a window of `width` x `height` physical pixels.
    pub fn draw(&mut self, width: u32, height: u32, scale: f32) -> DrawList {
        let root = (self.view)(&self.state);
        let tree = layout_node(&root, scale);
        let mut list = DrawList {
            background: BACKGROUND,
            items: Vec::new(),
        };
        self.frame = (width, height, scale);
        self.stale = false;
        // A field keeps the keyboard even if buttons appear before it: it is found by its
        // place among the fields.
        let editing = self.focused_field();
        if editing.is_some() {
            self.focus = None;
        }
        self.controls.clear();
        self.semantics.clear();
        self.caret = None;
        #[allow(clippy::cast_precision_loss)] // Window sizes are far below 2^24.
        let window = (width as f32, height as f32);
        let text = &mut self.text;
        let areas = compute(&tree, window.0, window.1, self.direction, |words, limit| {
            if let Some((width, rows)) = words.field {
                return (width, TextEngine::line_height(words.size) * rows);
            }
            let limit = limit.map(|limit| {
                if words.unbroken {
                    // Rounded up, or the last letter would not fit.
                    limit.max(text.longest_word(&words.text, words.size).ceil())
                } else {
                    limit
                }
            });
            let layout = text.layout(&words.text, words.size, limit);
            (layout.width.ceil(), layout.height)
        });
        // A tree that cannot be laid out shows as an empty window.
        let Ok(areas) = areas else { return list };
        let mut painting = Painting {
            scale,
            editing,
            list: &mut list,
        };
        self.paint(&root, &mut areas.into_iter(), &mut painting);
        // The widgets may have changed under a still pointer.
        self.hovered = self.pointer.and_then(|p| self.control_at(p));
        let controls = &self.controls;
        self.focus = self.focus.filter(|f| {
            // Another widget may be there now.
            controls
                .get(*f)
                .is_some_and(|c| c.is_field() == editing.is_some())
        });
        if self.focus.is_none() {
            self.editing = None;
        }
        let fields = controls.iter().filter(|c| c.is_field()).count();
        self.offsets.truncate(fields);
        self.text.end_frame();
        list
    }

    /// Draws an element whose area is next in `areas`, then its children.
    fn paint(
        &mut self,
        element: &Element<M>,
        areas: &mut impl Iterator<Item = Area>,
        painting: &mut Painting<'_>,
    ) {
        let scale = painting.scale;
        let Some(area) = areas.next() else { return };
        match &element.kind {
            Kind::Group(children) => {
                if let Some((color, radius)) = element.background {
                    painting.push(rect(area, 0.0, radius * scale, color));
                }
                for child in children {
                    self.paint(child, areas, painting);
                }
            }
            Kind::Text(words) => {
                if let Some((color, radius)) = element.background {
                    painting.push(rect(area, 0.0, radius * scale, color));
                }
                let size = element.size * scale;
                self.words(words, size, area, element.color, painting.list);
                self.describe(Role::Label, words, element, area, false);
            }
            Kind::Button { label, message } => {
                let index = self.controls.len();
                let focused = self.focus == Some(index);
                let (color, radius) = element.background.unwrap_or((ACCENT, 0.0));
                let shade = match (self.pressed == Some(index), self.hovered == Some(index)) {
                    (true, true) => 25,
                    (_, true) => 10,
                    _ => 0,
                };
                if focused {
                    let ring = RING * scale;
                    painting.push(rect(area, ring, radius * scale, darker(color, 40)));
                }
                painting.push(rect(area, 0.0, radius * scale, darker(color, shade)));
                if let Some(inner) = areas.next() {
                    let size = element.size * scale;
                    self.words(label, size, inner, element.color, painting.list);
                }
                self.controls.push(Control {
                    area,
                    action: Action::Press(message.clone()),
                });
                self.describe(Role::Button, label, element, area, focused);
            }
            Kind::Field {
                value,
                change,
                multiline,
            } => {
                let nth = self.controls.iter().filter(|c| c.is_field()).count();
                let focused = painting.editing == Some(nth);
                if focused {
                    self.focus = Some(self.controls.len());
                }
                if self.offsets.len() <= nth {
                    self.offsets.push(0.0);
                }
                let place = Field {
                    value,
                    area,
                    multiline: *multiline,
                    nth,
                    focused,
                };
                let (inner, origin, overflow) = self.field(&place, element, painting);
                self.controls.push(Control {
                    area,
                    action: Action::Edit {
                        value: value.clone(),
                        size: element.size * scale,
                        inner,
                        origin,
                        multiline: *multiline,
                        overflow,
                        change: change.clone(),
                    },
                });
                let role = if *multiline {
                    Role::TextArea
                } else {
                    Role::TextField
                };
                let name = element.label.as_deref().unwrap_or_default();
                self.describe(role, name, element, area, focused);
                if let Some(last) = self.semantics.last_mut() {
                    last.value = Some(value.clone());
                }
            }
        }
    }

    /// Draws the box of a field and returns where its text shows.
    fn frame_of(
        &self,
        field: &Field<'_>,
        element: &Element<M>,
        painting: &mut Painting<'_>,
    ) -> Area {
        let (scale, area) = (painting.scale, field.area);
        let (back, radius) = element.background.unwrap_or((BACKGROUND, 0.0));
        let (edge, edge_color) = if field.focused {
            (FOCUSED_EDGE * scale, ACCENT)
        } else {
            (EDGE * scale, EDGE_COLOR)
        };
        painting.push(rect(area, 0.0, radius * scale, edge_color));
        painting.push(rect(area, -edge, radius * scale, back));
        let padding = scaled(&element.style, scale).padding;
        let left = match self.direction {
            Direction::LeftToRight => padding.start,
            Direction::RightToLeft => padding.end,
        };
        Area {
            x: area.x + left,
            y: area.y + padding.top,
            width: (area.width - padding.start - padding.end).max(0.0),
            height: (area.height - padding.top - padding.bottom).max(0.0),
        }
    }

    /// Draws a field. Returns where its text shows, where it begins and how far it can move.
    fn field(
        &mut self,
        field: &Field<'_>,
        element: &Element<M>,
        painting: &mut Painting<'_>,
    ) -> (Area, (f32, f32), f32) {
        let scale = painting.scale;
        let inner = self.frame_of(field, element, painting);
        let size = element.size * scale;
        let from_end = self.direction == Direction::RightToLeft;
        let width = field.multiline.then_some(inner.width);

        let mut editing = self.editing.as_mut().filter(|_| field.focused);
        let (shown, selected, composed, caret) = match &mut editing {
            Some(editing) => {
                editing.editor.sync(field.value);
                editing.shown()
            }
            None => (field.value.to_owned(), (0, 0), [(0, 0); 2], 0),
        };
        let content = self.text.content(&shown, size, width, from_end);
        let height = content.line_height();
        let at = content.place(caret);

        // Move the text as little as possible to show the cursor.
        let mut offset = self.offsets.get(field.nth).copied().unwrap_or(0.0);
        let mut scroll = 0.0;
        if let Some(editing) = &mut editing {
            if std::mem::take(&mut editing.follow) && field.multiline {
                offset = offset.max(at.1 + height - inner.height).min(at.1);
            }
            if !field.multiline {
                scroll = editing
                    .scroll
                    .clamp((at.0 - inner.width).max(0.0), at.0.max(0.0))
                    .min((content.width() - inner.width).max(0.0));
                editing.scroll = scroll;
            }
        }
        let overflow = if field.multiline {
            (content.height() - inner.height).max(0.0)
        } else {
            0.0
        };
        offset = offset.clamp(0.0, overflow).round();
        if let Some(kept) = self.offsets.get_mut(field.nth) {
            *kept = offset;
        }
        let origin = if field.multiline {
            (inner.x, inner.y - offset)
        } else {
            // In the middle of a field taller than its text.
            let top = inner.y + (inner.height - height) / 2.0;
            let x = origin(inner, content.width(), scroll, self.direction);
            (x, top)
        };

        // The cursor may stand right after the last letter.
        painting.push(Item::Clip(Some(clip(inner, CARET * scale))));
        if shown.is_empty()
            && let Some(words) = &element.placeholder
        {
            let hint = self.text.content(words, size, width, from_end);
            let x = if field.multiline {
                origin.0
            } else {
                self::origin(inner, hint.width(), 0.0, self.direction)
            };
            let rows = hint.between(0.0, inner.height);
            painting.text(&hint, rows, (x, origin.1), PLACEHOLDER_COLOR);
        }
        let rows = content.between(inner.y - origin.1, inner.y - origin.1 + inner.height);
        let mut stripe = |(start, end): Span, thickness: f32, color: Color| {
            for (left, right, top) in content.spans(start, end, rows.clone()) {
                let area = Area {
                    x: origin.0 + left,
                    y: origin.1 + top + height - thickness,
                    width: right - left,
                    height: thickness,
                };
                painting.push(rect(area, 0.0, 0.0, color));
            }
        };
        stripe(selected, height, SELECTION);
        stripe(composed[0], scale.round().max(1.0), ACCENT);
        stripe(composed[1], (2.0 * scale).round().max(1.0), ACCENT);
        if field.focused {
            let caret = Area {
                x: (origin.0 + at.0.min(content.width().max(inner.width))).round(),
                y: origin.1 + at.1,
                width: (CARET * scale).round().max(1.0),
                height,
            };
            painting.push(rect(caret, 0.0, 0.0, element.color));
            self.caret = Some(caret);
        }
        painting.text(&content, rows, origin, element.color);
        painting.push(Item::Clip(None));
        if overflow > 0.0 {
            painting.bar(field.area, inner, offset / overflow, overflow, from_end);
        }
        (inner, origin, overflow)
    }

    fn words(&mut self, words: &str, size: f32, area: Area, color: Color, list: &mut DrawList) {
        let layout = self.text.layout(words, size, Some(area.width));
        // Text begins where reading starts.
        let space = match self.direction {
            Direction::LeftToRight => 0.0,
            Direction::RightToLeft => (area.width - layout.width.ceil()).max(0.0),
        };
        glyphs(layout.glyphs, area.x + space, area.y, color, list);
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
            value: None,
            placeholder: element.placeholder.clone(),
            lang: element.lang.clone(),
            area,
            focused,
        });
    }

    fn control_at(&self, (x, y): (f32, f32)) -> Option<usize> {
        self.controls.iter().position(|c| c.area.contains(x, y))
    }

    /// The position among the fields of the one with the keyboard.
    fn focused_field(&self) -> Option<usize> {
        let focus = self.focus.filter(|_| self.editing.is_some())?;
        let before = self.controls.get(..focus)?;
        Some(before.iter().filter(|c| c.is_field()).count())
    }

    /// Changes the state and remembers that the last frame no longer shows it.
    fn send(&mut self, message: M) {
        (self.update)(&mut self.state, message);
        self.stale = true;
    }

    fn press(&mut self, index: usize) {
        if let Some(Control {
            action: Action::Press(message),
            ..
        }) = self.controls.get(index)
        {
            self.send(message.clone());
        }
    }

    /// Puts the keyboard on a control, or on none.
    fn set_focus(&mut self, focus: Option<usize>) {
        if self.focus == focus {
            return;
        }
        self.focus = focus;
        let control = focus.and_then(|index| self.controls.get(index));
        self.editing = match control.map(|c| &c.action) {
            Some(Action::Edit {
                value, multiline, ..
            }) => Some(Editing {
                editor: if *multiline {
                    Editor::multiline(value.as_str())
                } else {
                    Editor::new(value.as_str())
                },
                follow: true,
                ..Editing::default()
            }),
            _ => None,
        };
    }

    /// Whether the field with the keyboard has several lines.
    fn multiline(&self) -> bool {
        let control = self.focus.and_then(|index| self.controls.get(index));
        control.is_some_and(|c| {
            matches!(
                c.action,
                Action::Edit {
                    multiline: true,
                    ..
                }
            )
        })
    }

    /// Puts the cursor of the field with the keyboard where the pointer is.
    fn point(&mut self, select: bool) -> bool {
        let Some((x, y)) = self.pointer else {
            return false;
        };
        self.place(select, |content, (left, top), _| {
            Some((content.hit(x - left, y - top), None))
        })
    }

    /// Puts the cursor of the field with the keyboard somewhere in its rows. `find` gets where
    /// they begin and how many fit, and returns the place, and where the cursor wants to be
    /// on the next change of row.
    fn place(
        &mut self,
        select: bool,
        find: impl FnOnce(&Content, (f32, f32), usize) -> Option<(usize, Option<f32>)>,
    ) -> bool {
        let control = self.focus.and_then(|index| self.controls.get(index));
        let (Some(control), Some(editing)) = (control, &mut self.editing) else {
            return false;
        };
        let Action::Edit {
            size,
            inner,
            origin,
            multiline,
            ..
        } = &control.action
        else {
            return false;
        };
        let from_end = self.direction == Direction::RightToLeft;
        let width = multiline.then_some(inner.width);
        let text = editing.editor.text();
        let content = self.text.content(text, *size, width, from_end);
        let page = content.between(0.0, inner.height - content.line_height());
        let Some((at, goal)) = find(&content, *origin, page.len()) else {
            return false;
        };
        editing.goal = goal;
        editing.follow = true;
        editing.editor.place(at, select)
    }

    /// Moves the text cursor.
    fn go(&mut self, to: Move, select: bool) -> bool {
        let Some(editing) = &mut self.editing else {
            return false;
        };
        let by_rows = matches!(
            to,
            Move::Up | Move::Down | Move::PageUp | Move::PageDown | Move::LineStart | Move::LineEnd
        );
        let (caret, goal) = (editing.editor.caret(), editing.goal.take());
        if !by_rows || !self.multiline() {
            let Some(editing) = &mut self.editing else {
                return false;
            };
            editing.follow = true;
            return editing.editor.go(to, select);
        }
        self.place(select, |content, _, page| {
            let row = content.row_of(caret);
            let next = match to {
                Move::LineStart => return Some((content.ends(row).0, None)),
                Move::LineEnd => return Some((content.ends(row).1, None)),
                Move::Up => row.saturating_sub(1),
                Move::PageUp => row.saturating_sub(page),
                Move::Down => row + 1,
                _ => row + page,
            }
            .min(content.rows().saturating_sub(1));
            let x = goal.unwrap_or_else(|| content.place(caret).0);
            // Above the first row and below the last one there is nowhere to go.
            let at = if next == row {
                caret
            } else {
                content.hit_row(next, x)
            };
            Some((at, Some(x)))
        })
    }

    /// Moves the text area under the pointer. Returns whether it moved.
    fn scroll(&mut self, by: f32) -> bool {
        let hovered = self.hovered.and_then(|i| Some((i, self.controls.get(i)?)));
        let Some((index, control)) = hovered else {
            return false;
        };
        let Action::Edit { overflow, .. } = control.action else {
            return false;
        };
        let before = self.controls.iter().take(index);
        let nth = before.filter(|c| c.is_field()).count();
        let Some(offset) = self.offsets.get_mut(nth) else {
            return false;
        };
        let moved = (*offset + by).clamp(0.0, overflow);
        let changed = (moved - *offset).abs() >= 0.5;
        *offset = moved;
        // Until it is drawn again, positions on the screen are the old ones.
        self.stale |= changed;
        changed
    }

    /// Changes the text of the field with the keyboard and tells the app.
    fn edit(&mut self, change: impl FnOnce(&mut Editor) -> bool) -> bool {
        let Some(editing) = &mut self.editing else {
            return false;
        };
        let composing = editing.compose.take().is_some();
        editing.follow = true;
        editing.goal = None;
        if !change(&mut editing.editor) {
            return composing;
        }
        let control = self.focus.and_then(|index| self.controls.get(index));
        if let Some(Control {
            action: Action::Edit { change, .. },
            ..
        }) = control
        {
            let message = (change.0)(editing.editor.text());
            self.send(message);
        }
        true
    }

    /// Handles an event. Returns whether the window must be drawn again.
    pub fn event(&mut self, event: Event) -> bool {
        // Several events can arrive between two frames: each one must see the result of the
        // one before.
        if self.stale {
            let (width, height, scale) = self.frame;
            self.draw(width, height, scale);
            self.stale = false;
        }
        match event {
            Event::PointerMoved { x, y } => {
                self.pointer = Some((x, y));
                let hovered = self.control_at((x, y));
                let last = std::mem::replace(&mut self.hovered, hovered);
                let selecting = self.editing.as_ref().is_some_and(|e| e.dragging);
                (selecting && self.point(true)) || self.repaints(last) != self.repaints(hovered)
            }
            Event::PointerLeft => {
                self.pointer = None;
                let last = self.hovered.take();
                self.repaints(last).is_some()
            }
            Event::PointerPressed => self.pointer_pressed(),
            Event::PointerReleased => {
                if let Some(editing) = &mut self.editing {
                    editing.dragging = false;
                }
                // A click is a press and a release on the same button.
                let pressed = self.pressed.take();
                if let Some(index) = pressed
                    && self.hovered == pressed
                {
                    self.press(index);
                }
                pressed.is_some()
            }
            Event::Key(key) => self.key(key),
            // Enter held down.
            Event::Text(text) if text == "\n" && !self.multiline() => false,
            Event::Text(text) => self.edit(|e| e.insert(&text)),
            Event::Paste(text) => self.edit(|e| e.insert(&text)),
            Event::Compose { text, part } => {
                let Some(editing) = &mut self.editing else {
                    return false;
                };
                let next = (!text.is_empty()).then_some((text, part));
                let changed = next != editing.compose;
                editing.compose = next;
                editing.follow = true;
                changed
            }
            Event::Scroll(by) => self.scroll(by),
            Event::Caret { to, select } => self.go(to, select),
            Event::SelectAll => {
                let editing = self.editing.as_mut();
                editing.is_some_and(|e| e.editor.select_all())
            }
            Event::Copy => {
                self.copy();
                false
            }
            // Without a selection, `erase` would take a letter.
            Event::Cut => self.copy() && self.edit(|e| e.erase(Move::Left)),
            Event::Erase(to) => self.edit(|e| e.erase(to)),
            Event::Undo => self.edit(Editor::undo),
            Event::Redo => self.edit(Editor::redo),
        }
    }

    /// The control under the pointer, if it looks different because of it.
    fn repaints(&self, hovered: Option<usize>) -> Option<usize> {
        hovered.filter(|index| self.controls.get(*index).is_some_and(|c| !c.is_field()))
    }

    fn pointer_pressed(&mut self) -> bool {
        let had_focus = self.focus.is_some();
        let hovered = self.hovered;
        if hovered.is_some_and(|i| self.controls.get(i).is_some_and(Control::is_field)) {
            self.set_focus(hovered);
            self.point(false);
            if let Some(editing) = &mut self.editing {
                editing.dragging = true;
            }
            return true;
        }
        // The pointer takes over from the keyboard: hide the ring.
        self.set_focus(None);
        self.pressed = hovered;
        had_focus || hovered.is_some()
    }

    fn key(&mut self, key: Key) -> bool {
        match (key, self.focus) {
            (Key::Tab | Key::BackTab, focus) => {
                let count = self.controls.len();
                if count == 0 {
                    return false;
                }
                let next = match (focus, key == Key::BackTab) {
                    (None, false) => 0,
                    (None, true) => count - 1,
                    (Some(f), false) => (f + 1) % count,
                    (Some(f), true) => (f + count - 1) % count,
                };
                self.set_focus(Some(next));
                // A long text stays as it is, so that one key does not replace it all.
                if !self.multiline()
                    && let Some(editing) = &mut self.editing
                {
                    editing.editor.select_all();
                }
                true
            }
            (Key::Space, _) if self.editing.is_some() => self.edit(|e| e.insert(" ")),
            (Key::Enter, _) if self.multiline() => self.edit(|e| e.insert("\n")),
            // Nothing says yet what Enter does in a field of one line.
            (Key::Enter, _) if self.editing.is_some() => false,
            (Key::Enter | Key::Space, Some(index)) => {
                self.press(index);
                true
            }
            (Key::Enter | Key::Space, None) => false,
        }
    }

    /// Keeps the selected text for the clipboard. Returns whether there is any.
    fn copy(&mut self) -> bool {
        let selected = self.editing.as_ref().map_or("", |e| e.editor.selected());
        if selected.is_empty() {
            return false;
        }
        self.copied = Some(selected.to_owned());
        true
    }
}
