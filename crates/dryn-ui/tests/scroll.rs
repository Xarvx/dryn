// SPDX-License-Identifier: Zlib

//! Scrolls and stacks driven by events, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, Key, Move};
use dryn_render::{DrawList, Item};
use dryn_ui::{
    Color, Element, Ui, button, column, row, scroll, stack, text, text_area, text_field,
};

type App =
    Ui<Vec<String>, String, fn(&Vec<String>) -> Element<String>, fn(&mut Vec<String>, String)>;

fn app(view: fn(&Vec<String>) -> Element<String>) -> App {
    let mut ui: App = Ui::new(Vec::new(), view, Vec::push);
    ui.draw(300, 200, 1.0);
    ui
}

fn rows(from: usize, to: usize) -> impl Iterator<Item = Element<String>> {
    (from..to).map(|i| button(i.to_string(), i.to_string()))
}

/// Twenty buttons that do not fit under a title.
fn list(_: &Vec<String>) -> Element<String> {
    column([text("Title"), scroll(rows(0, 20)).gap(4.0)])
}

fn top(ui: &App, name: &str) -> f32 {
    let mut all = ui.semantics().iter();
    all.find(|s| s.name == name).unwrap().area.y
}

fn click(ui: &mut App, x: f32, y: f32) {
    ui.event(Event::PointerMoved { x, y });
    ui.event(Event::PointerPressed);
    ui.event(Event::PointerReleased);
}

fn draw(ui: &mut App) -> DrawList {
    ui.draw(300, 200, 1.0)
}

#[test]
fn the_wheel_moves_what_does_not_fit() {
    let mut ui = app(list);
    let start = top(&ui, "0");
    // Outside, nothing moves.
    ui.event(Event::PointerMoved { x: 50.0, y: 5.0 });
    assert!(!ui.event(Event::Scroll(30.0)));
    ui.event(Event::PointerMoved { x: 50.0, y: 100.0 });
    assert!(!ui.event(Event::Scroll(-30.0)));
    assert!(ui.event(Event::Scroll(30.0)));
    draw(&mut ui);
    assert_eq!(top(&ui, "0"), start - 30.0);
    assert_eq!(top(&ui, "Title"), 0.0);
    // The last one ends where the window does.
    ui.event(Event::Scroll(99_999.0));
    draw(&mut ui);
    let last = ui.semantics().last().unwrap().area;
    assert!((last.y + last.height - 200.0).abs() <= 1.0, "{last:?}");
    assert!(!ui.event(Event::Scroll(30.0)));
}

#[test]
fn the_widgets_are_described_again_only_after_a_change() {
    let times = std::cell::Cell::new(0);
    let mut ui = Ui::new(
        0,
        |_: &i32| {
            times.set(times.get() + 1);
            scroll((0..20).map(|i| button(i.to_string(), i)))
        },
        |state: &mut i32, new| *state = new,
    );
    ui.draw(300, 200, 1.0);
    ui.event(Event::PointerMoved { x: 50.0, y: 100.0 });
    ui.event(Event::Scroll(30.0));
    ui.draw(300, 200, 1.0);
    assert_eq!(times.get(), 1);
    ui.draw(300, 100, 1.0);
    assert_eq!(times.get(), 2);
    ui.event(Event::Key(Key::Tab));
    ui.event(Event::Key(Key::Enter));
    ui.draw(300, 100, 1.0);
    assert_eq!(times.get(), 3);
    *ui.state_mut() = 5;
    ui.draw(300, 100, 1.0);
    assert_eq!(times.get(), 4);
}

#[test]
fn what_is_hidden_cannot_be_pressed_or_drawn() {
    let mut ui = app(list);
    ui.event(Event::PointerMoved { x: 50.0, y: 100.0 });
    ui.event(Event::Scroll(20.0));
    let frame = draw(&mut ui);
    // "0" is now partly behind the title.
    assert!(top(&ui, "0") < 10.0);
    click(&mut ui, 50.0, 10.0);
    assert_eq!(*ui.state(), [""; 0]);
    click(&mut ui, 50.0, 30.0);
    assert_eq!(*ui.state(), ["0"]);
    let glyphs = |list: &DrawList| {
        let all = list.items.iter();
        all.filter(|i| matches!(i, Item::Glyph(_))).count()
    };
    assert!(glyphs(&frame) < 15, "{}", glyphs(&frame));
    let mut clips = frame.items.iter().rev();
    let last = clips.find_map(|i| match i {
        Item::Clip(clip) => Some(*clip),
        _ => None,
    });
    assert_eq!(last, Some(None));
}

#[test]
fn the_keyboard_brings_what_it_reaches() {
    let mut ui = app(list);
    let shown = |ui: &App| {
        let area = ui.semantics().iter().find(|s| s.focused).unwrap().area;
        area.y >= 20.0 && area.y + area.height <= 200.0
    };
    for _ in 0..15 {
        ui.event(Event::Key(Key::Tab));
        draw(&mut ui);
        assert!(shown(&ui));
    }
    for _ in 0..14 {
        ui.event(Event::Key(Key::BackTab));
        draw(&mut ui);
        assert!(shown(&ui));
    }
    // The keys of the cursor move the content, away from the focus.
    let go = |ui: &mut App, to| ui.event(Event::Caret { to, select: false });
    assert!(go(&mut ui, Move::End));
    draw(&mut ui);
    assert!(top(&ui, "19") < 200.0 && top(&ui, "0") < 0.0);
    assert!(!go(&mut ui, Move::Down));
    assert!(go(&mut ui, Move::PageUp));
    assert!(go(&mut ui, Move::Start));
    draw(&mut ui);
    assert!(top(&ui, "0") > 20.0);
}

#[test]
fn an_inner_scroll_goes_first() {
    let mut ui = app(|_| {
        let inner = scroll(rows(0, 5)).layout(|s| s.height = Some(100.0));
        let words = "a\n".repeat(20);
        let area = text_area(words, str::to_owned);
        scroll([inner, area].into_iter().chain(rows(5, 10)))
    });
    ui.event(Event::PointerMoved { x: 50.0, y: 50.0 });
    ui.event(Event::Scroll(500.0));
    draw(&mut ui);
    let (inside, outside) = (top(&ui, "0"), top(&ui, "5"));
    assert!(inside < 0.0);
    ui.event(Event::Scroll(40.0));
    draw(&mut ui);
    assert_eq!(top(&ui, "0"), inside - 40.0);
    assert_eq!(top(&ui, "5"), outside - 40.0);
    // The same with a text, which is now under the pointer.
    ui.event(Event::PointerMoved { x: 50.0, y: 90.0 });
    assert!(ui.event(Event::Scroll(9_999.0)));
    draw(&mut ui);
    assert_eq!(top(&ui, "5"), outside - 40.0);
    assert!(ui.event(Event::Scroll(10.0)));
    draw(&mut ui);
    assert_eq!(top(&ui, "5"), outside - 50.0);
}

#[test]
fn writing_shows_the_field() {
    let mut ui = app(|_| {
        let field = text_field("", str::to_owned);
        scroll([field].into_iter().chain(rows(0, 10)))
    });
    ui.event(Event::Key(Key::Tab));
    ui.event(Event::PointerMoved { x: 50.0, y: 100.0 });
    ui.event(Event::Scroll(200.0));
    draw(&mut ui);
    assert!(top(&ui, "0") < 0.0);
    ui.event(Event::Text("a".to_owned()));
    draw(&mut ui);
    assert!(top(&ui, "0") > 0.0);
}

#[test]
fn the_last_of_a_stack_is_on_top() {
    let mut ui = app(|_| {
        let white = Color::rgb(255, 255, 255);
        let cover = column([button("Above", "above".to_owned())])
            .background(white, 0.0)
            .layout(|s| s.height = Some(100.0));
        let full = button("Below", "below".to_owned()).layout(|s| s.fill = true);
        stack([full, cover])
    });
    click(&mut ui, 50.0, 10.0);
    click(&mut ui, 50.0, 80.0);
    click(&mut ui, 50.0, 150.0);
    assert_eq!(*ui.state(), ["above", "below"]);
}

#[test]
fn a_field_in_a_scroll_keeps_the_rest_hidden() {
    let mut ui = app(|_| {
        let field = text_field("value", str::to_owned);
        column([
            text("Title"),
            row([scroll([field].into_iter().chain(rows(0, 9)))]),
        ])
    });
    let list = draw(&mut ui);
    let mut clip = None;
    for item in &list.items {
        match item {
            Item::Clip(next) => clip = *next,
            // Buttons are drawn inside the scroll, after the field.
            Item::Rect(r) if r.y > 180.0 => assert!(clip.is_some(), "{r:?}"),
            _ => {}
        }
    }
}
