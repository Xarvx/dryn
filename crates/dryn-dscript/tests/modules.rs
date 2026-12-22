// SPDX-License-Identifier: Zlib

//! Programs of several files: importing and visibility.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_dscript::{compile_program, parse};

const LIB: &str = "pub const HI = \"hi\"
const SECRET = 1
pub enum Color:
    red
    green
pub choice Shape:
    dot
    square(Int)
pub type Point:
    pub x = 0
    pub y = SECRET
pub type Safe:
    code = 7
    pub fn peek(self) -> Int:
        return code
    fn hidden(self) -> Int:
        return code
type Hidden:
    pub n = 0
pub fn safe() -> Safe:
    return Safe()
pub fn greet(times = SECRET) -> Text:
    return \"{HI} {times}\"
fn inner() -> Int:
    return 1
";

/// Output, or the code and file of the first error.
fn run(main: &str, files: &[(&str, &str)]) -> Result<String, (&'static str, String)> {
    let entry = parse(main).map_err(|e| (e.code, "main".to_owned()))?;
    let program = compile_program("main", entry, None, |module| {
        files
            .iter()
            .find(|(name, _)| *name == module)
            .map(|(_, source)| (*source).to_owned())
            .ok_or_else(|| "no such file".to_owned())
    })
    .map_err(|e| (e.diagnostic.code, e.file))?
    .program;
    let mut out = Vec::new();
    dryn_vm::run(&program, &mut out)
        .map_err(|e| (e.code, program.files[e.file as usize].clone()))?;
    Ok(String::from_utf8(out)
        .unwrap()
        .trim_end()
        .replace('\n', "|"))
}

#[track_caller]
fn prints(main: &str, expected: &str) {
    assert_eq!(
        run(main, &[("lib", LIB)]),
        Ok(expected.to_owned()),
        "{main}"
    );
}

#[track_caller]
fn fails(main: &str, code: &str) {
    assert_eq!(
        run(main, &[("lib", LIB)]).map_err(|e| e.0),
        Err(code),
        "{main}"
    );
}

#[test]
fn qualified_names() {
    prints(
        "import lib\nprint(lib.HI)\nprint(lib.greet())\nlet p: lib.Point = lib.Point(x = 2)\nprint(\"{p.x} {p.y}\")\nprint(lib.safe().peek())\nprint(\"{lib.Color.red}\")\nmatch lib.Shape.square(3):\n    dot: print(0)\n    square(n): print(n)\nmatch lib.Color.green:\n    lib.Color.red: print(\"r\")\n    green: print(\"g\")\n",
        "hi|hi 1|2 1|7|red|3|g",
    );
}

#[test]
fn from_import_and_alias() {
    prints(
        "from lib import greet, Point, Color\nimport lib as other\nprint(greet(2))\nprint(Point().x)\nprint(\"{Color.green} {other.HI}\")\n",
        "hi 2|0|green hi",
    );
}

#[test]
fn private_things_stay_inside_their_file() {
    fails("import lib\nprint(lib.SECRET)\n", "E0302");
    fails("import lib\nprint(lib.inner())\n", "E0302");
    fails("from lib import inner\n", "E0302");
    fails("import lib\nlet h = lib.Hidden()\n", "E0302");
    fails("import lib\nprint(lib.safe().code)\n", "E0219");
    fails("import lib\nprint(lib.safe().hidden())\n", "E0219");
    // A type with private fields is built only by its file.
    fails("import lib\nlet s = lib.Safe()\n", "E0306");
}

#[test]
fn import_errors() {
    fails("import nothing\n", "E0300");
    fails("from lib import nothing\n", "E0305");
    fails("import lib\nlib.nothing()\n", "E0305");
    fails("import lib\nprint(lib.nothing)\n", "E0305");
    fails("import lib\nprint(HI)\n", "E0221");
    fails("from lib import HI\nconst HI = \"x\"\n", "E0201");
    fails("fn f():\n    import lib\n", "E0200");
}

#[test]
fn imported_files_only_declare_and_errors_name_their_file() {
    let code = |lib: &str| run("import lib\n", &[("lib", lib)]).unwrap_err();
    assert_eq!(code("print(1)\n"), ("E0301", "lib".to_owned()));
    assert_eq!(code("let x = 1\n"), ("E0301", "lib".to_owned()));
    assert_eq!(
        code("pub fn f() -> Int:\n    return \"\"\n"),
        ("E0203", "lib".to_owned())
    );
    assert_eq!(code("fn (\n"), ("E0010", "lib".to_owned()));
    assert_eq!(
        code("type T:\n    x = 0\npub fn f(t: T):\n    print(1)\n"),
        ("E0304", "lib".to_owned())
    );
    assert_eq!(
        run(
            "import lib\nlib.boom()\n",
            &[("lib", "pub fn boom():\n    print(1 / 0)\n")]
        ),
        Err(("R0002", "lib".to_owned()))
    );
}

#[test]
fn files_may_import_each_other_and_constants_may_not_loop() {
    let a = "import b\npub fn f(n: Int) -> Int:\n    if n == 0: return 0\n    return b.g(n - 1)\n";
    let b = "import a\npub fn g(n: Int) -> Int:\n    return a.f(n) + 1\n";
    assert_eq!(
        run("import a\nprint(a.f(3))\n", &[("a", a), ("b", b)]),
        Ok("3".to_owned())
    );
    let a = "import b\npub const X = b.Y\n";
    let b = "import a\npub const Y = a.X\n";
    assert_eq!(
        run("import a\nprint(a.X)\n", &[("a", a), ("b", b)]).map_err(|e| e.0),
        Err("E0205")
    );
}
