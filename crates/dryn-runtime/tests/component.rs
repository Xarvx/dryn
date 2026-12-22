// SPDX-License-Identifier: Zlib

//! DScript components driven by events, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_core::{Event, Key, Move};
use dryn_dscript::{compile, compile_program, parse, to_source};
use dryn_platform::{Answer, App, Job};
use dryn_runtime::ProgramApp;
use dryn_vm::Program;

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
        ("C n = 1", "E0216"),
        ("let a = 1", "E0101"),
    ] {
        assert_eq!(code(&component("state n = 0", view)), expected, "{view}");
    }
    assert_eq!(code("component C:\n    state n = 0\n"), "E0403");
    assert_eq!(
        code("component C:\n    view on android:\n        Text \"a\"\n"),
        "E0102"
    );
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
    pub event gone  # told
    pub prop title: Text
    prop size = 2 # big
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
            cards.Card title = title:
                on gone: emit gone
";
    let printed = to_source(&parse(src).unwrap());
    assert_eq!(to_source(&parse(&printed).unwrap()), printed);
    for kept in [
        "pub state n: Int = 0  # why",
        "align = center:",
        "on click:",
        "# bye",
        "pub prop title: Text",
        "prop size = 2  # big",
        "cards.Card title = title:",
        "on gone:",
        "emit gone",
        "pub event gone  # told",
    ] {
        assert!(printed.contains(kept), "{printed}");
    }
}

/// Two files: `cards` and an entry that uses it.
fn program(cards: &str, main: &str, app: Option<&str>) -> Result<Program, &'static str> {
    let main = parse(main).map_err(|e| e.code)?;
    compile_program("main", main, app, |_| Ok(cards.to_owned()))
        .map(|compiled| compiled.program)
        .map_err(|e| e.diagnostic.code)
}

fn open(program: Program, out: &mut Vec<u8>) -> ProgramApp<'_> {
    let mut app = ProgramApp::start(program, Box::new(out)).unwrap();
    app.draw(600, 400, 1.0);
    app
}

#[test]
fn every_counter_keeps_its_own_count() {
    let tally = include_str!("../../../examples/counters/src/tally.ds");
    let main = include_str!("../../../examples/counters/src/main.ds");
    let mut out = Vec::new();
    let mut app = open(program(tally, main, Some("Board")).unwrap(), &mut out);
    let titles = |app: &ProgramApp<'_>| {
        let all = names(app).into_iter();
        all.filter(|n| n.contains(':')).collect::<Vec<_>>()
    };
    assert_eq!(titles(&app), ["Manzanas: 0", "Peras: 0", "Total: 0"]);
    // The first `+` is the one of the first counter.
    click(&mut app, "+");
    click(&mut app, "+");
    assert_eq!(titles(&app), ["Manzanas: 2", "Peras: 0", "Total: 2"]);
    // A new prop reaches the counters without losing their count.
    click(&mut app, "De 1 en 1");
    click(&mut app, "+");
    click(&mut app, "Añadir");
    assert_eq!(
        titles(&app),
        ["Manzanas: 12", "Peras: 0", "Cesta 3: 0", "Total: 12"]
    );
    assert_eq!(app.finish().unwrap().leaks, []);
}

#[test]
fn a_hidden_component_is_released_and_starts_again() {
    let src = "ref type File:
    pub name = \"\"
    drop: print(\"closed {name}\")
component Child:
    pub prop name: Text
    state open: List[File] = []
    view:
        Button \"{name} {open.len()}\":
            on click: open.push(File(name = name))
pub component C:
    state shown = true
    view:
        Column:
            Button \"toggle\":
                on click: shown = not shown
            if shown: Child name = \"a\"
";
    let mut out = Vec::new();
    let mut app = start(src, &mut out);
    click(&mut app, "a 0");
    assert_eq!(names(&app), ["toggle", "a 1"]);
    click(&mut app, "toggle");
    click(&mut app, "toggle");
    assert_eq!(names(&app), ["toggle", "a 0"]);
    assert_eq!(app.finish().unwrap().leaks, []);
    assert_eq!(out, b"closed a\n");
}

#[test]
fn a_component_may_show_itself_up_to_a_limit() {
    let src = |test: &str| {
        format!(
            "component Tree:
    pub prop depth: Int
    view:
        Column:
            Text \"{{depth}}\"
            if {test}: Tree depth = depth - 1
pub component C:
    view: Tree depth = 120
"
        )
    };
    let (good, endless) = (src("depth > 0"), src("true"));
    // What the main thread of a window has.
    let worker = std::thread::Builder::new().stack_size(8 * 1024 * 1024);
    let run = move || {
        let mut out = Vec::new();
        let shown = names(&start(&good, &mut out)).len();
        let program = compile(&parse(&endless).unwrap()).unwrap();
        let error = ProgramApp::start(program, Box::new(std::io::sink())).err();
        (shown, error.unwrap().code)
    };
    assert_eq!(worker.spawn(run).unwrap().join().unwrap(), (121, "R0007"));
}

#[test]
fn mistakes_with_props_and_the_app_have_codes() {
    let cards = "component Hidden:
    view: Text \"\"
pub component Card:
    pub prop title: Text
    prop inner = 1
    state n = 0
    view: Text \"{title} {inner + n}\"
";
    let using = |import: &str, widget: &str| {
        let main = format!("{import}\npub component C:\n    view:\n        {widget}\n");
        program(cards, &main, None)
            .map(|_| ())
            .err()
            .unwrap_or("none")
    };
    let from = "from cards import Card";
    for (import, widget, expected) in [
        (from, "Card title = \"a\"", "none"),
        ("import cards", "cards.Card title = \"a\"", "none"),
        ("import cards", "cards.Hidden", "E0302"),
        (from, "Card", "E0216"),
        (from, "Card title = 1", "E0203"),
        (from, "Card title = \"a\" n = 1", "E0216"),
        (from, "Card title = \"a\" inner = 2", "E0219"),
        (from, "Card title = \"a\" title = \"b\"", "E0216"),
        (from, "Card \"a\"", "E0401"),
        (from, "Card title = \"a\":\n            Text \"b\"", "E0200"),
    ] {
        assert_eq!(using(import, widget), expected, "{widget}");
    }

    let with = |members: &str| code(&component(members, "Text \"\""));
    assert_eq!(with("pub prop n = 0\nfn f(): n += 1"), "E0220");
    assert_eq!(with("pub prop l = [1]\nfn f(): l.push(1)"), "E0220");
    assert_eq!(with("prop n: Int"), "E0407");
    assert_eq!(with("pub prop n"), "E0109");
    assert_eq!(with("pub prop n = 0\nstate n = 0"), "E0201");

    let view = "\n    view: Text \"\"\n";
    let two = format!("pub component A:{view}pub component B:{view}component P:{view}");
    let app = |main: &str, app| program("", main, app).map(|_| ()).err().unwrap_or("none");
    assert_eq!(app(&two, None), "E0405");
    assert_eq!(app(&two, Some("B")), "none");
    assert_eq!(app(&two, Some("P")), "E0408");
    assert_eq!(app(&two, Some("Z")), "E0408");
    let needy = format!("pub component A:\n    pub prop n = 1{view}");
    assert_eq!(app(&needy, None), "E0409");
    let leaky = format!("type T:\n    pub n = 1\npub component A:\n    pub prop t: T{view}");
    assert_eq!(app(&leaky, None), "E0304");
}

#[test]
fn a_component_tells_its_parent() {
    let src = "component Leaf:
    pub prop name: Text
    pub event chosen
    state times = 0
    fn choose():
        times += 1
        emit chosen
        print(\"after {times}\")
    view:
        Button name:
            on click: choose()
component Group:
    pub prop names: List[Text]
    pub event any
    view:
        Row:
            for n in names:
                Leaf name = n:
                    on chosen:
                        print(n)
                        emit any
pub component C:
    pub event ignored
    state total = 0
    view:
        Column:
            Text \"{total}\"
            Group names = [\"a\", \"b\"]:
                on any:
                    total += 1
                    emit ignored
            Leaf name = \"alone\"
";
    let mut out = Vec::new();
    let mut app = start(src, &mut out);
    for name in ["a", "b", "alone", "b"] {
        click(&mut app, name);
    }
    assert_eq!(names(&app), ["3", "a", "b", "alone"]);
    assert_eq!(app.finish().unwrap().leaks, []);
    // The answer runs right where the event is emitted.
    assert_eq!(out, b"a\nafter 1\nb\nafter 1\nafter 1\nb\nafter 2\n");
}

#[test]
fn mistakes_with_events_have_codes() {
    let cards = "pub component Card:
    pub event gone
    event secret
    view: Text \"\"
";
    let using = |inside: &str| {
        let main =
            format!("from cards import Card\npub component C:\n    view:\n        Card:\n{inside}");
        program(cards, &main, None).err().unwrap_or("none")
    };
    let on = "            on gone: print(1)\n";
    assert_eq!(using(on), "none");
    assert_eq!(using(&on.repeat(2)), "E0201");
    assert_eq!(using("            on other: print(1)\n"), "E0402");
    assert_eq!(using("            on gone x: print(1)\n"), "E0402");
    assert_eq!(using("            on secret: print(1)\n"), "E0219");

    let with = |members: &str| code(&component(members, "Text \"\""));
    assert_eq!(with("fn f(): emit gone"), "E0402");
    assert_eq!(with("event a\nevent a"), "E0201");
    assert_eq!(with("event a\nstate a = 0"), "E0201");
    assert_eq!(with("event a\nfn a(): print(1)"), "E0201");
    assert_eq!(code("fn f(): emit gone\n"), "E0410");
    let members = "event a\nfn f() -> Text:\n    emit a\n    return \"\"";
    assert_eq!(code(&component(members, "Text f()")), "E0406");
    // Neither word is reserved.
    let src = "var emit = 1\nlet event = emit\nemit = event + 1\nprint(emit)\n";
    assert!(compile(&parse(src).unwrap()).is_ok());
}

/// Writes in the field with the keyboard, letter by letter.
fn write(app: &mut ProgramApp<'_>, text: &str) {
    for letter in text.chars() {
        app.event(Event::Text(letter.to_string()));
    }
    app.draw(600, 400, 1.0);
}

#[test]
fn a_field_edits_a_state() {
    let mut out = Vec::new();
    let mut app = start(include_str!("../../../examples/tasks.ds"), &mut out);
    app.event(Event::Key(Key::Tab));
    write(&mut app, "Comprar pan");
    let value = |app: &ProgramApp<'_>| app.semantics().iter().find_map(|s| s.value.clone());
    assert_eq!(value(&app).as_deref(), Some("Comprar pan"));
    assert!(app.text_cursor().is_some());
    click(&mut app, "Agregar");
    assert_eq!(value(&app).as_deref(), Some(""));
    assert!(names(&app).contains(&"Comprar pan".to_owned()));
    let field = app.semantics().iter().find(|s| s.value.is_some()).unwrap();
    assert_eq!(field.name, "Tarea nueva");
    assert_eq!(field.placeholder.as_deref(), Some("Escribe una tarea"));
    // An empty task is not added.
    let count = names(&app).len();
    click(&mut app, "Agregar");
    assert_eq!(names(&app).len(), count);
    assert_eq!(app.finish().unwrap().leaks, []);
}

#[test]
fn each_field_of_a_loop_knows_which_one_it_is() {
    let src = "pub component C:
    state names = [\"a\", \"b\"]
    state fixed = \"x\"
    view:
        Column:
            for i in 0..names.len():
                TextField value = names[i] lang = \"es\":
                    on change new: names[i] = new
            TextField value = fixed
            TextField value = fixed:
                on change:
                    print(\"changed\")
";
    let mut out = Vec::new();
    let mut app = start(src, &mut out);
    for text in ["", "B", "y", "z"] {
        app.event(Event::Key(Key::Tab));
        app.event(Event::Caret {
            to: Move::End,
            select: false,
        });
        write(&mut app, text);
    }
    let values: Vec<_> = app.semantics().iter().map(|s| s.value.clone()).collect();
    // The last two do not change their state, so they keep showing it.
    assert_eq!(values, ["a", "bB", "x", "x"].map(|v| Some(v.to_owned())));
    app.finish().unwrap();
    assert_eq!(out, b"changed\n");
}

#[test]
fn mistakes_with_fields_have_codes() {
    for (view, expected) in [
        ("TextField value = s:\n    on change v: s = v", "none"),
        ("TextField value = s label = 1", "E0203"),
        ("Text s label = s", "E0401"),
        ("Button s placeholder = s", "E0401"),
        ("TextField", "E0401"),
        (
            "TextArea value = s fill = true:\n    on change v: s = v",
            "none",
        ),
        ("TextArea value = s fill = 1", "E0203"),
        ("TextField value = s fill = true", "E0401"),
        ("TextArea s", "E0401"),
        ("TextField s", "E0401"),
        ("TextField value = 1", "E0203"),
        ("Button \"a\" value = s", "E0401"),
        ("TextField value = s:\n    on click: print(1)", "E0402"),
        ("Button \"a\":\n    on change v: print(v)", "E0402"),
        ("TextField value = s:\n    Text s", "E0401"),
        ("TextField value = s:\n    on change v: n = v", "E0203"),
    ] {
        assert_eq!(
            code(&component("state s = \"\"\nstate n = 0\n", view)),
            expected,
            "{view}"
        );
    }
}

#[test]
fn a_field_without_a_label_is_a_warning() {
    let cards = "pub component Card:
    view:
        Column:
            TextField value = \"a\" label = \"A\"
            TextField value = \"b\"
";
    let main = "import cards\npub component App:\n    view:\n        cards.Card\n";
    let main = parse(main).unwrap();
    let compiled = compile_program("main", main, None, |_| Ok(cards.to_owned())).unwrap();
    let [warning] = compiled.warnings.as_slice() else {
        panic!("{:?}", compiled.warnings);
    };
    assert_eq!(
        (warning.file.as_str(), warning.diagnostic.pos.line),
        ("cards", 5)
    );
    assert!(
        warning.to_string().starts_with("warning[W0002] 5:"),
        "{warning}"
    );
}

/// Compiles a program that imports modules of the language.
fn start_with_modules<'o>(src: &str, out: &'o mut Vec<u8>) -> ProgramApp<'o> {
    let load = |name: &str| Err(format!("no file {name}"));
    let program = compile_program("main", parse(src).unwrap(), None, load).unwrap();
    let mut app = ProgramApp::start(program.program, Box::new(out)).unwrap();
    app.draw(600, 400, 1.0);
    app
}

/// The only job the app needs now.
fn job(app: &mut ProgramApp<'_>) -> (u64, Job) {
    let mut jobs = app.take_jobs();
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    jobs.remove(0)
}

fn answer(app: &mut ProgramApp<'_>, id: u64, answer: Answer) {
    assert!(app.job_done(id, answer));
    app.draw(600, 400, 1.0);
}

#[allow(clippy::unnecessary_wraps)] // It is what a job gives.
fn some(text: &str) -> Answer {
    Ok(Some(text.to_owned()))
}

#[test]
fn the_notes_example_opens_and_saves() {
    let mut out = Vec::new();
    let mut app = start_with_modules(
        include_str!("../../../examples/notes/src/main.ds"),
        &mut out,
    );
    app.event(Event::Key(Key::BackTab));
    write(&mut app, "uno");
    app.event(Event::Key(Key::Enter));
    write(&mut app, "dos");
    let value = |app: &ProgramApp<'_>| {
        let area = app.semantics().iter().find(|s| s.name == "Nota").unwrap();
        assert!(area.area.height > 200.0);
        area.value.clone().unwrap()
    };
    assert_eq!(value(&app), "uno\ndos");

    // Cancelling leaves everything as it was.
    click(&mut app, "Guardar");
    let (id, pick) = job(&mut app);
    assert_eq!(pick, Job::PickSave);
    answer(&mut app, id, Ok(None));
    assert_eq!(app.take_jobs(), []);

    click(&mut app, "Guardar");
    let (id, _) = job(&mut app);
    answer(&mut app, id, some("a.txt"));
    let (id, save) = job(&mut app);
    let saved = Job::WriteText {
        path: "a.txt".to_owned(),
        text: "uno\ndos".to_owned(),
    };
    assert_eq!(save, saved);
    // The window goes on while it is being saved.
    app.event(Event::Key(Key::BackTab));
    write(&mut app, "!");
    answer(&mut app, id, Ok(None));
    assert_eq!(value(&app), "!uno\ndos");
    assert!(names(&app).contains(&"a.txt".to_owned()));
    // It knows where to save now, and says why it could not.
    click(&mut app, "Guardar");
    let (id, _) = job(&mut app);
    answer(&mut app, id, Err("disk full".to_owned()));
    assert!(names(&app).contains(&"disk full".to_owned()));

    click(&mut app, "Abrir");
    let (id, pick) = job(&mut app);
    assert_eq!(pick, Job::PickOpen);
    answer(&mut app, id, some("b.txt"));
    let (id, read) = job(&mut app);
    assert_eq!(read, Job::ReadText("b.txt".to_owned()));
    answer(&mut app, id, some("tres"));
    assert_eq!(value(&app), "tres");
    assert!(!names(&app).contains(&"disk full".to_owned()));
    // Closing with a dialog open is not a leak, and a late answer does nothing.
    click(&mut app, "Abrir");
    app.job_done(99, some("late"));
    assert_eq!(app.finish().unwrap().leaks, []);
}

#[test]
fn tasks_run_after_the_event_and_keep_their_copies() {
    let src = "import files
async fn twice(path: Text) -> Text fails files.FileError:
    let a = try await files.read_text(path)
    let b = await files.read_text(path) or \"?\"
    return \"{a}{b}\"
pub component C:
    state log = \"\"
    fn go():
        for name in [\"a\", \"b\"]:
            spawn:
                let text = await twice(name) or \"-\"
                log = \"{log}{name}={text};\"
        log = \"start;\"
    view:
        Button \"{log}!\":
            on click: go()
";
    let mut out = Vec::new();
    let mut app = start_with_modules(src, &mut out);
    click(&mut app, "!");
    assert_eq!(names(&app), ["start;!"]);
    let first = app.take_jobs();
    assert_eq!(first.len(), 2);
    // The answers can come in any order.
    answer(&mut app, first[1].0, some("1"));
    answer(&mut app, first[0].0, Err("gone".to_owned()));
    let (id, _) = job(&mut app);
    answer(&mut app, id, some("2"));
    assert_eq!(names(&app), ["start;a=-;b=12;!"]);
    assert_eq!(app.finish().unwrap().leaks, []);
}

#[test]
fn a_component_that_goes_away_cancels_its_tasks() {
    let src = "import files
component Child:
    state text = \"load\"
    async fn load():
        text = await files.read_text(\"a\") or \"-\"
        print(\"never\")
    view:
        Button text:
            on click: spawn load()
pub component Main:
    state shown = true
    view:
        Column:
            if shown:
                Child
            Button \"hide\":
                on click: shown = false
";
    let mut out = Vec::new();
    let mut app = start_with_modules(src, &mut out);
    click(&mut app, "load");
    let (id, _) = job(&mut app);
    click(&mut app, "hide");
    answer(&mut app, id, some("text"));
    assert_eq!(names(&app), ["hide"]);
    assert_eq!(app.finish().unwrap().leaks, []);
    assert_eq!(String::from_utf8(out).unwrap(), "");
}

#[test]
fn boxes_stacks_and_scrolls_apply() {
    let mut out = Vec::new();
    let src = "const BLUE = Color(\"#2563eb\")

pub component App:
    state back: Color = Color(\"#FF0000\")

    view:
        Stack align = end:
            Box color = back radius = 8 fill = true:
                Text \"under\"
            Scroll height = 100 width = 200 gap = 4:
                for i in 0..20:
                    Button \"{i}\":
                        on click: back = BLUE
";
    let mut app = start(src, &mut out);
    let back = |app: &mut ProgramApp<'_>| {
        let list = app.draw(400, 300, 1.0);
        let Some(dryn_render::Item::Rect(rect)) = list.items.first().cloned() else {
            panic!("{list:?}");
        };
        (
            rect.width,
            rect.height,
            rect.radius,
            rect.color.r,
            rect.color.b,
        )
    };
    let (width, height, radius, red, blue) = back(&mut app);
    assert!((width, height, radius) == (400.0, 300.0, 8.0) && (red, blue) == (255, 0));
    // From the start of the scroll, which is at the end of the window.
    assert!((app.semantics()[1].area.x - 200.0).abs() < 0.1);
    click(&mut app, "1");
    let (.., red, blue) = back(&mut app);
    assert_eq!((red, blue), (0x25, 0xeb));
    app.finish().unwrap();
}

#[test]
fn mistakes_with_boxes_and_colors_have_codes() {
    for (view, expected) in [
        ("Box color = Color(\"#2563EB\")", "none"),
        ("Box color = \"#2563EB\"", "E0203"),
        ("Box color = 1", "E0203"),
        ("Box color = Color(\"2563EB\")", "E0232"),
        ("Box color = Color(\"#25\")", "E0232"),
        ("Box color = Color(\"#2563EB\", 1)", "E0232"),
        ("Box color = Color(s)", "E0232"),
        ("Box radius = Color(\"#2563EB\")", "E0203"),
        ("Text \"{Color(\"#2563EB\")}\"", "E0217"),
        ("Row color = Color(\"#2563EB\")", "E0200"),
        ("Stack gap = 4", "E0401"),
        ("Scroll \"a\"", "E0401"),
        ("Scroll:\n    on click: print(1)", "E0402"),
    ] {
        assert_eq!(
            code(&component("state s = \"\"\n", view)),
            expected,
            "{view}"
        );
    }
}
