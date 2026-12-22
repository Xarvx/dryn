// SPDX-License-Identifier: Zlib

//! What the widgets look like, drawn on the CPU and compared with the pictures in `images`.
//!
//! After changing their looks on purpose, run `cargo test -p dryn-ui --test images` with
//! `DRYN_UPDATE_IMAGES=1` to write the pictures again, and look at them before the commit.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::Path;

use dryn_core::{Event, Key, Move};
use dryn_render::cpu;
use dryn_ui::{
    Align, Color, Direction, Element, Ui, button, column, row, scroll, stack, text, text_area,
    text_field,
};

type App = Ui<(), (), fn(&()) -> Element<()>, fn(&mut (), ())>;

const SIZE: (u32, u32) = (320, 200);
/// Rounding can change a little between processors. Nobody sees this.
const TOLERANCE: u8 = 4;

fn app(view: fn(&()) -> Element<()>) -> App {
    Ui::new((), view, |(), ()| {})
}

fn field(words: &str) -> Element<()> {
    text_field(words, |_| ())
}

fn save(path: &Path, (width, height): (u32, u32), pixels: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = BufWriter::new(File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
}

fn load(path: &Path) -> ((u32, u32), Vec<u8>) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    ((info.width, info.height), pixels)
}

/// Draws the app after some events and compares it with the picture `name`.
fn check(name: &str, app: &mut App, scale: u16, events: impl IntoIterator<Item = Event>) {
    let size = (SIZE.0 * u32::from(scale), SIZE.1 * u32::from(scale));
    app.draw(size.0, size.1, f32::from(scale));
    for event in events {
        app.event(event);
    }
    let list = app.draw(size.0, size.1, f32::from(scale));
    let pixels = cpu::render(&list, size.0, size.1).unwrap();

    let file = format!("{name}.png");
    let wanted = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/images");
    let wanted = wanted.join(&file);
    if std::env::var_os("DRYN_UPDATE_IMAGES").is_some() {
        save(&wanted, size, &pixels);
        return;
    }
    let (wanted_size, wanted_pixels) = load(&wanted);
    let different = |(a, b): (&u8, &u8)| a.abs_diff(*b) > TOLERANCE;
    let count = pixels.iter().zip(&wanted_pixels).filter(|p| different(*p));
    let count = count.count();
    if wanted_size != size || count > 0 {
        let actual = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&file);
        save(&actual, size, &pixels);
        panic!(
            "`{name}` looks different: {count} values. Compare {} with {}",
            actual.display(),
            wanted.display()
        );
    }
}

fn at(x: f32, y: f32) -> Event {
    Event::PointerMoved { x, y }
}

fn buttons() -> Element<()> {
    column([
        text("Contador ñ 123").size(28.0),
        row([button("Uno", ()), button("Dos", ()), button("Tres", ())]).gap(12.0),
    ])
    .gap(16.0)
    .centered()
}

#[test]
fn buttons_at_rest_and_in_use() {
    check("buttons", &mut app(|()| buttons()), 1, []);
    // The first one has the keyboard and the last one is under the pointer.
    let events = [Event::Key(Key::Tab), at(230.0, 125.0)];
    check("buttons-in-use", &mut app(|()| buttons()), 1, events);
}

#[test]
fn twice_the_scale() {
    check("buttons-twice", &mut app(|()| buttons()), 2, []);
}

#[test]
fn right_to_left() {
    let app = app(|()| {
        column([
            row([button("Primero", ()), button("Segundo", ())]).gap(8.0),
            text("Texto"),
            field("campo"),
        ])
        .gap(8.0)
        .padding(16.0)
    });
    let mut app = app.direction(Direction::RightToLeft);
    check("right-to-left", &mut app, 1, []);
}

fn fields() -> Element<()> {
    column([
        field("Texto seleccionado"),
        field("").placeholder("Escribe aquí"),
        field("Un texto tan largo que no cabe entero en su campo"),
    ])
    .gap(12.0)
    .padding(16.0)
}

#[test]
fn fields_of_one_line() {
    let select = Event::Caret {
        to: Move::WordLeft,
        select: true,
    };
    let end = Event::Caret {
        to: Move::End,
        select: false,
    };
    let events = [Event::Key(Key::Tab), end.clone(), select];
    check("fields", &mut app(|()| fields()), 1, events);
    // The last one, moved to its end.
    let events = [Event::Key(Key::BackTab), end];
    check("fields-long", &mut app(|()| fields()), 1, events);
    let compose = Event::Compose {
        text: "componiendo".to_owned(),
        part: Some((0, 4)),
    };
    let events = [Event::Key(Key::Tab), Event::Key(Key::Tab), compose];
    check("fields-composing", &mut app(|()| fields()), 1, events);
}

#[test]
fn a_text_area_that_has_moved() {
    let mut app = app(|()| {
        let words =
            "Una línea larga que se parte porque no cabe\n\ndos\ntres\ncuatro\ncinco\nseis\n";
        let area = text_area(words, |_| ()).layout(|s| s.fill = true);
        column([text("Nota"), area]).gap(8.0).padding(16.0)
    });
    check(
        "text-area",
        &mut app,
        1,
        [at(50.0, 100.0), Event::Scroll(30.0)],
    );
}

#[test]
fn a_scroll_hides_what_does_not_fit() {
    let mut app = app(|()| {
        let card = |i: i32| {
            column([text(format!("Tarea {i}"))])
                .padding(12.0)
                .background(Color::rgb(255, 255, 255), 8.0)
        };
        let end = [field("campo"), button("Fin", ())];
        let list = scroll((1..6).map(card).chain(end)).gap(8.0);
        column([text("Lista"), list]).gap(8.0).padding(16.0)
    });
    check(
        "scroll",
        &mut app,
        1,
        [at(50.0, 100.0), Event::Scroll(30.0)],
    );
    // The focus brings the end, with the ring whole.
    check("scroll-focus", &mut app, 1, [Event::Key(Key::BackTab)]);
}

#[test]
fn a_stack_draws_in_order() {
    let mut app = app(|()| {
        let back = column([]).background(Color::rgb(191, 215, 254), 24.0);
        let back = back.layout(|s| s.fill = true);
        let front = column([text("Encima").color(Color::rgb(255, 255, 255))]).padding(16.0);
        let front = front.background(Color::rgb(17, 24, 39), 8.0);
        let label = text("Detrás").size(60.0).color(Color::rgb(37, 99, 235));
        stack([back, label, front]).padding(16.0).layout(|s| {
            s.align = Align::Center;
            s.justify = Align::Center;
        })
    });
    check("stack", &mut app, 1, []);
}
