// SPDX-License-Identifier: Zlib

//! What screen readers get and ask for, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, FieldText, Request};
use dryn_ui::{Element, Role, Ui, button, column, scroll, text, text_area, text_field};

type App = Ui<[String; 2], (usize, String), View, Update>;
type View = fn(&[String; 2]) -> Element<(usize, String)>;
type Update = fn(&mut [String; 2], (usize, String));

fn view([line, note]: &[String; 2]) -> Element<(usize, String)> {
    let rows = (0..20).map(|i| button(format!("Row {i}"), (0, i.to_string())));
    column([
        text("Title"),
        text_field(line.as_str(), |new| (0, new.to_owned())).label("Line"),
        text_area(note.as_str(), |new| (1, new.to_owned())).label("Note"),
        scroll(rows),
    ])
}

fn app(line: &str, note: &str) -> App {
    let mut ui: App = Ui::new(
        [line.to_owned(), note.to_owned()],
        view as View,
        (|state, (i, new)| state[i] = new) as Update,
    );
    ui.draw(200, 300, 1.0);
    ui
}

fn ask(ui: &mut App, role: Role, nth: usize, request: Request) -> bool {
    let changed = ui.event(Event::Request { role, nth, request });
    ui.draw(200, 300, 1.0);
    changed
}

/// The pieces of a field, which must be its whole text.
fn pieces<'a>(field: &'a FieldText, whole: &str) -> Vec<&'a str> {
    let all: Vec<&str> = field.pieces.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(all.concat(), whole);
    for piece in &field.pieces {
        let sum: usize = piece.letters.iter().map(|l| usize::from(l.len)).sum();
        assert_eq!(sum, piece.text.len());
        assert!(piece.letters.len() <= 255);
    }
    all
}

#[test]
fn the_text_of_the_fields_is_complete() {
    let long = "palabra ".repeat(60);
    let note = "uno dos\r\ne\u{301}l\n\nuna línea larga que se parte sola\n";
    let mut ui = app(&long, note);
    let all = ui.accessible();
    assert_eq!(all.texts.len(), 2);
    // A single row with more letters than a piece can have.
    let [first, second] = all.texts[0].pieces.as_slice() else {
        panic!("{:?}", pieces(&all.texts[0], &long));
    };
    assert!(!first.continues && second.continues);
    assert!(second.area.x >= first.area.x + first.area.width - 1.0);
    pieces(&all.texts[0], &long);

    let rows = pieces(&all.texts[1], note);
    assert_eq!(rows[..3], ["uno dos\r\n", "e\u{301}l\n", "\n"]);
    assert!(rows.len() > 5 && rows.last() == Some(&""));
    let first = &all.texts[1].pieces[0].letters;
    assert_eq!(first.len(), 8);
    let words: Vec<usize> = (0..8).filter(|i| first[*i].word).collect();
    assert_eq!(words, [0, 4]);
    assert_eq!(all.texts[1].pieces[1].letters[0].len, 3);

    // More marks than a byte can count.
    let marks = format!("a{}b", "\u{301}".repeat(200));
    let all = app(&marks, "").accessible();
    pieces(&all.texts[0], &marks);
    assert_eq!(pieces(&all.texts[1], ""), [""]);
}

#[test]
fn a_reader_can_press_focus_and_show() {
    let mut ui = app("", "");
    let find = |ui: &App, name: &str| {
        let mut all = ui.semantics().iter();
        all.find(|s| s.name == name).unwrap().clone()
    };
    let scroll = ui.semantics().iter().position(|s| s.role == Role::Scroll);
    assert!(scroll.is_some());
    assert_eq!(find(&ui, "Row 3").parent, scroll);
    assert_eq!(find(&ui, "Title").parent, None);
    let inside = |ui: &App, name: &str| {
        let area = find(ui, name).area;
        area.y >= 0.0 && area.y + area.height <= 300.0
    };
    assert!(!inside(&ui, "Row 19"));
    assert!(ask(&mut ui, Role::Button, 19, Request::Show));
    assert!(inside(&ui, "Row 19") && !find(&ui, "Row 19").focused);
    assert!(ask(&mut ui, Role::Button, 0, Request::Focus));
    assert!(inside(&ui, "Row 0") && find(&ui, "Row 0").focused);
    assert!(ask(&mut ui, Role::Button, 7, Request::Press));
    assert_eq!(ui.state()[0], "7");
    // What does not exist, or cannot do it.
    assert!(!ask(&mut ui, Role::Button, 20, Request::Press));
    assert!(!ask(&mut ui, Role::Label, 0, Request::Press));
}

#[test]
fn a_reader_can_edit() {
    let mut ui = app("one", "dos tres");
    let select = Request::Select {
        anchor: 8,
        caret: 4,
    };
    assert!(ask(&mut ui, Role::TextArea, 0, select));
    assert_eq!(ui.accessible().texts[1].selection, Some((8, 4)));
    assert_eq!(ui.accessible().texts[0].selection, None);
    ask(
        &mut ui,
        Role::TextArea,
        0,
        Request::Insert("más".to_owned()),
    );
    assert_eq!(ui.state()[1], "dos más");
    ask(
        &mut ui,
        Role::TextField,
        0,
        Request::SetText("new".to_owned()),
    );
    assert_eq!(ui.state()[0], "new");
    ask(&mut ui, Role::TextField, 0, Request::SetText(String::new()));
    assert_eq!(ui.state()[0], "");
    assert_eq!(ui.accessible().texts[0].selection, Some((0, 0)));
}
