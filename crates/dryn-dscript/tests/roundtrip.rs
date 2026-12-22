// SPDX-License-Identifier: Zlib

//! Text → tree → text → tree gives the same tree.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use dryn_dscript::{parse, to_source};

/// The tree as text, without positions, which are the one thing that may change.
fn shape(src: &str) -> Result<String, String> {
    let module = parse(src).map_err(|e| format!("{e}\n---\n{src}"))?;
    let mut tree = format!("{module:?}");
    while let Some(start) = tree.find("pos: Pos {") {
        let end = start + tree[start..].find('}').unwrap() + 1;
        tree.replace_range(start..end, "");
    }
    Ok(tree)
}

#[track_caller]
fn survives(src: &str) {
    let written = to_source(&parse(src).unwrap());
    assert_eq!(shape(&written), shape(src), "written as:\n{written}");
    // Writing it again changes nothing.
    assert_eq!(to_source(&parse(&written).unwrap()), written);
}

#[test]
fn every_construct() {
    survives(
        r#"# file comment
## doc comment
import a.b as c
from d.e import f, g
pub const X: Int = 1 # trailing
pub(pkg) let (a, b) = (1, 2)
var one = (1,)
var y: Map[Text, List[Int?]]? = {}

pub enum Color:  # header
    # about red
    red   # red
    green

choice Shape:
    dot
    square(Int, weak Node?)

pub ref type Node:
    # children
    pub children: List[Node] = []   # many
    parent: weak Node? = none
    pub fn visit(mut self, depth: Int = 0) -> Int fails Shape:  # method
        return depth
    drop:  # bye
        print("bye")

fn all(self_: Int, flag = true) -> Int:
    var total = 0
    for i in 0..10:
        if i % 2 == 0: continue
        elif let x = maybe(i): # elif comment
            total += x
        # before else
        else:  # else comment
            total -= 1
    while total > 0:
        total /= 2
        break
    match total:  # match comment
        # first arm
        0: return 0
        -1: return 1
        1..10: # range
            return 2
        square(a, b): return a
        Color.red: return 3
        _: fail Shape.dot
    try:  # guarded
        risky()
    catch problem:  # caught
        print(problem)
    return
    # end of the function

# trailing comment
"#,
    );
}

#[test]
fn literals() {
    survives(
        "let a = 1_000\nlet b = 1.0\nlet c = 0.00000001\nlet d = 100000000000000000000000.0\nlet e = 9223372036854775808\nlet f = [true, false, none]\nlet g = {\"k\": 1, 2: [3]}\n",
    );
    survives(
        "let s = \"q\\\" \\\\ \\n \\t \\{ \\} é 日本\"\nlet t = t\"hi {name}\"\nlet u = b\"raw\\n\"\nlet v = \"a{x + 1}b{f(\"in {y} ner\")}c{ {1: 2}.len() }\"\nlet w = \"\"\"two\nlines \"quoted\" {x}\"\"\"\n",
    );
    survives("let f = fn(a: Int, b = 2): a + b\nlet g = (fn(x): x)(1)\nlet h = fn(x): fn(y): x\n");
}

#[test]
fn every_pair_of_operators_keeps_its_grouping() {
    let ops = [
        "or", "and", "==", "!=", "<", "<=", ">", ">=", "..", "+", "-", "*", "/", "%",
    ];
    let mut checked = 0;
    for first in ops {
        for second in ops {
            survives(&format!("x = (a {first} b) {second} c\n"));
            survives(&format!("x = a {first} (b {second} c)\n"));
            checked += 2;
        }
    }
    assert_eq!(checked, 392);
}

#[test]
fn prefixes_and_suffixes_keep_their_grouping() {
    let inner = [
        "a", "1", "2.0", "-a", "--a", "not a", "try a()", "a + b", "a == b", "a or b", "a..b",
        "a.b", "a(1)", "a[0]", "fn(x): x",
    ];
    for e in inner {
        for around in [
            "-({})",
            "not ({})",
            "try ({})",
            "({}).f",
            "({})(1, k = 2)",
            "({})[0]",
            "a[{}]",
            "f(({}))",
            "({}) * 2",
        ] {
            survives(&format!("x = {}\n", around.replace("{}", e)));
        }
    }
}

#[test]
fn every_example_survives() {
    fn visit(dir: &Path, seen: &mut usize) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, seen);
            } else if path.extension().is_some_and(|e| e == "ds") {
                survives(&std::fs::read_to_string(&path).unwrap());
                *seen += 1;
            }
        }
    }
    let mut seen = 0;
    visit(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples"),
        &mut seen,
    );
    assert!(seen >= 8, "only {seen} examples found");
}
