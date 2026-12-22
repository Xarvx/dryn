// SPDX-License-Identifier: Zlib

//! A text field driven by events, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, Key, Move};
use dryn_render::{Item, cpu};
use dryn_ui::{Direction, Element, Role, Semantic, Ui, button, column, text_field};

#[derive(Clone)]
enum Message {
    Name(String),
    Clear,
}

// `Ui` passes the state by reference, whatever its type.
#[allow(clippy::ptr_arg)]
/// The first field keeps no digits. A button appears before it.
fn view(name: &String) -> Element<Message> {
    let clear = (!name.is_empty()).then(|| button("Borrar", Message::Clear));
    let field = |value: &str| {
        text_field(value, |v| Message::Name(v.to_owned()))
            .label("Nombre")
            .placeholder("Escribe")
    };
    column(clear.into_iter().chain([field(name), field("fijo")]))
}

fn update(name: &mut String, message: Message) {
    match message {
        Message::Name(new) if new.chars().any(|c| c.is_ascii_digit()) => {}
        Message::Name(new) => *name = new,
        Message::Clear => name.clear(),
    }
}

type Form = Ui<String, Message, fn(&String) -> Element<Message>, fn(&mut String, Message)>;

fn form(name: &str, direction: Direction) -> Form {
    let mut ui: Form = Ui::new(
        name.to_owned(),
        view as fn(&String) -> _,
        update as fn(&mut String, _),
    );
    ui = ui.direction(direction);
    ui.draw(300, 200, 1.0);
    ui
}

fn field(ui: &Form) -> &Semantic {
    let mut fields = ui.semantics().iter().filter(|s| s.role == Role::TextField);
    fields.next().unwrap()
}

fn press(ui: &mut Form, x: f32) {
    let y = field(ui).area.y + 10.0;
    ui.event(Event::PointerMoved { x, y });
    assert!(ui.event(Event::PointerPressed));
}

fn kind(ui: &mut Form, letters: &str) {
    for letter in letters.chars() {
        ui.event(Event::Text(letter.to_string()));
    }
}

#[test]
fn types_without_waiting_for_a_frame() {
    let mut ui = form("", Direction::LeftToRight);
    // Without the keyboard on it, nothing happens.
    assert!(!ui.event(Event::Text("x".into())) && ui.caret().is_none());
    press(&mut ui, 50.0);
    ui.event(Event::PointerReleased);
    // The button that appears before the field does not take the keyboard.
    kind(&mut ui, "Añ");
    ui.event(Event::Key(Key::Space));
    kind(&mut ui, "b9o");
    assert_eq!(ui.state(), "Añ bo");
    ui.event(Event::Caret {
        to: Move::WordLeft,
        select: true,
    });
    ui.event(Event::Erase(Move::Left));
    assert_eq!(ui.state(), "Añ ");
    ui.event(Event::Undo);
    assert_eq!(ui.state(), "Añ bo");
    assert!(!ui.event(Event::Key(Key::Enter)));
    ui.draw(300, 200, 1.0);
    assert!(field(&ui).focused && ui.caret().is_some());
    assert_eq!(field(&ui).value.as_deref(), Some("Añ bo"));
    // Pressing outside leaves the field.
    ui.event(Event::PointerMoved { x: 5.0, y: 199.0 });
    ui.event(Event::PointerPressed);
    ui.draw(300, 200, 1.0);
    assert!(!field(&ui).focused && ui.caret().is_none());
}

#[test]
fn a_field_shows_only_the_text_of_the_app() {
    let mut ui = form("", Direction::LeftToRight);
    ui.event(Event::Key(Key::BackTab));
    // The second field always shows the same text.
    ui.event(Event::Key(Key::Tab));
    ui.event(Event::Key(Key::BackTab));
    kind(&mut ui, "1");
    ui.draw(300, 200, 1.0);
    let values: Vec<_> = ui.semantics().iter().map(|s| s.value.clone()).collect();
    assert_eq!(values, [Some(String::new()), Some("fijo".into())]);
}

#[test]
fn selects_with_the_pointer_and_copies() {
    let mut ui = form("uno dos", Direction::LeftToRight);
    let area = field(&ui).area;
    press(&mut ui, area.x + 1.0);
    assert!(ui.event(Event::PointerMoved {
        x: area.x + area.width - 1.0,
        y: 199.0,
    }));
    ui.event(Event::PointerReleased);
    assert!(!ui.event(Event::Copy));
    assert_eq!(ui.take_copied().as_deref(), Some("uno dos"));
    assert_eq!(ui.take_copied(), None);
    ui.event(Event::Cut);
    assert_eq!(ui.take_copied().as_deref(), Some("uno dos"));
    assert_eq!(ui.state(), "");
    assert!(!ui.event(Event::Cut));
    ui.event(Event::Paste("a\nb".into()));
    assert_eq!(ui.state(), "a b");
}

#[test]
fn composes_before_it_is_final() {
    let mut ui = form("ab", Direction::LeftToRight);
    press(&mut ui, 299.0);
    ui.event(Event::Caret {
        to: Move::Left,
        select: true,
    });
    let compose = |text: &str, part| Event::Compose {
        text: text.to_owned(),
        part,
    };
    assert!(ui.event(compose("ni", Some((0, 2)))));
    ui.draw(300, 200, 1.0);
    // The app does not know yet.
    assert_eq!((ui.state().as_str(), ui.caret().is_some()), ("ab", true));
    ui.event(compose("", None));
    ui.event(Event::Text("ñ".into()));
    assert_eq!(ui.state(), "añ");
    // Positions the system gets wrong do not matter.
    ui.event(compose("é", Some((1, 900))));
    ui.draw(300, 200, 1.0);
}

#[test]
fn long_text_moves_and_stays_inside() {
    for direction in [Direction::LeftToRight, Direction::RightToLeft] {
        let mut ui = form(&"palabra ".repeat(20), direction);
        ui.event(Event::Key(Key::Tab));
        ui.event(Event::Key(Key::Tab));
        let mut check = |to: Move| {
            ui.event(Event::Caret { to, select: false });
            let list = ui.draw(300, 200, 1.0);
            let area = field(&ui).area;
            let caret = ui.caret().unwrap();
            assert!(
                caret.x >= area.x && caret.x <= area.x + area.width,
                "{caret:?}"
            );
            // Nothing dark outside the field, at the height of its text.
            let mut only = list.clone();
            only.items
                .retain(|i| matches!(i, Item::Glyph(_) | Item::Clip(_)));
            let image = cpu::render(&only, 300, 200).unwrap();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Inside the image.
            let y = (area.y + area.height / 2.0) as usize;
            for x in (0..12).chain(290..300) {
                assert_eq!(image[(y * 300 + x) * 4], 245, "{x}");
            }
            caret.x
        };
        let end = check(Move::End);
        assert!(check(Move::Start) < end);
    }
}

#[test]
fn right_to_left_apps_write_from_the_right() {
    let mut ui = form("", Direction::RightToLeft);
    press(&mut ui, 50.0);
    ui.draw(300, 200, 1.0);
    let area = field(&ui).area;
    assert!(ui.caret().unwrap().x > area.x + area.width / 2.0);
}

#[test]
fn an_empty_field_shows_its_placeholder() {
    let mut ui = form("", Direction::LeftToRight);
    let letters = |ui: &mut Form| {
        let list = ui.draw(300, 200, 1.0);
        let glyphs = list.items.iter().filter(|i| matches!(i, Item::Glyph(_)));
        // The other field says `fijo`, where `fi` is one glyph.
        glyphs.count() - 3
    };
    assert_eq!(letters(&mut ui), "Escribe".len());
    assert_eq!(field(&ui).name, "Nombre");
    assert_eq!(field(&ui).placeholder.as_deref(), Some("Escribe"));
    // It stays with the keyboard on the field, until there is something to show.
    press(&mut ui, 50.0);
    assert_eq!(letters(&mut ui), "Escribe".len());
    ui.event(Event::Compose {
        text: "ab".to_owned(),
        part: None,
    });
    assert_eq!(letters(&mut ui), 2);
    kind(&mut ui, "a");
    ui.event(Event::Text("b".to_owned()));
    // The button `Borrar` appears too.
    assert_eq!(letters(&mut ui), 2 + "Borrar".len());
}
