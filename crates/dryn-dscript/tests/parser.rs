// SPDX-License-Identifier: Zlib

//! Parser tests: the M2 examples of the specification, error codes and hostile input.

// Tests fail by panicking, so `unwrap` is the clearest way to state an expectation.
#![allow(clippy::unwrap_used, clippy::format_collect)]

use dryn_dscript::ast::{BinOp, ExprKind, MemberKind, Pattern, StmtKind, Visibility};
use dryn_dscript::parse;

fn ok(src: &str) -> Vec<StmtKind> {
    match parse(src) {
        Ok(m) => m.body.into_iter().map(|s| s.kind).collect(),
        Err(e) => panic!("{src:?}: {e}"),
    }
}

fn code(src: &str) -> &'static str {
    match parse(src) {
        Ok(m) => panic!("expected an error for {src:?}, got {m:?}"),
        Err(e) => e.code,
    }
}

const SPEC: &str = r#"
let name = "Ann"          # does not change
var count = 0             # changes
const MAX = 100           # compile-time constant

count += 1
let age: Int = 30         # optional explicit type

if age >= 18:
    show("adult")
elif age >= 13:
    show("teen")
else:
    show("child")

for item in items:
    show(item)

for i in 0..10:          # 0 to 9
    show(i)

while count < MAX:
    count += 1

match value:
    0:
        show("zero")
    1..9:
        show("few")
    _:
        show("many")

if let p = path:
    show(p)
else:
    show("no path")

fn add(a: Int, b: Int) -> Int:
    return a + b

fn greet(name: Text, loud = false):
    print(name)

let r = add(1, 2)
greet("Ann", loud = true)
fn double(x: Int) -> Int: return x * 2
let doubled = items.map(fn(x): x * 2)

type Point:
    pub x: Float
    pub y: Float

    pub fn distance(self) -> Float:
        return (x * x + y * y).sqrt()

let p = Point(x = 1.0, y = 2.0)

ref type Connection:
    pub url: Text
    opened = false           # private

    pub fn open(mut self):
        opened = true

    drop:
        close()              # runs on release

enum State:
    loading
    ready
    error

choice Result:           # enum with data
    ok(Text)
    failure(Int, Text)

pub(pkg) fn audit(b: Balance):
    show(b)

ref type Node:
    pub children: List[Node]
    pub parent: weak Node?       # weak reference

fn read(path: Text) -> Text fails FileError:
    fail FileError("missing")

let content = try read("a.txt")
try:
    let c = read("a.txt")
    show(c)
catch e:
    show("failed: {e.message}")
let c = read("a.txt") or ""

import ui
import net.http as http
from my_app.utils import format_name
let m = {"a": 1, "b": 2}
"#;

#[test]
fn specification_examples_parse() {
    let body = ok(SPEC);
    assert_eq!(body.len(), 32);
}

#[test]
fn precedence() {
    let StmtKind::Declare { value, .. } = &ok("let a = 1 + 2 * 3 == 7 and x or y\n")[0] else {
        panic!()
    };
    let ExprKind::Binary(BinOp::Or, l, _) = &value.kind else {
        panic!("{value:?}")
    };
    let ExprKind::Binary(BinOp::And, l, _) = &l.kind else {
        panic!()
    };
    let ExprKind::Binary(BinOp::Eq, l, _) = &l.kind else {
        panic!()
    };
    let ExprKind::Binary(BinOp::Add, _, r) = &l.kind else {
        panic!()
    };
    assert!(matches!(r.kind, ExprKind::Binary(BinOp::Mul, ..)));
}

#[test]
fn range_binds_looser_than_arithmetic() {
    let StmtKind::For { iter, .. } = &ok("for i in 0..n - 1: f(i)\n")[0] else {
        panic!()
    };
    let ExprKind::Range(_, end) = &iter.kind else {
        panic!()
    };
    assert!(matches!(end.kind, ExprKind::Binary(BinOp::Sub, ..)));
}

#[test]
fn comments_are_kept() {
    let m = parse("## Doc\n# more\nlet a = [1, # one\n    2 # two\n]\nlet b = 1 # after\n\ntype T:\n    # about x\n    x: Int # the x\n# end\n").unwrap();
    assert_eq!(m.body[0].comments, ["## Doc", "# more"]);
    assert_eq!(m.body[1].comments, ["# one", "# two"]);
    assert_eq!(m.body[1].comment_after.as_deref(), Some("# after"));
    let StmtKind::Type { members, .. } = &m.body[2].kind else {
        panic!()
    };
    assert_eq!(members[0].comments, ["# about x"]);
    assert_eq!(members[0].comment_after.as_deref(), Some("# the x"));
    assert_eq!(m.trailing_comments, ["# end"]);
}

#[test]
fn comment_between_if_branches_is_not_lost() {
    let body = parse("if a:\n    b\n# next\nc\n").unwrap().body;
    assert_eq!(body[1].comments, ["# next"]);
}

#[test]
fn visibility_and_members() {
    let body = ok("pub type A:\n    pub(pkg) x: Int\n    y = 2\n");
    let StmtKind::Type {
        vis,
        members,
        by_ref,
        ..
    } = &body[0]
    else {
        panic!()
    };
    assert_eq!((*vis, *by_ref), (Visibility::Public, false));
    let MemberKind::Field(x) = &members[0].kind else {
        panic!()
    };
    assert_eq!(x.vis, Visibility::Package);
}

#[test]
fn choice_pattern() {
    let body = ok("match r:\n    ok(text):\n        f(text)\n    failure(code, why): g()\n");
    let StmtKind::Match { arms, .. } = &body[0] else {
        panic!()
    };
    assert!(
        matches!(&arms[1].pattern, Pattern::Case { name, bindings } if name == "failure" && bindings.len() == 2)
    );
}

#[test]
fn text_interpolation_and_escapes() {
    let StmtKind::Declare { value, .. } = &ok("let s = \"a\\n\\{x} {f(\"}\")} {n + 1}\"\n")[0]
    else {
        panic!()
    };
    let ExprKind::Text(parts) = &value.kind else {
        panic!()
    };
    assert_eq!(parts.len(), 4, "{parts:?}");
    ok("let s = t\"Save {n}\"\nlet b = b\"abc\"\nlet q = \"\"\"a\n{b}\nc\"\"\"\n");
}

#[test]
fn names_are_normalised() {
    // "año" written with a combining tilde equals the precomposed form.
    let a = ok("let an\u{303}o = 1\n");
    let b = ok("let a\u{f1}o = 1\n");
    let (StmtKind::Declare { names: a, .. }, StmtKind::Declare { names: b, .. }) = (&a[0], &b[0])
    else {
        panic!()
    };
    assert_eq!(a, b);
}

#[test]
fn errors_have_codes() {
    assert_eq!(code("let x\n"), "E0105");
    assert_eq!(code("1 = 2\n"), "E0106");
    assert_eq!(code("let x = a < b < c\n"), "E0111");
    assert_eq!(code("f(a = 1, 2)\n"), "E0112");
    assert_eq!(code("let x = 9223372036854775809\n"), "E0113");
    assert_eq!(code("enum E:\n    a(Int)\n"), "E0110");
    assert_eq!(code("type T:\n    drop:\n        f()\n"), "E0108");
    assert_eq!(code("component C:\n    x\n"), "E0101");
    assert_eq!(code("let t = spawn g()\n"), "E0102");
    assert_eq!(code("let x = \"a\\q\"\n"), "E0116");
    assert_eq!(code("let x = \"{a b}\"\n"), "E0101");
    assert_eq!(code("if a:\n\tb\n"), "E0001");
    assert_eq!(code("pub x = 1\n"), "E0101");
}

#[test]
fn error_position_and_help() {
    let e = parse("let a = 1\nlet x = )\n").unwrap_err();
    assert_eq!(e.pos.line, 2);
    let e = parse("let x\n").unwrap_err();
    assert!(e.to_string().contains("help:"));
}

#[test]
fn deep_nesting_is_rejected_without_overflow() {
    for src in [
        format!("let x = {}1{}\n", "(".repeat(100_000), ")".repeat(100_000)),
        format!("let x = {}1\n", "-".repeat(100_000)),
        format!("let x = 1{}\n", " + 1".repeat(100_000)),
        format!("let x = 1{}\n", " and 1".repeat(100_000)),
        format!("let x = f{}\n", "()".repeat(100_000)),
        format!(
            "let x: {}Int{} = 1\n",
            "List[".repeat(100_000),
            "]".repeat(100_000)
        ),
        (0..2000)
            .map(|i| format!("{}if a:\n", "    ".repeat(i)))
            .collect::<String>()
            + &"    ".repeat(2000)
            + "b\n",
    ] {
        assert_eq!(code(&src), "E0103");
    }
}

/// Seeded mutation fuzzing: the parser must return, never panic.
#[test]
fn mutations_do_not_panic() {
    let pieces = [
        "(", ")", "[", "]", "{", "}", ":", ".", "..", "\n", "\n    ", "    ", "\"", "#", "fn ",
        "if ", "else", "match ", "type ", "try", "=", ",", "-", "weak ", "?", "ñ", "\\", "t\"",
        "\"{", "drop", "pub ", " ",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % n as u64).unwrap_or(0)
    };
    let base: Vec<char> = SPEC.chars().collect();
    for _ in 0..20_000 {
        let start = next(base.len());
        let mut s: Vec<String> = base[start..(start + 200).min(base.len())]
            .iter()
            .map(ToString::to_string)
            .collect();
        for _ in 0..=next(8) {
            let at = next(s.len() + 1);
            match next(3) {
                0 => s.insert(at, pieces[next(pieces.len())].to_owned()),
                1 if at < s.len() => drop(s.remove(at)),
                _ if at < s.len() => s[at] = pieces[next(pieces.len())].to_owned(),
                _ => {}
            }
        }
        let _ = parse(&s.concat());
    }
}

#[test]
fn not_binds_between_and_and_comparisons() {
    let StmtKind::Declare { value, .. } = &ok("let a = not x == 1 and y\n")[0] else {
        panic!()
    };
    let ExprKind::Binary(BinOp::And, l, _) = &value.kind else {
        panic!("{value:?}")
    };
    let ExprKind::Not(inner) = &l.kind else {
        panic!()
    };
    assert!(matches!(inner.kind, ExprKind::Binary(BinOp::Eq, ..)));
}
