// SPDX-License-Identifier: Zlib

//! A text of several lines driven by events, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, Key, Move};
use dryn_ui::{Element, Role, Semantic, Ui, column, text, text_area};

// `Ui` passes the state by reference, whatever its type.
#[allow(clippy::ptr_arg)]
fn view(words: &String) -> Element<String> {
    column([
        text("Notas"),
        text_area(words.as_str(), str::to_owned).layout(|s| s.fill = true),
    ])
}

fn update(words: &mut String, new: String) {
    *words = new;
}

type Notes = Ui<String, String, fn(&String) -> Element<String>, fn(&mut String, String)>;

fn notes(words: &str) -> Notes {
    let mut ui: Notes = Ui::new(
        words.to_owned(),
        view as fn(&String) -> _,
        update as fn(&mut String, _),
    );
    ui.draw(300, 200, 1.0);
    ui
}

fn area(ui: &Notes) -> &Semantic {
    let mut all = ui.semantics().iter();
    all.find(|s| s.role == Role::TextArea).unwrap()
}

fn go(ui: &mut Notes, to: Move) {
    ui.event(Event::Caret { to, select: false });
}

/// Where the cursor is drawn.
fn caret(ui: &mut Notes) -> (f32, f32) {
    ui.draw(300, 200, 1.0);
    let caret = ui.caret().unwrap();
    (caret.x, caret.y)
}

fn press(ui: &mut Notes, x: f32, y: f32) {
    ui.event(Event::PointerMoved { x, y });
    ui.event(Event::PointerPressed);
    ui.event(Event::PointerReleased);
}

#[test]
fn writes_several_lines() {
    let mut ui = notes("");
    assert!(
        (area(&ui).area.height - 177.0).abs() < 2.0,
        "it fills the window"
    );
    ui.event(Event::Key(Key::Tab));
    for piece in ["uno", "\n", "dos tres"] {
        ui.event(Event::Text(piece.to_owned()));
    }
    ui.event(Event::Key(Key::Enter));
    ui.event(Event::Paste("a\r\nb".to_owned()));
    assert_eq!(ui.state(), "uno\ndos tres\na\nb");
    // Up twice reaches the same column, though the row between is shorter.
    go(&mut ui, Move::Start);
    go(&mut ui, Move::Down);
    go(&mut ui, Move::LineEnd);
    go(&mut ui, Move::Down);
    go(&mut ui, Move::Down);
    go(&mut ui, Move::Up);
    go(&mut ui, Move::Up);
    ui.event(Event::Text("!".to_owned()));
    assert_eq!(ui.state(), "uno\ndos tres!\na\nb");
    go(&mut ui, Move::LineStart);
    ui.event(Event::Erase(Move::Left));
    assert_eq!(ui.state(), "unodos tres!\na\nb");
    ui.event(Event::Undo);
    assert_eq!(ui.state(), "uno\ndos tres!\na\nb");
    // There is nothing above the first row.
    go(&mut ui, Move::Start);
    assert!(!ui.event(Event::Caret {
        to: Move::Up,
        select: true
    }));
}

#[test]
fn a_press_finds_the_row() {
    let mut ui = notes("uno\ndos\ntres");
    let place = area(&ui).area;
    press(&mut ui, place.x + 200.0, place.y + 10.0 + 23.0 * 1.5);
    ui.event(Event::Text("!".to_owned()));
    assert_eq!(ui.state(), "uno\ndos!\ntres");
    // Below the last row it goes to the last one.
    press(&mut ui, place.x + 200.0, place.y + place.height - 3.0);
    ui.event(Event::Text("?".to_owned()));
    assert_eq!(ui.state(), "uno\ndos!\ntres?");
}

#[test]
fn moves_with_the_wheel_and_with_the_cursor() {
    let lines: Vec<String> = (0..100).map(|i| format!("fila {i}")).collect();
    let mut ui = notes(&lines.join("\n"));
    let place = area(&ui).area;
    let inside = |y: f32| y >= place.y && y < place.y + place.height;
    // Outside the text, the wheel does nothing.
    ui.event(Event::PointerMoved { x: 5.0, y: 2.0 });
    assert!(!ui.event(Event::Scroll(50.0)));
    press(&mut ui, place.x + 20.0, place.y + 10.0);
    let (_, top) = caret(&mut ui);
    assert!(!ui.event(Event::Scroll(-50.0)));
    assert!(ui.event(Event::Scroll(500.0)));
    // The cursor stays in its row, out of sight, until it is used.
    assert!((caret(&mut ui).1 - (top - 500.0)).abs() < 1.0);
    // What is under the pointer now is what gets pressed, before any frame.
    ui.event(Event::Scroll(23.0 * 10.0));
    press(&mut ui, place.x + 200.0, place.y + 10.0);
    ui.event(Event::Text("!".to_owned()));
    let changed = ui.state().lines().position(|l| l.ends_with('!')).unwrap();
    assert!((30..34).contains(&changed), "{changed}");
    assert!(inside(caret(&mut ui).1));

    go(&mut ui, Move::End);
    let (_, bottom) = caret(&mut ui);
    assert!(inside(bottom) && !ui.event(Event::Scroll(50.0)));
    go(&mut ui, Move::PageUp);
    assert!(inside(caret(&mut ui).1));
    go(&mut ui, Move::Start);
    assert!((caret(&mut ui).1 - top).abs() < 1.0);
    ui.event(Event::Scroll(900.0));
    ui.event(Event::Text("x".to_owned()));
    assert!((caret(&mut ui).1 - top).abs() < 1.0);
    // A shorter text cannot stay moved.
    go(&mut ui, Move::End);
    ui.event(Event::SelectAll);
    ui.event(Event::Text("a".to_owned()));
    assert!((caret(&mut ui).1 - top).abs() < 1.0);
}
