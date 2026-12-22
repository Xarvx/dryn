// SPDX-License-Identifier: Zlib

//! `Map[K, V]` (record 0015).

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_dscript::{compile, parse};

fn run(src: &str) -> Result<String, &'static str> {
    let module = parse(src).map_err(|e| e.code)?;
    let program = compile(&module).map_err(|e| e.code)?;
    let mut out = Vec::new();
    dryn_vm::run(&program, &mut out).map_err(|e| e.code)?;
    Ok(String::from_utf8(out)
        .unwrap()
        .trim_end()
        .replace('\n', "|"))
}

#[track_caller]
fn prints(src: &str, expected: &str) {
    assert_eq!(run(src), Ok(expected.to_owned()), "{src}");
}

#[track_caller]
fn fails(src: &str, code: &str) {
    assert_eq!(run(src).map(|_| ()), Err(code), "{src}");
}

const SHOW: &str = "fn show(m: Map[Text, Int], key: Text):
    if let value = m[key]:
        print(\"{key}={value}\")
    else:
        print(\"no {key}\")
";

#[test]
fn read_add_change_and_remove() {
    prints(
        &format!(
            "{SHOW}var m = {{\"a\": 1, \"b\": 2}}\nshow(m, \"a\")\nshow(m, \"z\")\nm[\"c\"] = 3\nm[\"a\"] = 10\nshow(m, \"a\")\nshow(m, \"c\")\nprint(m.len())\nm.remove(\"a\")\nm.remove(\"zz\")\nshow(m, \"a\")\nprint(m.len())\n"
        ),
        "a=1|no z|a=10|c=3|3|no a|2",
    );
}

#[test]
fn loops_visit_keys_in_the_order_they_were_added() {
    prints(
        "var m: Map[Text, Int] = {}\nm[\"z\"] = 1\nm[\"a\"] = 2\nm[\"m\"] = 3\nm[\"z\"] = 4\nfor k in m:\n    print(k)\n",
        "z|a|m",
    );
    // A removed key that comes back goes to the end.
    prints(
        "var m = {1: 1, 2: 2}\nm.remove(1)\nm[1] = 1\nfor k in m:\n    print(k)\n",
        "2|1",
    );
    // Changing the map inside the loop does not change the loop.
    prints(
        "var m = {1: 1}\nfor k in m:\n    m[k + 1] = k\n    print(k)\nprint(m.len())\n",
        "1|2",
    );
}

#[test]
fn maps_are_values() {
    prints(
        "var a = {1: \"x\"}\nvar b = a\nb[2] = \"y\"\nprint(a.len())\nprint(b.len())\nprint(a == {1: \"x\"})\nprint({1: 1, 2: 2} == {2: 2, 1: 1})\n",
        "1|2|true|true",
    );
    prints(
        "type T:\n    ages: Map[Text, Int] = {}\n    pub fn add(mut self, name: Text):\n        ages[name] = 1\n    pub fn size(self) -> Int:\n        return ages.len()\nvar t = T()\nlet before = t\nt.add(\"a\")\nprint(t.size())\nprint(before.size())\n",
        "1|0",
    );
}

#[test]
fn keys_and_nested_values() {
    prints(
        "enum Color:\n    red\n    green\nlet m = {Color.red: [1], Color.green: []}\nif let l = m[Color.red]:\n    print(l[0])\nfor c in m:\n    print(\"{c}\")\n",
        "1|red|green",
    );
    prints(
        "var all = [{true: 1}]\nall[0][false] = 2\nprint(all[0].len())\n",
        "2",
    );
}

#[test]
fn wrong_uses_do_not_compile() {
    fails("let m = {}\n", "E0224");
    fails("let m = {1.5: 1}\n", "E0204");
    fails("let m: Map[Text, Int?] = {}\n", "E0204");
    fails("let m = {1: 1, \"a\": 2}\n", "E0203");
    fails("let m = {1: 1}\nm[2] = 2\n", "E0220");
    fails("let m = {1: 1}\nm.remove(1)\n", "E0220");
    fails("var m = {1: 1}\nm[1] += 1\n", "E0223");
    fails("var m = {1: 1}\nlet x: Int = m[1]\n", "E0203");
    fails("var m = {1: 1}\nm[\"a\"] = 1\n", "E0203");
    fails("var m = {1: [1]}\nm[1].push(2)\n", "E0218");
    fails("var m = {1: {1: 1}}\nm[1][2] = 3\n", "E0203");
}

#[test]
fn objects_in_a_map_are_released() {
    let module = parse(
        "ref type Node:\n    name = \"n\"\n    drop:\n        print(\"bye\")\nfn f():\n    var m = {1: Node()}\n    m.remove(1)\n    print(\"after\")\nf()\n",
    )
    .unwrap();
    let mut out = Vec::new();
    let report = dryn_vm::run(&compile(&module).unwrap(), &mut out).unwrap();
    assert_eq!(report.leaks, [] as [dryn_vm::Leak; 0]);
    assert_eq!(String::from_utf8(out).unwrap(), "bye\nafter\n");
}
