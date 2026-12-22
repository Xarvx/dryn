// SPDX-License-Identifier: Zlib

//! Editing a line of text and finding where its cursor goes.

use dryn_core::Move;
use dryn_text::{Editor, TextEngine};

#[test]
fn moves_by_characters_and_words() {
    // An accent as a separate character and a family emoji of several.
    let mut e = Editor::new("e\u{301}l 👨\u{200d}👩\u{200d}👧, sol");
    assert!(!e.go(Move::Right, false));
    e.go(Move::WordLeft, false);
    assert_eq!(&e.text()[e.caret()..], "sol");
    e.go(Move::Start, false);
    e.go(Move::Right, false);
    assert_eq!(e.caret(), 3);
    e.go(Move::WordRight, false);
    assert_eq!(&e.text()[e.caret()..], "sol");
    for _ in 0..3 {
        e.erase(Move::Left);
    }
    assert_eq!(e.text(), "e\u{301}l sol");
    e.place(1, false);
    // A place inside a character is not a place.
    assert_eq!(e.caret(), 0);
    e.erase(Move::Right);
    assert_eq!(e.text(), "l sol");
}

#[test]
fn selects_and_replaces() {
    let mut e = Editor::new("uno dos tres");
    e.place(4, false);
    e.go(Move::WordRight, true);
    assert_eq!(e.selected(), "dos ");
    assert!(e.insert("2\r\n"));
    assert_eq!((e.text(), e.caret()), ("uno 2 tres", 6));
    e.go(Move::Start, true);
    assert_eq!(e.selected(), "uno 2 ");
    // The arrow leaves the selection at its end.
    e.go(Move::Right, false);
    assert_eq!((e.caret(), e.selected()), (6, ""));
    assert!(e.select_all());
    assert!(!e.select_all());
    assert!(e.erase(Move::Left));
    assert_eq!(e.text(), "");
    assert!(!e.erase(Move::Left) && !e.erase(Move::WordRight) && !e.insert("\u{7}"));
}

#[test]
fn undoes_word_by_word() {
    let mut e = Editor::new("");
    for letter in "hola tú".chars() {
        e.insert(&letter.to_string());
    }
    e.insert("pegado");
    let mut seen = Vec::new();
    while e.undo() {
        seen.push(e.text().to_owned());
    }
    assert_eq!(seen, ["hola tú", "hola", ""]);
    assert!(e.redo() && e.redo());
    assert_eq!(e.text(), "hola tú");
    e.insert("!");
    assert!(!e.redo());
}

#[test]
fn follows_the_text_of_the_app() {
    let mut e = Editor::new("ab");
    e.place(1, false);
    e.insert("ñ");
    e.sync("AÑB");
    assert_eq!((e.text(), e.caret()), ("AÑB", 3));
    assert!(!e.undo());
    e.sync("Ñ");
    assert_eq!(e.caret(), 2);
    e.sync("");
    assert_eq!(e.caret(), 0);
}

#[test]
fn finds_places_in_a_line() {
    let mut text = TextEngine::new();
    let line = text.line("office\nñu", 20.0);
    assert!((line.layout.height - 28.0).abs() < 0.01);
    let xs: Vec<f32> = [0, 1, 2, 3, 4, 5, 6, 7, 9, 10].map(|i| line.x(i)).to_vec();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    assert!((line.x(10) - line.layout.width).abs() < 0.5);
    for i in [0, 3, 6, 7, 9, 10] {
        assert_eq!(line.hit(line.x(i) + 0.5), i);
    }
    assert_eq!((line.hit(-50.0), line.hit(5000.0)), (0, 10));
    let spans = line.spans(1, 3);
    assert_eq!(spans.len(), 1);
    assert!((spans[0].0 - xs[1]).abs() < 0.1 && (spans[0].1 - xs[3]).abs() < 0.1);
    let empty = text.line("", 20.0);
    assert_eq!((empty.x(0), empty.hit(9.0)), (0.0, 0));
}

#[test]
fn right_to_left_text_starts_at_the_right() {
    let mut text = TextEngine::new();
    // The font shows boxes, but the order is the real one.
    let line = text.line("אבג", 20.0);
    assert!(line.x(0) > line.x(2) && line.x(2) > line.x(4) && line.x(4) > line.x(6));
    assert_eq!(line.hit(0.0), 6);
}
