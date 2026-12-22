// SPDX-License-Identifier: Zlib

//! Formatting rules, idempotence and that nothing is lost.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_fmt::format;

#[track_caller]
fn becomes(src: &str, expected: &str) {
    let once = format(src).unwrap();
    assert_eq!(once, expected);
    assert_eq!(format(&once).unwrap(), once, "not idempotent");
}

#[test]
fn spacing() {
    becomes("let   a=1+2*( 3-1 )\n", "let a = 1 + 2 * (3 - 1)\n");
    becomes(
        "let b= - a\nlet c =f( -1,x - 1 , - x )\nlet d = [ -1 ]\n",
        "let b = -a\nlet c = f(-1, x - 1, -x)\nlet d = [-1]\n",
    );
    becomes(
        "fn f( a:Int , b = false )->Int?:\n    return none\n",
        "fn f(a: Int, b = false) -> Int?:\n    return none\n",
    );
    becomes(
        "var l : List [ Int ] = [ ]\nl . push ( l [ 0 ] )\nfor i in 0 .. l.len ( ) :  print( i )\n",
        "var l: List[Int] = []\nl.push(l[0])\nfor i in 0..l.len(): print(i)\n",
    );
    becomes(
        "let m = { \"a\" :1 }\nif not (a):\n    x+=items.map(fn (x) : x*2)\n",
        "let m = {\"a\": 1}\nif not (a):\n    x += items.map(fn(x): x * 2)\n",
    );
    becomes(
        "pub (pkg) fn f():\n    return -1\n",
        "pub(pkg) fn f():\n    return -1\n",
    );
}

#[test]
fn lines_and_comments() {
    becomes(
        "\n\n#doc\nlet a = 1   \n\n\n\nlet b = 2 # two\nlet c = 3        # aligned\n\n\n",
        "# doc\nlet a = 1\n\nlet b = 2  # two\nlet c = 3        # aligned\n",
    );
    becomes(
        "\u{feff}let a = [1,\r\n      2]\r\n",
        "let a = [1,\n      2]\n",
    );
    becomes(
        "if a:\n    b\n\n    # inside\n    c\n",
        "if a:\n    b\n\n    # inside\n    c\n",
    );
}

#[test]
fn literals_are_untouched() {
    let src = "let s = \"  a   {  x+1  }  \"\nlet t = \"\"\"\n   keep    this\n\n\n\n   \"\"\"\nlet n = 1_000_000\n";
    becomes(src, src);
}

#[test]
fn syntax_errors_are_reported() {
    assert!(format("let = 1\n").is_err());
}

/// Code written from a tree (as blocks will do) is already in the official style.
#[test]
fn written_trees_are_already_formatted() {
    let sources = [
        include_str!("../../../examples/basics.ds"),
        include_str!("../../../examples/errors.ds"),
        include_str!("../../../examples/objects.ds"),
        include_str!("../../../examples/library/src/main.ds"),
        include_str!("../../../examples/library/src/desk.ds"),
        include_str!("../../../examples/library/src/catalog.ds"),
        "x = -a + (b - c) * d\nlet m = {1: [-1], 2: []}\nlet f = fn(a: Int, b = 2): a..b\nlet t = (1,)\n",
    ];
    for src in sources {
        let written = dryn_dscript::to_source(&dryn_dscript::parse(src).unwrap());
        assert_eq!(format(&written).unwrap(), written);
    }
}
