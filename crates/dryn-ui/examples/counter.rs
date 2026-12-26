// SPDX-License-Identifier: Zlib

//! The M3 demo, written in Rust: a counter.
//!
//! `cargo run --release -p dryn-ui --example counter [-- --cpu]`
//!
//! It prints what draws, and one line per frame with the count.

use std::io::Write;

use dryn_core::Event;
use dryn_platform::{App, Options, PlatformError, run};
use dryn_render::DrawList;
use dryn_ui::{Color, Element, Semantics, Ui, button, column, row, text};

#[derive(Clone, Copy)]
enum Message {
    Add,
    Subtract,
}

// `Ui` passes the state by reference, whatever its type.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn view(count: &i64) -> Element<Message> {
    let card = column([
        text("Contador")
            .size(18.0)
            .color(Color::rgb(75, 85, 99))
            .lang("es"),
        text(count.to_string()).size(64.0),
        row([
            button("Restar", Message::Subtract).background(Color::rgb(220, 38, 38), 24.0),
            button("Sumar", Message::Add).background(Color::rgb(37, 99, 235), 24.0),
        ])
        .gap(20.0),
    ])
    .centered()
    .gap(12.0)
    .padding(32.0)
    .background(Color::rgb(255, 255, 255), 16.0);
    column([card]).centered()
}

fn update(count: &mut i64, message: Message) {
    *count = match message {
        Message::Add => count.saturating_add(1),
        Message::Subtract => count.saturating_sub(1),
    };
}

/// Prints and flushes, so a script can read it while the window is open.
fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    // Nothing useful can be done if the output is closed.
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

struct Counter<V, U>(Ui<i64, Message, V, U>);

impl<V, U> App for Counter<V, U>
where
    V: Fn(&i64) -> Element<Message>,
    U: FnMut(&mut i64, Message),
{
    fn draw(&mut self, width: u32, height: u32, scale: f32) -> DrawList {
        say(&format!("frame, count {}", self.0.state()));
        self.0.draw(width, height, scale)
    }

    fn event(&mut self, event: Event) -> bool {
        self.0.event(event)
    }

    fn accessible(&mut self) -> Semantics {
        self.0.accessible()
    }
}

fn main() -> Result<(), PlatformError> {
    let options = Options {
        id: None,
        icon: None,
        title: "Contador".to_owned(),
        width: 480,
        height: 320,
        force_cpu: std::env::args().any(|a| a == "--cpu"),
    };
    let mut counter = Counter(Ui::new(0, view, update));
    let summary = run(options, &mut counter, |backend| {
        say(&format!("{backend:?}"));
    })?;
    say(&format!("{} frames shown", summary.frames));
    Ok(())
}
