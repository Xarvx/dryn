// SPDX-License-Identifier: Zlib

//! A counter driven by events, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, Key};
use dryn_ui::{Direction, Element, Role, Ui, button, column, row, text};

#[derive(Clone, Copy)]
enum Message {
    Add,
    Subtract,
}

// `Ui` passes the state by reference, whatever its type.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn view(count: &i64) -> Element<Message> {
    column([
        text(count.to_string()).size(40.0),
        row([
            button("Restar", Message::Subtract).lang("es"),
            button("Sumar", Message::Add),
        ])
        .gap(8.0),
    ])
    .centered()
}

fn update(count: &mut i64, message: Message) {
    match message {
        Message::Add => *count += 1,
        Message::Subtract => *count -= 1,
    }
}

type Counter = Ui<i64, Message, fn(&i64) -> Element<Message>, fn(&mut i64, Message)>;

fn counter(direction: Direction) -> Counter {
    let mut ui: Counter = Ui::new(0, view as fn(&i64) -> _, update as fn(&mut i64, _));
    ui = ui.direction(direction);
    ui.draw(400, 300, 1.0);
    ui
}

fn center(ui: &Counter, name: &str) -> (f32, f32) {
    let area = ui.semantics().iter().find(|s| s.name == name).unwrap().area;
    (area.x + area.width / 2.0, area.y + area.height / 2.0)
}

fn click(ui: &mut Counter, name: &str) {
    let (x, y) = center(ui, name);
    ui.event(Event::PointerMoved { x, y });
    ui.event(Event::PointerPressed);
    ui.event(Event::PointerReleased);
    ui.draw(400, 300, 1.0);
}

#[test]
fn clicks_change_the_state() {
    let mut ui = counter(Direction::LeftToRight);
    click(&mut ui, "Sumar");
    click(&mut ui, "Sumar");
    click(&mut ui, "Restar");
    assert_eq!(*ui.state(), 1);
    assert_eq!(ui.semantics()[0].name, "1");
}

#[test]
fn releasing_outside_is_not_a_click() {
    let mut ui = counter(Direction::LeftToRight);
    let (x, y) = center(&ui, "Sumar");
    ui.event(Event::PointerMoved { x, y });
    assert!(ui.event(Event::PointerPressed));
    ui.event(Event::PointerMoved { x: 1.0, y: 1.0 });
    ui.event(Event::PointerReleased);
    assert_eq!(*ui.state(), 0);
    // Pressing on nothing does nothing.
    assert!(!ui.event(Event::PointerPressed));
    assert!(!ui.event(Event::PointerReleased));
}

#[test]
fn only_changes_ask_for_a_new_frame() {
    let mut ui = counter(Direction::LeftToRight);
    assert!(!ui.event(Event::PointerMoved { x: 1.0, y: 1.0 }));
    let (x, y) = center(&ui, "Sumar");
    assert!(ui.event(Event::PointerMoved { x, y }));
    assert!(!ui.event(Event::PointerMoved { x: x + 1.0, y }));
    assert!(ui.event(Event::PointerLeft));
    assert!(!ui.event(Event::Key(Key::Enter)));
}

#[test]
fn keyboard_reaches_and_presses_every_button() {
    let mut ui = counter(Direction::LeftToRight);
    ui.event(Event::Key(Key::Tab));
    ui.event(Event::Key(Key::Tab));
    ui.event(Event::Key(Key::Enter));
    assert_eq!(*ui.state(), 1);
    ui.event(Event::Key(Key::Tab));
    ui.event(Event::Key(Key::Space));
    assert_eq!(*ui.state(), 0);
    ui.event(Event::Key(Key::BackTab));
    ui.draw(400, 300, 1.0);
    let focused: Vec<_> = ui.semantics().iter().filter(|s| s.focused).collect();
    assert_eq!(focused.len(), 1);
    assert_eq!(focused[0].name, "Sumar");
}

#[test]
fn semantics_scale_and_direction() {
    let ui = counter(Direction::LeftToRight);
    let roles: Vec<Role> = ui.semantics().iter().map(|s| s.role).collect();
    assert_eq!(roles, [Role::Label, Role::Button, Role::Button]);
    assert_eq!(ui.semantics()[1].lang.as_deref(), Some("es"));
    assert!(center(&ui, "Restar").0 < center(&ui, "Sumar").0);
    let mirrored = counter(Direction::RightToLeft);
    assert!(center(&mirrored, "Restar").0 > center(&mirrored, "Sumar").0);

    let mut large = counter(Direction::LeftToRight);
    large.draw(800, 600, 2.0);
    let width = |ui: &Counter| ui.semantics()[1].area.width;
    assert!((width(&large) / width(&ui) - 2.0).abs() < 0.05);
    // A window with no room still draws.
    large.draw(1, 1, 1.0);
}

#[test]
fn a_long_text_does_not_break_the_words_of_a_button() {
    let mut ui = Ui::new(
        0_i64,
        |_: &i64| row([button("Guardar", 1), text("/una/ruta/muy/larga".repeat(20))]),
        |_: &mut i64, _| {},
    );
    ui.draw(2000, 400, 1.0);
    let alone = ui.semantics()[0].area;
    ui.draw(400, 400, 1.0);
    let squeezed = ui.semantics()[0].area;
    assert!(
        (squeezed.width - alone.width).abs() < 1.5,
        "{squeezed:?} {alone:?}"
    );
    let path = ui.semantics()[1].area;
    assert!(path.x + path.width <= 400.5, "{path:?}");
}
