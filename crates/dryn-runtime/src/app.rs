// SPDX-License-Identifier: Zlib

//! Joins a DScript program with the widgets that show it.

use std::io::Write;

use dryn_core::Event;
use dryn_platform::{Answer, Job, TextCursor};
use dryn_render::DrawList;
use dryn_ui::{
    Align, Color, Edges, Element, Semantic, Semantics, Ui, button, column, row, scroll, stack,
    text, text_area, text_field,
};
use dryn_vm::{
    Handler, Native, Node, Program, Property, Report, Request, RuntimeError, Session, Trigger,
    Value, Widget,
};

/// Largest size a program may ask for, so that a wrong number cannot break the layout.
const MAX_SIZE: f32 = 100_000.0;

/// The program and the widgets it last described.
struct State<'o> {
    session: Session<'o>,
    nodes: Vec<Node>,
    error: Option<RuntimeError>,
}

impl State<'_> {
    fn update(&mut self, handler: &Handler, value: Option<Value>) -> Result<(), RuntimeError> {
        self.session.fire(handler, value)?;
        self.show()
    }

    fn resume(&mut self, task: u64, answer: Answer) -> Result<(), RuntimeError> {
        let value = answer.map(|text| match text {
            Some(text) => Value::Text(text.as_str().into()),
            None => Value::Unit,
        });
        self.session.resume(task, value)?;
        self.show()
    }

    fn show(&mut self) -> Result<(), RuntimeError> {
        self.nodes = self.session.view()?;
        self.session.settle()
    }
}

/// What the system has to do for a task.
fn job(request: &Request) -> Job {
    let text = |i: usize| request.args.get(i).map_or("", words).to_owned();
    match request.call {
        Native::PickOpen => Job::PickOpen,
        Native::PickSave => Job::PickSave,
        Native::ReadText => Job::ReadText(text(0)),
        Native::WriteText => Job::WriteText {
            path: text(0),
            text: text(1),
        },
    }
}

/// What a widget sends: what it does on the event, if it does something, and its new text.
type Message = Option<(Handler, Option<String>)>;
type View<'o> = fn(&State<'o>) -> Element<Message>;
type Update<'o> = fn(&mut State<'o>, Message);

/// A DScript program as the content of a window.
pub struct ProgramApp<'o> {
    ui: Ui<State<'o>, Message, View<'o>, Update<'o>>,
}

fn view(state: &State<'_>) -> Element<Message> {
    // The compiler makes sure that there is one widget at most.
    state.nodes.first().map_or_else(|| column([]), element)
}

fn update(state: &mut State<'_>, message: Message) {
    // After an error the state may be half changed, so nothing else runs.
    if let (Some((handler, text)), None) = (message, &state.error) {
        let value = text.map(|t| Value::Text(t.as_str().into()));
        state.error = state.update(&handler, value).err();
    }
}

fn number(value: &Value) -> f32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)] // Limited below.
    let number = match value {
        Value::Int(i) => *i as f32,
        Value::Float(f) => *f as f32,
        _ => 0.0,
    };
    if number.is_nan() {
        0.0
    } else {
        number.clamp(0.0, MAX_SIZE)
    }
}

fn words(value: &Value) -> &str {
    match value {
        Value::Text(t) => t,
        _ => "",
    }
}

fn align(value: &Value) -> Align {
    match words(value) {
        "center" => Align::Center,
        "end" => Align::End,
        "stretch" => Align::Stretch,
        _ => Align::Start,
    }
}

/// A color that the compiler wrote as `0xRRGGBB`.
fn color(value: &Value) -> Color {
    let Value::Int(number) = value else {
        return Color::rgb(0, 0, 0);
    };
    let [.., r, g, b] = number.to_be_bytes();
    Color::rgb(r, g, b)
}

/// The widget that a node of the program describes.
fn element(node: &Node) -> Element<Message> {
    let label = node
        .properties
        .iter()
        .find(|(p, _)| *p == Property::Value)
        .map_or("", |(_, v)| words(v));
    let handler = |event: Trigger| {
        let found = node.handlers.iter().find(|(e, _)| *e == event);
        found.map(|(_, handler)| handler.clone())
    };
    let children = node.children.iter().map(element);
    let mut made = match node.widget {
        Widget::Text => text(label),
        Widget::Button => button(label, handler(Trigger::Click).map(|h| (h, None))),
        Widget::TextField | Widget::TextArea => {
            let change = handler(Trigger::Change);
            let send = move |new: &str| {
                let change = change.clone()?;
                Some((change, Some(new.to_owned())))
            };
            if node.widget == Widget::TextArea {
                text_area(label, send)
            } else {
                text_field(label, send)
            }
        }
        Widget::Row => row(children),
        Widget::Column => column(children),
        Widget::Stack => stack(children),
        Widget::Scroll => scroll(children),
        Widget::Box => {
            let find = |name| node.properties.iter().find(|(p, _)| *p == name);
            let radius = find(Property::Radius).map_or(0.0, |(_, v)| number(v));
            match find(Property::Color) {
                Some((_, back)) => column(children).background(color(back), radius),
                None => column(children),
            }
        }
    };
    for (property, value) in &node.properties {
        made = match property {
            // Read when the widget is made.
            Property::Value | Property::Color | Property::Radius => made,
            Property::Label => made.label(words(value)),
            Property::Placeholder => made.placeholder(words(value)),
            Property::Lang => made.lang(words(value)),
            Property::Gap => made.gap(number(value)),
            Property::Padding => {
                let space = number(value);
                made.layout(|s| {
                    s.padding = Edges {
                        start: space,
                        end: space,
                        top: space,
                        bottom: space,
                    };
                })
            }
            Property::Width => made.layout(|s| s.width = Some(number(value))),
            Property::Height => made.layout(|s| s.height = Some(number(value))),
            Property::Grow => made.layout(|s| s.grow = number(value)),
            Property::Fill => made.layout(|s| s.fill = matches!(value, Value::Bool(true))),
            Property::Align => made.layout(|s| s.align = align(value)),
            Property::Justify => made.layout(|s| s.justify = align(value)),
        };
    }
    made
}

impl<'o> ProgramApp<'o> {
    /// Loads a program and describes its first widgets.
    ///
    /// # Errors
    ///
    /// Returns the [`RuntimeError`] that stopped the program.
    pub fn start(program: Program, out: Box<dyn Write + 'o>) -> Result<Self, RuntimeError> {
        let mut session = Session::start(program, out)?;
        let nodes = session.view()?;
        session.settle()?;
        let state = State {
            session,
            nodes,
            error: None,
        };
        Ok(Self {
            ui: Ui::new(state, view, update),
        })
    }

    /// The semantic tree of the last frame.
    #[must_use]
    pub fn semantics(&self) -> &[Semantic] {
        self.ui.semantics()
    }

    /// Ends the program and reports the objects that were never freed.
    ///
    /// # Errors
    ///
    /// Returns the [`RuntimeError`] that stopped the program, if one did.
    pub fn finish(self) -> Result<Report, RuntimeError> {
        // The widgets hold values of the program and go first.
        let State { session, error, .. } = self.ui.into_state();
        match error {
            Some(error) => Err(error),
            None => session.finish(),
        }
    }
}

impl dryn_platform::App for ProgramApp<'_> {
    fn draw(&mut self, width: u32, height: u32, scale: f32) -> DrawList {
        self.ui.draw(width, height, scale)
    }

    fn event(&mut self, event: Event) -> bool {
        self.ui.event(event)
    }

    fn text_cursor(&self) -> Option<TextCursor> {
        self.ui.caret().map(|area| TextCursor {
            x: area.x,
            y: area.y,
            width: area.width,
            height: area.height,
        })
    }

    fn accessible(&mut self) -> Semantics {
        self.ui.accessible()
    }

    fn take_copied(&mut self) -> Option<String> {
        self.ui.take_copied()
    }

    fn take_jobs(&mut self) -> Vec<(u64, Job)> {
        // Asking for the state to change it makes the next event lay the widgets out again.
        if !self.ui.state().session.has_requests() {
            return Vec::new();
        }
        let requests = self.ui.state_mut().session.take_requests();
        requests.iter().map(|r| (r.task, job(r))).collect()
    }

    fn job_done(&mut self, id: u64, answer: Answer) -> bool {
        let state = self.ui.state_mut();
        // After an error the state may be half changed, so nothing else runs.
        if state.error.is_none() {
            state.error = state.resume(id, answer).err();
        }
        true
    }

    fn finished(&self) -> bool {
        self.ui.state().error.is_some()
    }
}
