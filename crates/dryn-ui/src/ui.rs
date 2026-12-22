// SPDX-License-Identifier: Zlib

//! Draws the widgets of a state and answers to events.

use std::ops::Range;
use std::sync::Arc;

use dryn_core::{Event, FieldText, Key, Move, Piece, Request, Role, Semantic, Semantics};
use dryn_layout::{Area, Axis, Direction, Edges, Node, Style, compute};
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
/// How far an arrow key moves the content of a scroll, and which part of its height a page is.
const STEP: f32 = 40.0;
const PAGE: f32 = 0.9;
/// How many letters a piece of text for a screen reader has at most: they are counted in a byte.
const PIECE: usize = 255;
/// Width of the text cursor.
const CARET: f32 = 1.5;
/// Dark enough to read on white.
const PLACEHOLDER_COLOR: Color = Color::rgb(107, 114, 128);
const SELECTION: Color = Color::rgb(191, 215, 254);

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
    /// The part of it that shows.
    visible: Area,
    /// The scroll it is in.
    scroller: Option<usize>,
    action: Action<M>,
}

impl<M> Control<M> {
    fn is_field(&self) -> bool {
        matches!(self.action, Action::Edit { .. })
    }
}

/// A widget of the last frame that moves its content up and down.
struct Scroller {
    area: Area,
    /// The part of it that shows.
    visible: Area,
    /// How far its content can move.
    overflow: f32,
    /// The scroll it is in.
    parent: Option<usize>,
    /// Its entry in the semantic tree.
    entry: usize,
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
    /// The scrolls of the last frame, in reading order, and how far each one has moved.
    scrollers: Vec<Scroller>,
    scrolled: Vec<f32>,
    /// Filled areas, and how many controls were drawn before: those are behind.
    covers: Vec<(Area, usize)>,
    /// What has the keyboard must be in sight in the next frame.
    reveal: bool,
    /// The widgets of the last frame and their areas, until the state changes. Moving the
    /// pointer or a scroll does not lay them out again.
    laid: Option<(Element<M>, Vec<Area>)>,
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
        // One box that can be short, and another inside that is as tall as its content.
        Kind::Scroll(children) => Node {
            style: Style {
                scroll: true,
                gap: 0.0,
                padding: Edges::default(),
                align: dryn_layout::Align::Stretch,
                ..style.clone()
            },
            content: None,
            children: vec![Node {
                style: Style {
                    axis: Axis::Column,
                    width: None,
                    height: None,
                    grow: 0.0,
                    fill: false,
                    ..style
                },
                content: None,
                children: children.iter().map(|c| layout_node(c, scale)).collect(),
            }],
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

/// The areas of a layout, moved up by the scrolls around them.
struct Areas<'a> {
    list: std::slice::Iter<'a, Area>,
    moved: f32,
}

impl Areas<'_> {
    fn next(&mut self) -> Option<Area> {
        let area = *self.list.next()?;
        Some(Area {
            y: area.y - self.moved,
            ..area
        })
    }
}

/// The parts of a text that a screen reader goes through, for a text that begins at `origin`.
fn pieces(content: &Content, text: &str, origin: (f32, f32)) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut top = origin.1;
    for row in 0..content.rows() {
        let (mut start, mut letters) = content.letters(text, row);
        for letter in &mut letters {
            letter.x += origin.0;
        }
        // An empty row is a piece too.
        let chunks = letters.len().div_ceil(PIECE).max(1);
        let mut rest = letters.as_slice();
        for chunk in 0..chunks {
            let (letters, after) = rest.split_at(rest.len().min(PIECE));
            rest = after;
            let end = start + letters.iter().map(|l| usize::from(l.len)).sum::<usize>();
            let left = letters.iter().map(|l| l.x).reduce(f32::min);
            let right = letters.iter().map(|l| l.x + l.width).reduce(f32::max);
            let left = left.unwrap_or(origin.0);
            pieces.push(Piece {
                text: text.get(start..end).unwrap_or_default().to_owned(),
                area: Area {
                    x: left,
                    y: top,
                    width: right.unwrap_or(left) - left,
                    height: content.line_height(),
                },
                letters: letters.to_vec(),
                continues: chunk > 0,
            });
            start = end;
        }
        top += content.line_height();
    }
    pieces
}

/// A frame being drawn.
struct Painting<'a> {
    scale: f32,
    /// What shows, if not everything.
    clip: Option<Clip>,
    /// The scroll being drawn.
    scroller: Option<usize>,
    /// Position among the fields of the one with the keyboard.
    editing: Option<usize>,
    list: &'a mut DrawList,
}

impl Painting<'_> {
    fn push(&mut self, item: Item) {
        self.list.items.push(item);
    }

    /// From here on, shows only what is inside `clip` and what already showed. Returns what to
    /// give to [`Self::restore`] afterwards.
    fn clip_to(&mut self, clip: Clip) -> Option<Clip> {
        let before = self.clip;
        self.restore(Some(before.map_or(clip, |b| b.intersect(clip))));
        before
    }

    fn restore(&mut self, clip: Option<Clip>) {
        self.clip = clip;
        self.push(Item::Clip(clip));
    }

    /// The part of an area that shows.
    #[allow(clippy::cast_precision_loss)] // Window positions are far below 2^24.
    fn visible(&self, area: Area) -> Area {
        let Some(clip) = self.clip else { return area };
        let (x, y) = (area.x.max(clip.x as f32), area.y.max(clip.y as f32));
        let right = (area.x + area.width).min(clip.x as f32 + clip.width as f32);
        let bottom = (area.y + area.height).min(clip.y as f32 + clip.height as f32);
        Area {
            x,
            y,
            width: (right - x).max(0.0),
            height: (bottom - y).max(0.0),
        }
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
            scrollers: Vec::new(),
            scrolled: Vec::new(),
            covers: Vec::new(),
            reveal: false,
            laid: None,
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
        self.laid = None;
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

    /// The semantic tree of the last frame, with the text of its fields.
    pub fn accessible(&mut self) -> Semantics {
        let from_end = self.direction == Direction::RightToLeft;
        let fields = self.semantics.iter().enumerate();
        let fields = fields.filter(|(_, s)| matches!(s.role, Role::TextField | Role::TextArea));
        let controls = self.controls.iter().filter(|c| c.is_field());
        let mut texts = Vec::new();
        for ((entry, semantic), control) in fields.zip(controls) {
            let Action::Edit {
                value,
                size,
                inner,
                origin,
                multiline,
                ..
            } = &control.action
            else {
                continue;
            };
            let width = multiline.then_some(inner.width);
            let content = self.text.content(value, *size, width, from_end);
            let editing = self.editing.as_ref().filter(|_| semantic.focused);
            texts.push(FieldText {
                entry,
                pieces: pieces(&content, value, *origin),
                selection: editing.map(|e| (e.editor.anchor(), e.editor.caret())),
            });
        }
        Semantics {
            entries: self.semantics.clone(),
            texts,
        }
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
        let same = self.frame == (width, height, scale);
        self.frame = (width, height, scale);
        self.stale = false;
        let (root, areas) = match self.laid.take() {
            Some(laid) if same => laid,
            _ => self.lay_out(width, height, scale),
        };
        let mut list = self.paint_all(&root, &areas, scale);
        // Only drawing says where the cursor is, so moving to it takes a second time.
        if std::mem::take(&mut self.reveal) && self.show_focus() {
            list = self.paint_all(&root, &areas, scale);
        }
        self.laid = Some((root, areas));
        self.text.end_frame();
        list
    }

    /// Describes the widgets of the state and places them.
    fn lay_out(&mut self, width: u32, height: u32, scale: f32) -> (Element<M>, Vec<Area>) {
        let root = (self.view)(&self.state);
        let tree = layout_node(&root, scale);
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
        (root, areas.unwrap_or_default())
    }

    /// Draws all the widgets and remembers where they are.
    fn paint_all(&mut self, root: &Element<M>, areas: &[Area], scale: f32) -> DrawList {
        let mut list = DrawList {
            background: BACKGROUND,
            items: Vec::new(),
        };
        // A field keeps the keyboard even if buttons appear before it: it is found by its
        // place among the fields.
        let editing = self.focused_field();
        if editing.is_some() {
            self.focus = None;
        }
        self.controls.clear();
        self.semantics.clear();
        self.scrollers.clear();
        self.covers.clear();
        self.caret = None;
        let mut painting = Painting {
            scale,
            clip: None,
            scroller: None,
            editing,
            list: &mut list,
        };
        let mut areas = Areas {
            list: areas.iter(),
            moved: 0.0,
        };
        self.paint(root, &mut areas, &mut painting);
        self.scrolled.truncate(self.scrollers.len());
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
        list
    }

    /// Moves the scrolls around what has the keyboard until it shows. Returns whether any did.
    fn show_focus(&mut self) -> bool {
        let Some(control) = self.focus.and_then(|index| self.controls.get(index)) else {
            return false;
        };
        let mut area = control.area;
        if let (Action::Edit { multiline, .. }, Some(caret)) = (&control.action, self.caret)
            && *multiline
        {
            area = caret;
        }
        let scroller = control.scroller;
        self.show(area, scroller)
    }

    /// Moves a scroll and those around it until an area inside shows. Returns whether any did.
    fn show(&mut self, mut area: Area, scroller: Option<usize>) -> bool {
        // Room for the ring.
        let ring = RING * self.frame.2;
        area.y -= ring;
        area.height += 2.0 * ring;
        let mut next = scroller;
        let mut any = false;
        while let Some(index) = next {
            let Some(scroller) = self.scrollers.get(index) else {
                break;
            };
            let above = area.y - scroller.area.y;
            let below = above + area.height - scroller.area.height;
            next = scroller.parent;
            // What does not fit shows from its top.
            let moved = self.scroll_by(index, below.max(0.0).min(above));
            area.y -= moved;
            any |= moved != 0.0;
        }
        any
    }

    /// Moves the content of a scroll. Returns how far it went.
    fn scroll_by(&mut self, index: usize, by: f32) -> f32 {
        let scroller = self.scrollers.get(index);
        let (Some(scroller), Some(offset)) = (scroller, self.scrolled.get_mut(index)) else {
            return 0.0;
        };
        let before = *offset;
        *offset = (before + by).clamp(0.0, scroller.overflow).round();
        *offset - before
    }

    /// Moves a scroll, or if it is at its end the one around it. Returns whether one moved.
    fn scroll_from(&mut self, from: Option<usize>, by: impl Fn(&Scroller) -> f32) -> bool {
        let mut next = from;
        while let Some(index) = next {
            let Some(scroller) = self.scrollers.get(index) else {
                break;
            };
            next = scroller.parent;
            let by = by(scroller);
            if self.scroll_by(index, by) != 0.0 {
                // Until it is drawn again, positions on the screen are the old ones.
                self.stale = true;
                return true;
            }
        }
        false
    }

    /// The innermost scroll under the pointer.
    fn scroller_at_pointer(&self) -> Option<usize> {
        let (x, y) = self.pointer?;
        self.scrollers
            .iter()
            .rposition(|s| s.visible.contains(x, y))
    }

    /// Moves the content with the keyboard, when no text is being edited.
    fn turn_page(&mut self, to: Move) -> bool {
        let step = STEP * self.frame.2;
        let by = move |s: &Scroller| match to {
            Move::Up => -step,
            Move::Down => step,
            Move::PageUp => -s.area.height * PAGE,
            Move::PageDown => s.area.height * PAGE,
            Move::Start | Move::LineStart => -s.overflow,
            Move::End | Move::LineEnd => s.overflow,
            Move::Left | Move::Right | Move::WordLeft | Move::WordRight => 0.0,
        };
        let control = self.focus.and_then(|index| self.controls.get(index));
        let from = control
            .and_then(|c| c.scroller)
            .or_else(|| self.scroller_at_pointer())
            .or_else(|| self.scrollers.iter().position(|s| s.overflow > 0.0));
        self.scroll_from(from, by)
    }

    /// Draws what is behind the content of an element.
    fn back(&mut self, element: &Element<M>, area: Area, painting: &mut Painting<'_>) {
        if let Some((color, radius)) = element.background {
            painting.push(rect(area, 0.0, radius * painting.scale, color));
            self.covers
                .push((painting.visible(area), self.controls.len()));
        }
    }

    /// Draws the content of a scroll, whose area is next in `areas`, and how far it has moved.
    fn scroll_area(
        &mut self,
        element: &Element<M>,
        children: &[Element<M>],
        area: Area,
        areas: &mut Areas<'_>,
        painting: &mut Painting<'_>,
    ) {
        let Some(content) = areas.next() else { return };
        let overflow = (content.height - area.height).max(0.0).ceil();
        let index = self.scrollers.len();
        if self.scrolled.len() <= index {
            self.scrolled.push(0.0);
        }
        self.scrollers.push(Scroller {
            area,
            visible: painting.visible(area),
            overflow,
            parent: painting.scroller,
            entry: self.semantics.len(),
        });
        self.describe(Role::Scroll, "", element, area, false, painting);
        self.scroll_by(index, 0.0);
        let offset = self.scrolled.get(index).copied().unwrap_or(0.0);

        // The ring of a button that touches the side needs some room. Above and below there is
        // only room at the ends, where nothing else can show.
        let ring = RING * painting.scale;
        let above = if offset == 0.0 { ring } else { 0.0 };
        let below = if offset >= overflow { ring } else { 0.0 };
        let shown = Area {
            x: area.x - ring,
            y: area.y - above,
            width: area.width + ring,
            height: area.height + above + below,
        };
        let clip = painting.clip_to(clip(shown, ring));
        let around = painting.scroller.replace(index);
        areas.moved += offset;
        for child in children {
            self.paint(child, areas, painting);
        }
        areas.moved -= offset;
        painting.scroller = around;
        painting.restore(clip);
        if overflow > 0.0 {
            let from_end = self.direction == Direction::RightToLeft;
            painting.bar(area, area, offset / overflow, overflow, from_end);
        }
    }

    /// Draws an element whose area is next in `areas`, then its children.
    fn paint(&mut self, element: &Element<M>, areas: &mut Areas<'_>, painting: &mut Painting<'_>) {
        let scale = painting.scale;
        let Some(area) = areas.next() else { return };
        let visible = painting.visible(area);
        let hidden = visible.width <= 0.0 || visible.height <= 0.0;
        let drawn = painting.list.items.len();
        match &element.kind {
            Kind::Scroll(children) => {
                self.back(element, area, painting);
                self.scroll_area(element, children, area, areas, painting);
            }
            Kind::Group(children) => {
                self.back(element, area, painting);
                for child in children {
                    self.paint(child, areas, painting);
                }
            }
            Kind::Text(words) => {
                self.back(element, area, painting);
                if !hidden {
                    let size = element.size * scale;
                    self.words(words, size, area, element.color, painting.list);
                }
                self.describe(Role::Label, words, element, area, false, painting);
            }
            Kind::Button { label, message } => {
                self.button(element, label, message, area, areas, painting);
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
                    visible,
                    scroller: painting.scroller,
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
                self.describe(role, name, element, area, focused, painting);
                if let Some(last) = self.semantics.last_mut() {
                    last.value = Some(value.clone());
                }
            }
        }
        // A group may be smaller than what it has inside.
        if hidden && !matches!(element.kind, Kind::Group(_)) {
            painting.list.items.truncate(drawn);
        }
    }

    /// Draws a button, whose label is next in `areas`.
    fn button(
        &mut self,
        element: &Element<M>,
        label: &str,
        message: &M,
        area: Area,
        areas: &mut Areas<'_>,
        painting: &mut Painting<'_>,
    ) {
        let scale = painting.scale;
        let visible = painting.visible(area);
        let hidden = visible.width <= 0.0 || visible.height <= 0.0;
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
        if let Some(inner) = areas.next()
            && !hidden
        {
            let size = element.size * scale;
            self.words(label, size, inner, element.color, painting.list);
        }
        self.controls.push(Control {
            area,
            visible,
            scroller: painting.scroller,
            action: Action::Press(message.clone()),
        });
        self.describe(Role::Button, label, element, area, focused, painting);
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
        let around = painting.clip_to(clip(inner, CARET * scale));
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
        painting.restore(around);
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
        painting: &Painting<'_>,
    ) {
        let around = painting.scroller;
        let parent = around.and_then(|index| self.scrollers.get(index));
        self.semantics.push(Semantic {
            parent: parent.map(|scroller| scroller.entry),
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
        // The last one drawn is on top.
        let mut covers = self.covers.iter().rev();
        let cover = covers.find(|(area, _)| area.contains(x, y));
        let behind = cover.map_or(0, |(_, before)| *before);
        let index = self
            .controls
            .iter()
            .rposition(|c| c.visible.contains(x, y))?;
        (index >= behind).then_some(index)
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
        self.laid = None;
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

    /// Moves what is under the pointer. Returns whether it moved.
    fn scroll(&mut self, by: f32) -> bool {
        if self.scroll_text(by) {
            return true;
        }
        let moved = self.scroll_from(self.scroller_at_pointer(), |_| by);
        // The pointer decides now what shows, and not the keyboard.
        self.reveal &= !moved;
        moved
    }

    /// Moves the text area under the pointer. Returns whether it moved.
    fn scroll_text(&mut self, by: f32) -> bool {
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
        // The keyboard may act on something that a scroll has hidden.
        self.reveal |= !matches!(
            event,
            Event::PointerMoved { .. }
                | Event::PointerLeft
                | Event::PointerPressed
                | Event::PointerReleased
                | Event::Scroll(_)
                | Event::Copy
        );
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
            Event::Caret { to, .. } if self.editing.is_none() => {
                // It would bring the button with the keyboard back.
                self.reveal = false;
                self.turn_page(to)
            }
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
            Event::Request { role, nth, request } => self.request(role, nth, request),
        }
    }

    /// Does what a screen reader asks of a widget.
    fn request(&mut self, role: Role, nth: usize, request: Request) -> bool {
        let same = self.semantics.iter().enumerate();
        let mut same = same.filter(|(_, s)| s.role == role);
        let Some((entry, semantic)) = same.nth(nth) else {
            return false;
        };
        if request == Request::Show {
            let around = semantic.parent;
            let area = semantic.area;
            let scroller = self.scrollers.iter().position(|s| Some(s.entry) == around);
            self.reveal = false;
            let moved = self.show(area, scroller);
            self.stale |= moved;
            return moved;
        }
        let is_control = |role| !matches!(role, Role::Label | Role::Scroll);
        if !is_control(role) {
            return false;
        }
        let before = self.semantics.iter().take(entry);
        let index = before.filter(|s| is_control(s.role)).count();
        if role == Role::Button {
            match request {
                Request::Press => self.press(index),
                Request::Focus => self.set_focus(Some(index)),
                _ => return false,
            }
            return true;
        }
        self.set_focus(Some(index));
        match request {
            Request::Select { anchor, caret } => {
                if let Some(editing) = &mut self.editing {
                    editing.editor.place(anchor, false);
                    editing.editor.place(caret, true);
                    editing.follow = true;
                    editing.goal = None;
                }
            }
            Request::Insert(text) => {
                self.edit(|e| e.insert(&text));
            }
            Request::SetText(text) => {
                self.edit(|e| {
                    e.select_all();
                    if text.is_empty() {
                        e.erase(Move::Left)
                    } else {
                        e.insert(&text)
                    }
                });
            }
            Request::Press | Request::Focus | Request::Show => {}
        }
        true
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
