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
    let line = text.content("office\nñu", 20.0, None, false);
    assert!((line.height() - 28.0).abs() < 0.01 && line.rows() == 1);
    let xs: Vec<f32> = [0, 1, 2, 3, 4, 5, 6, 7, 9, 10]
        .map(|i| line.place(i).0)
        .to_vec();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
    assert!((line.place(10).0 - line.width()).abs() < 0.5);
    for i in [0, 3, 6, 7, 9, 10] {
        assert_eq!(line.hit(line.place(i).0 + 0.5, 3.0), i);
    }
    assert_eq!((line.hit(-50.0, -9.0), line.hit(5000.0, 900.0)), (0, 10));
    let spans = line.spans(1, 3, 0..1);
    assert_eq!(spans.len(), 1);
    assert!((spans[0].0 - xs[1]).abs() < 0.1 && (spans[0].1 - xs[3]).abs() < 0.1);
    let empty = text.content("", 20.0, None, false);
    assert_eq!((empty.place(0), empty.hit(9.0, 9.0)), ((0.0, 0.0), 0));
}

#[test]
fn right_to_left_text_starts_at_the_right() {
    let mut text = TextEngine::new();
    // The font shows boxes, but the order is the real one.
    let line = text.content("אבג", 20.0, None, false);
    let xs = [0, 2, 4, 6].map(|i| line.place(i).0);
    assert!(xs.windows(2).all(|w| w[0] > w[1]), "{xs:?}");
    assert_eq!(line.hit(0.0, 0.0), 6);
}

#[test]
fn breaks_rows_and_finds_places_in_them() {
    let mut text = TextEngine::new();
    let source = "uno dos tres\r\n\ncuatro\tcinco\n";
    let content = text.content(source, 20.0, Some(80.0), false);
    // `uno dos`, `tres`, an empty one, `cuatro`, `cinco` and the one after the last break.
    let rows: Vec<&str> = (0..content.rows())
        .map(|row| {
            let (start, end) = content.ends(row);
            &source[start..end]
        })
        .collect();
    assert_eq!(rows, ["uno dos", "tres", "", "cuatro", "cinco", ""]);
    for row in 0..content.rows() {
        let (start, end) = content.ends(row);
        for at in [start, end] {
            assert_eq!(content.row_of(at), row);
            let (x, y) = content.place(at);
            assert_eq!(content.hit(x, y + 1.0), at, "{row}");
        }
    }
    // Selecting everything shows the empty rows too, but not the last one.
    let tops: Vec<f32> = content
        .spans(0, source.len(), 0..content.rows())
        .iter()
        .map(|s| s.2 / content.line_height())
        .collect();
    assert_eq!(tops, [0.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(content.between(30.0, 60.0), 1..3);
    // A tab has no picture.
    assert_eq!(content.glyphs(3..5).count(), 11);

    // A word that does not fit is broken, and every place still belongs to one row.
    let long = text.content("mmmmmmmmmm", 20.0, Some(50.0), false);
    assert!(long.rows() > 2);
    for at in 0..=10 {
        let (x, y) = long.place(at);
        assert_eq!(long.hit(x, y + 1.0), at);
    }

    let mirrored = text.content("uno\n", 20.0, Some(80.0), true);
    let end = mirrored.place(3).0;
    assert!((end - 80.0).abs() < 1.0 && (mirrored.place(4).0 - 80.0).abs() < 1.0);
}

#[test]
fn edits_several_lines() {
    let mut e = Editor::multiline("a\r\nb");
    assert_eq!(e.caret(), 0);
    e.go(Move::LineEnd, false);
    // A line break of two bytes is one character.
    e.go(Move::Right, false);
    assert_eq!(e.caret(), 3);
    e.erase(Move::Left);
    assert_eq!(e.text(), "ab");
    e.insert("1\r\n2\t3");
    assert_eq!(e.text(), "a1\n2\t3b");
    e.go(Move::LineStart, true);
    assert_eq!(e.selected(), "2\t3");
    e.insert("x");
    e.insert("\n");
    e.insert("y");
    assert!(e.undo());
    assert_eq!((e.text(), e.selected()), ("a1\nxb", ""));
    assert!(e.undo());
    assert_eq!((e.text(), e.selected()), ("a1\n2\t3b", "2\t3"));
    assert!(e.undo() && e.undo() && !e.undo());
    assert_eq!(e.text(), "a\r\nb");
}
