// SPDX-License-Identifier: Zlib

//! DScript components driven by events, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, Key};
use dryn_dscript::{compile, parse, to_source};
use dryn_platform::App;
use dryn_runtime::ProgramApp;

fn start<'o>(src: &str, out: &'o mut Vec<u8>) -> ProgramApp<'o> {
    let program = compile(&parse(src).unwrap()).unwrap();
    let mut app = ProgramApp::start(program, Box::new(out)).unwrap();
    app.draw(600, 400, 1.0);
    app
}

fn names(app: &ProgramApp<'_>) -> Vec<String> {
    app.semantics().iter().map(|s| s.name.clone()).collect()
}

fn click(app: &mut ProgramApp<'_>, name: &str) {
    let area = app
        .semantics()
        .iter()
        .find(|s| s.name == name)
        .unwrap()
        .area;
    let (x, y) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
    app.event(Event::PointerMoved { x, y });
    app.event(Event::PointerPressed);
    app.event(Event::PointerReleased);
    app.draw(600, 400, 1.0);
}

/// The code of the error that stops the compiler.
fn code(src: &str) -> &'static str {
    match parse(src).and_then(|m| compile(&m)) {
        Ok(_) => "none",
        Err(e) => e.code,
    }
}

/// A component with these states and functions, and this view.
fn component(members: &str, view: &str) -> String {
    let indent = |text: &str, by: &str| {
        let lines: Vec<String> = text.lines().map(|l| format!("{by}{l}\n")).collect();
        lines.concat()
    };
    format!(
        "component C:\n{}    view:\n{}",
        indent(members, "    "),
        indent(view, "        ")
    )
}

#[test]
fn the_counter_example_counts() {
    let mut out = Vec::new();
    let mut app = start(include_str!("../../../examples/counter.ds"), &mut out);
    assert_eq!(names(&app), ["0 clics", "Restar", "Sumar"]);
    assert_eq!(app.semantics()[0].lang.as_deref(), Some("es"));
    click(&mut app, "Sumar");
    assert_eq!(names(&app), ["1 clic", "Restar", "Sumar", "Volver a cero"]);
    click(&mut app, "Sumar");
    click(&mut app, "Volver a cero");
    assert_eq!(names(&app)[0], "0 clics");
    // The keyboard reaches the same buttons.
    app.event(Event::Key(Key::Tab));
    app.event(Event::Key(Key::Enter));
    app.draw(600, 400, 1.0);
    assert_eq!(names(&app)[0], "-1 clics");
    assert_eq!(app.finish().unwrap().leaks, []);
}

#[test]
fn a_handler_keeps_the_variables_of_its_loop() {
    let src = "print(\"start\")
pub component Shop:
    state items = [\"pan\", \"sal\"]
    state sold: List[Text] = []

    fn sell(name: Text):
        sold.push(name)
        print(\"sold {name}\")

    view:
        Column:
            Text \"{sold.len()}\"
            for item in items:
                Button item:
                    on click: sell(item)
";
    let mut out = Vec::new();
    let mut app = start(src, &mut out);
    click(&mut app, "sal");
    click(&mut app, "pan");
    assert_eq!(names(&app), ["2", "pan", "sal"]);
    app.finish().unwrap();
    assert_eq!(out, b"start\nsold sal\nsold pan\n");
}

#[test]
fn an_error_stops_the_program() {
    let src = "pub component C:
    state n = 0
    view:
        Button \"{n}\":
            on click:
                n = 5
                n = 1 / (n - 5)
";
    let mut out = Vec::new();
    let mut app = start(src, &mut out);
    assert!(!app.finished());
    click(&mut app, "0");
    assert!(app.finished());
    // Nothing else runs, and the last good view stays.
    click(&mut app, "0");
    assert_eq!(names(&app), ["0"]);
    let error = app.finish().unwrap_err();
    assert_eq!((error.code, error.line), ("R0002", 7));
}

#[test]
fn objects_are_released_with_the_component() {
    let src = "ref type File:
    pub name = \"\"
    drop: print(\"closed {name}\")
pub component C:
    state open: List[File] = []
    view:
        Button \"add\":
            on click: open.push(File(name = \"a\"))
";
    let mut out = Vec::new();
    let mut app = start(src, &mut out);
    click(&mut app, "add");
    assert_eq!(app.finish().unwrap().leaks, []);
    assert_eq!(out, b"closed a\n");
}

#[test]
fn layout_properties_apply() {
    let src = "pub component C:
    view:
        Row gap = 10 padding = 2.5 align = start:
            Button \"a\" width = 100 height = 40
            Button \"b\" grow = 1
";
    let mut out = Vec::new();
    let app = start(src, &mut out);
    let area = |i: usize| app.semantics()[i].area;
    assert!((area(0).width - 100.0).abs() < 1.0 && (area(0).height - 40.0).abs() < 1.0);
    assert!((area(1).x - area(0).x - 110.0).abs() < 1.0);
    assert!(area(1).x + area(1).width > 595.0);
}

#[test]
fn a_view_cannot_change_the_state() {
    let direct = "state n = 0\nfn up() -> Text:\n    n += 1\n    return \"\"\n";
    assert_eq!(code(&component(direct, "Text up()")), "E0406");
    let through = format!("{direct}fn label() -> Text: return up()\n");
    assert_eq!(code(&component(&through, "Text label()")), "E0406");
    let reads = "state n = 0\nfn label() -> Text:\n    var m = n\n    m += 1\n    return \"{m}\"\n";
    assert_eq!(code(&component(reads, "Text label()")), "none");
    let click = "Button \"a\":\n    on click: up()";
    assert_eq!(code(&component(direct, click)), "none");
}

#[test]
fn mistakes_have_codes() {
    for (view, expected) in [
        ("Text \"a\"\nText \"b\"", "E0404"),
        ("for i in 0..3:\n    Text \"a\"", "E0404"),
        ("Txt \"a\"", "E0401"),
        ("Text", "E0401"),
        ("Text 5", "E0203"),
        ("Column \"a\"", "E0401"),
        ("Text \"a\" gap = 3", "E0401"),
        ("Text \"a\" width = \"b\"", "E0203"),
        ("Text \"a\" width = 1 width = 2", "E0201"),
        ("Column align = left", "E0401"),
        ("Text \"a\":\n    Text \"b\"", "E0401"),
        ("Column:\n    on click: print(1)", "E0402"),
        ("Button \"a\":\n    on press: print(1)", "E0402"),
        ("Button \"a\":\n    on click v: print(1)", "E0402"),
        ("Button \"a\":\n    on click: n = \"b\"", "E0203"),
        ("Button \"a\":\n    on click: self.n = 1", "E0230"),
        ("Button t\"a\"", "E0200"),
        ("Slider", "E0200"),
        ("Text \"a\" width = fill", "E0200"),
        ("C", "E0200"),
        ("let a = 1", "E0101"),
    ] {
        assert_eq!(code(&component("state n = 0", view)), expected, "{view}");
    }
    assert_eq!(code("component C:\n    state n = 0\n"), "E0403");
    assert_eq!(
        code("component C:\n    view on android:\n        Text \"a\"\n"),
        "E0102"
    );
    assert_eq!(code("component C:\n    pub prop n = 0\n"), "E0102");
    assert_eq!(code(&component("state n", "Text \"\"")), "E0105");
    assert_eq!(
        code(&component("state n = 0\nfn n(): print(1)", "Text \"\"")),
        "E0201"
    );
    assert_eq!(
        code(&component("fn f(self): print(1)", "Text \"\"")),
        "E0230"
    );
    let one = "pub component A:\n    view: Text \"a\"\n";
    assert_eq!(code(&format!("{one}{}", one.replace('A', "B"))), "E0405");
    assert_eq!(code(&format!("{one}let x = A()\n")), "E0221");
    assert_eq!(code(&format!("{one}fn f(a: A): print(1)\n")), "E0204");
}

#[test]
fn printing_a_component_keeps_its_tree() {
    let src = "pub component C:
    # a state
    pub state n: Int = 0  # why
    fn f(): n += 1
    view:  # what
        if n > 0:
            Column gap = n + 1 align = center:
                Text \"{n}\" lang = \"es\"  # shown
                for i in 0..n:
                    Button \"{i}\" padding = 2:  # button
                        # bye
                        on click: f()
        else:
            Text \"\"
";
    let printed = to_source(&parse(src).unwrap());
    assert_eq!(to_source(&parse(&printed).unwrap()), printed);
    for kept in [
        "pub state n: Int = 0  # why",
        "align = center:",
        "on click:",
        "# bye",
    ] {
        assert!(printed.contains(kept), "{printed}");
    }
}
