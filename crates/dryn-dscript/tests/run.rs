// SPDX-License-Identifier: Zlib

//! From source to output: parse, check, compile and run.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_dscript::{compile, parse};

/// Output of a program, or the code of the first error.
fn run(src: &str) -> Result<String, &'static str> {
    let module = parse(src).map_err(|e| e.code)?;
    let program = compile(&module).map_err(|e| e.code)?;
    let mut out = Vec::new();
    dryn_vm::run(&program, &mut out).map_err(|e| e.code)?;
    Ok(String::from_utf8(out).unwrap())
}

#[track_caller]
fn prints(src: &str, expected: &str) {
    assert_eq!(
        run(src).map(|o| o.trim_end().replace('\n', "|")),
        Ok(expected.to_owned()),
        "{src}"
    );
}

#[track_caller]
fn fails(src: &str, code: &str) {
    assert_eq!(run(src), Err(code), "{src}");
}

#[test]
fn hello_and_arithmetic() {
    prints("print(\"hola\")\n", "hola");
    prints(
        "let a = 2 + 3 * 4\nprint(\"{a} {a / 4} {a % 4} {1.5 * 2.0} {-a}\")\n",
        "14 3 2 3.0 -14",
    );
    prints("print(-9223372036854775808)\n", "-9223372036854775808");
}

#[test]
fn control_flow() {
    prints(
        "var s = 0\nfor i in 0..10:\n    if i == 3: continue\n    elif i == 6: break\n    s += i\nprint(s)\n",
        "12",
    );
    prints(
        "var i = 0\nwhile true:\n    i += 1\n    if i > 4: break\nprint(i)\n",
        "5",
    );
    prints(
        "for n in [0, 5, 20]:\n    match n:\n        0: print(\"zero\")\n        1..9: print(\"few\")\n        _: print(\"many\")\n",
        "zero|few|many",
    );
    prints(
        "let a = false\nif not a and 2 > 1 or a:\n    print(\"yes\")\n",
        "yes",
    );
    // The right side is not evaluated when the left decides.
    prints(
        "let d = 0\nif d != 0 and 10 / d > 1:\n    print(\"no\")\nelse:\n    print(\"ok\")\n",
        "ok",
    );
}

#[test]
fn functions() {
    prints(
        "fn fact(n: Int) -> Int:\n    if n < 2: return 1\n    return n * fact(n - 1)\nprint(fact(10))\n",
        "3628800",
    );
    prints(
        "const HI = \"hola\"\nfn greet(name: Text, loud = false, hi = HI):\n    print(\"{hi} {name} {loud}\")\ngreet(\"Ana\")\ngreet(\"Ana\", loud = true)\n",
        "hola Ana false|hola Ana true",
    );
}

#[test]
fn values_are_copied_on_change() {
    prints(
        "type P:\n    pub x = 0\n    pub tags: List[Text] = []\nvar a = P()\nvar b = a\nb.x = 5\nb.tags.push(\"t\")\nprint(\"{a.x} {b.x} {a == b}\")\nfor t in b.tags: print(t)\nfor t in a.tags: print(t)\n",
        "0 5 false|t",
    );
    prints(
        "var g: List[List[Int]] = [[1], [2]]\nvar h = g\nh[1][0] += 40\nprint(\"{g[1][0]} {h[1][0]}\")\n",
        "2 42",
    );
    // The loop walks the list as it was when it started.
    prints(
        "var l = [1, 2]\nfor x in l:\n    l.push(x)\n    print(x)\n",
        "1|2",
    );
    prints("var l = [1]\nl.push(l[0])\nprint(l[1])\n", "1");
}

#[test]
fn enums() {
    prints(
        "enum S:\n    a\n    b\nfn f(s: S) -> Text:\n    match s:\n        a: return \"A\"\n        S.b: return \"B\"\nprint(f(S.b))\nprint(\"{S.a}\")\n",
        "B|a",
    );
}

#[test]
fn type_errors() {
    fails("let a = 1 + 1.0\n", "E0203");
    fails("let a = 1\na = 2\n", "E0220");
    fails("print(x)\n", "E0221");
    fails("let a = []\n", "E0224");
    fails("if 1: print(1)\n", "E0203");
    fails("fn f(a: Int) -> Int:\n    if a > 0: return 1\n", "E0207");
    fails(
        "enum S:\n    a\n    b\nmatch S.a:\n    a: print(1)\n",
        "E0214",
    );
    fails("match 3:\n    1: print(1)\n", "E0214");
    fails("type P:\n    x = 0\nlet p = P()\nprint(p.x)\n", "E0219");
    fails("type P:\n    x: Int\nlet p = P()\n", "E0216");
    fails("break\n", "E0209");
    fails("let a = 1\nlet a = 2\n", "E0201");
}

#[test]
fn defaults_must_be_constant() {
    fails("type A:\n    next: List[A] = [A()]\n", "E0205");
    fails(
        "fn g() -> Int: return 1\nfn f(x: Int = g()): print(x)\n",
        "E0205",
    );
    fails("type P:\n    x: Int = \"no\"\n", "E0203");
}

#[test]
fn unfinished_features_say_so() {
    for src in ["let m = {\"a\": 1}\n", "import ui\n"] {
        fails(src, "E0200");
    }
}

#[test]
fn runtime_errors() {
    fails("let z = 0\nprint(1 / z)\n", "R0002");
    fails("var x = 9223372036854775807\nx += 1\n", "R0001");
    fails("let l = [1]\nprint(l[1])\n", "R0003");
    fails("var l = [1]\nl[-1] = 0\n", "R0003");
    fails("fn f(): f()\nf()\n", "R0004");
}

#[test]
fn very_deep_values_do_not_overflow() {
    prints(
        "type T:\n    pub c: List[T] = []\nvar a = T()\nvar b = T()\nfor i in 0..100000:\n    a = T(c = [a])\n    b = T(c = [b])\nprint(a == b)\n",
        "true",
    );
}

#[test]
fn list_length() {
    prints(
        "var l: List[Int] = []\nprint(l.len())\nfor i in 0..3: l.push(i)\nprint(\"{l.len()} {l[l.len() - 1]} {[[1, 2]][0].len()}\")\n",
        "0|3 2 2",
    );
    fails("let t = \"ab\"\nprint(t.len())\n", "E0218");
    fails("print([1].len(2))\n", "E0216");
}

#[test]
fn choice() {
    let shape = "choice Shape:\n    empty\n    circle(Float)\n    rect(Float, Float)\n";
    prints(
        &format!(
            "{shape}fn area(s: Shape) -> Float:\n    match s:\n        empty: return 0.0\n        circle(r): return 3.0 * r * r\n        rect(w, h): return w * h\nprint(area(Shape.circle(2.0)))\nprint(area(Shape.rect(2.0, 5.0)))\nprint(area(Shape.empty))\nprint(Shape.circle(1.0) == Shape.circle(1.0))\n"
        ),
        "12.0|10.0|0.0|true",
    );
    fails(
        &format!("{shape}match Shape.empty:\n    empty: print(1)\n"),
        "E0214",
    );
    fails(
        &format!("{shape}match Shape.empty:\n    circle: print(1)\n    _: print(2)\n"),
        "E0216",
    );
    fails(&format!("{shape}let s = Shape.circle(1)\n"), "E0203");
    fails(&format!("{shape}let s = Shape.rect(1.0)\n"), "E0216");
    fails(&format!("{shape}print(Shape.empty)\n"), "E0217");
}

#[test]
fn optionals() {
    let find = "fn find(l: List[Int], x: Int) -> Int?:\n    for v in l:\n        if v == x: return v\n    return none\n";
    prints(
        &format!(
            "{find}if let v = find([1, 2], 2):\n    print(v)\nif let v = find([1], 9):\n    print(v)\nelse:\n    print(\"no\")\nprint(find([1], 9) or 7)\nprint(find([3], 3) or 7)\nprint(find([], 1) or find([4], 4) or 0)\n"
        ),
        "2|no|7|3|4",
    );
    prints(
        "var a: Text? = none\nlet b = a\na = \"x\"\nprint(\"{a or \"-\"}{b or \"-\"}\")\n",
        "x-",
    );
    prints(
        "type T:\n    pub n: Int? = none\nvar l: List[Int?] = [1, none]\nl.push(none)\nprint(\"{l.len()} {l[1] or 5} {T().n or 6} {T(n = 1) == T(n = 1)}\")\n",
        "3 5 6 true",
    );
    fails(&format!("{find}let n = find([1], 1) + 1\n"), "E0223");
    fails(&format!("{find}print(find([1], 1))\n"), "E0217");
    fails("let a = none\n", "E0224");
    fails("let a: Int = none\n", "E0203");
    fails("if let v = 3:\n    print(v)\n", "E0203");
}

#[test]
fn errors() {
    let read = "type ReadError:\n    pub message: Text\nfn read(ok: Bool) -> Text fails ReadError:\n    if not ok:\n        fail ReadError(message = \"missing\")\n    return \"data\"\n";
    prints(
        &format!(
            "{read}print(read(false) or \"none\")\nprint(read(true) or \"none\")\nprint(try read(true))\ntry:\n    print(read(true))\n    print(read(false))\n    print(\"not reached\")\ncatch e:\n    print(\"failed: {{e.message}}\")\n"
        ),
        "none|data|data|data|failed: missing",
    );
    // `try` passes the error up through several calls.
    prints(
        &format!(
            "{read}fn a() -> Text fails ReadError:\n    return try read(false)\nfn b() -> Text fails ReadError:\n    let x = try a()\n    return x\ntry:\n    b()\ncatch e:\n    print(e.message)\n"
        ),
        "missing",
    );
    prints("try:\n    fail \"here\"\ncatch e:\n    print(e)\n", "here");
    fails(&format!("{read}print(try read(false))\n"), "R0006");
    fails(&format!("{read}read(true)\n"), "E0226");
    fails(
        &format!("{read}fn f() -> Text:\n    return try read(true)\n"),
        "E0229",
    );
    fails(
        &format!("{read}fn f() fails Text:\n    try read(true)\n"),
        "E0229",
    );
    fails("fn f():\n    fail \"x\"\n", "E0229");
    fails("try:\n    print(1)\ncatch e:\n    print(2)\n", "E0228");
    fails("fn f(): print(1)\ntry f()\n", "E0228");
    fails(
        &format!("{read}try:\n    read(true)\n    fail 3\ncatch e:\n    print(1)\n"),
        "E0203",
    );
}

#[test]
fn a_single_field_needs_no_name() {
    let e = "type E:\n    pub message: Text\n";
    prints(
        &format!("{e}print(E(\"a\").message)\nprint(E(message = \"b\").message)\n"),
        "a|b",
    );
    prints(
        &format!("{e}try:\n    fail E(\"missing\")\ncatch x:\n    print(x.message)\n"),
        "missing",
    );
    fails(
        "type P:\n    pub x: Int\n    pub y = 0\nlet p = P(1)\n",
        "E0216",
    );
    fails("type S:\n    secret = 0\nlet s = S(1)\n", "E0219");
}

const COUNTER: &str = "type Counter:\n    pub n = 0\n    pub fn get(self) -> Int:\n        return n\n    pub fn add(mut self, x: Int):\n        n += x\n    pub fn twice(mut self):\n        self.add(1)\n        self.add(1)\n";

#[test]
fn methods_on_values() {
    prints(
        &format!(
            "{COUNTER}var a = Counter()\nvar b = a\na.add(5)\na.twice()\nprint(\"{{a.get()}} {{b.n}}\")\n"
        ),
        "7 0",
    );
    prints(
        &format!(
            "{COUNTER}var l = [Counter(), Counter(n = 10)]\nl[1].add(l[1].get())\nprint(\"{{l[0].n}} {{l[1].n}}\")\n"
        ),
        "0 20",
    );
    fails(&format!("{COUNTER}let a = Counter()\na.add(1)\n"), "E0220");
    fails(
        &format!("{COUNTER}var a = Counter()\nfor c in [a]:\n    c.add(1)\n"),
        "E0220",
    );
    fails(
        "type T:\n    pub x = 0\n    fn f(self):\n        x = 1\n",
        "E0220",
    );
    fails(
        "type T:\n    fn f(self):\n        print(1)\nT().f()\n",
        "E0219",
    );
    fails(
        "type T:\n    x = 0\n    fn f(self):\n        g()\n    fn g(self):\n        print(1)\n",
        "E0221",
    );
}

#[test]
fn private_fields_work_inside_the_type() {
    prints(
        "type Balance:\n    amount = 0\n    pub fn add(mut self, n: Int):\n        amount += n\n    pub fn same(self, other: Balance) -> Bool:\n        return amount == other.amount\n    pub fn show(self) -> Text:\n        return \"{amount}\"\nvar b = Balance()\nb.add(3)\nprint(\"{b.show()} {b.same(Balance())}\")\n",
        "3 false",
    );
}

#[test]
fn ref_types_are_shared() {
    let conn = "ref type Conn:\n    pub hits = 0\n    pub fn hit(mut self):\n        hits += 1\n    pub fn me(self) -> Conn:\n        return self\n";
    prints(
        &format!(
            "{conn}fn poke(c: Conn):\n    c.hit()\nlet a = Conn()\nlet b = a\npoke(a)\nb.hits += 10\nb.me().hit()\nprint(\"{{a.hits}} {{a == b}} {{a == Conn(hits = 12)}}\")\n"
        ),
        "12 true false",
    );
    prints(
        &format!(
            "{conn}var l = [Conn()]\nfor c in l:\n    c.hit()\n    c.hits += 1\nprint(l[0].hits)\n"
        ),
        "2",
    );
    // An object that holds itself can still be changed through the loop.
    prints(
        "ref type N:\n    pub v = 0\n    pub next: N? = none\nvar a = N()\na.next = a\nif let n = a.next:\n    if let m = n.next:\n        m.v = 4\nprint(a.v)\n",
        "4",
    );
    fails(&format!("{conn}print(Conn())\n"), "E0217");
    fails(
        "ref type T:\n    pub x = 0\n    pub fn f(self):\n        x = 1\n",
        "E0220",
    );
}

const NODE: &str = "ref type Node:\n    pub name: Text\n    pub children: List[Node] = []\n    pub parent: weak Node? = none\n    drop:\n        print(\"drop {name}\")\n";

#[test]
fn drop_runs_at_an_exact_point() {
    prints(
        &format!(
            "{NODE}fn f():\n    let a = Node(name = \"a\")\n    print(\"in\")\nf()\nprint(\"out\")\n"
        ),
        "in|drop a|out",
    );
    prints(
        &format!(
            "{NODE}if true:\n    let a = Node(name = \"a\")\n    print(\"in\")\nprint(\"out\")\n"
        ),
        "in|drop a|out",
    );
    prints(
        &format!(
            "{NODE}var a = Node(name = \"a\")\nlet keep = a\na = Node(name = \"b\")\nprint(\"still\")\n"
        ),
        "still|drop b|drop a",
    );
}

#[test]
fn weak_does_not_keep_alive() {
    prints(
        &format!(
            "{NODE}fn who(n: Node) -> Text:\n    if let p = n.parent:\n        return p.name\n    return \"-\"\nlet child = Node(name = \"c\")\nif true:\n    let root = Node(name = \"r\")\n    child.parent = root\n    root.children.push(child)\n    print(who(child))\nprint(who(child))\n"
        ),
        "r|drop r|-|drop c",
    );
    fails(
        "type V:\n    x = 0\nref type T:\n    w: weak V? = none\n",
        "E0231",
    );
}

#[test]
fn drop_releases_long_chains_in_order() {
    prints(
        "ref type L:\n    pub i: Int\n    pub next: L? = none\n    drop:\n        if i % 25000 == 0: print(i)\nif true:\n    var head: L? = none\n    for i in 0..100000:\n        head = L(i = i, next = head)\nprint(\"end\")\n",
        "75000|50000|25000|0|end",
    );
    // The same without `drop` must not overflow either.
    prints(
        "ref type L:\n    pub next: L? = none\nvar head: L? = none\nfor i in 0..300000:\n    head = L(next = head)\nhead = none\nprint(1)\n",
        "1",
    );
}

#[test]
fn a_failing_method_on_an_object_keeps_its_changes() {
    prints(
        "ref type A:\n    pub n = 0\n    pub fn bad(mut self) fails Text:\n        n += 1\n        fail \"no\"\nlet a = A()\ntry:\n    a.bad()\ncatch e:\n    print(\"{e} {a.n}\")\n",
        "no 1",
    );
}

/// `(type, count)` of the objects a program never freed.
fn leaks(src: &str) -> Vec<(String, usize)> {
    let program = compile(&parse(src).unwrap()).unwrap();
    let report = dryn_vm::run(&program, &mut Vec::new()).unwrap();
    report
        .leaks
        .into_iter()
        .map(|l| (l.class, l.count))
        .collect()
}

#[test]
fn cycles_are_reported() {
    let n = "ref type N:\n    pub next: N? = none\n    pub back: weak N? = none\n    drop:\n        print(\"never\")\n";
    let pair =
        format!("{n}for i in 0..200:\n    let a = N()\n    let b = N(next = a)\n    a.next = b\n");
    assert_eq!(leaks(&pair), [("N".to_owned(), 400)]);
    assert_eq!(
        leaks(&format!("{n}let a = N()\na.next = a\n")),
        [("N".to_owned(), 1)]
    );
    // No false alarms: released objects and `weak` cycles.
    let quiet = "ref type M:\n    pub next: M? = none\n    pub back: weak M? = none\nfor i in 0..200:\n    let a = M()\n    let b = M(next = a)\n    a.back = b\n";
    assert_eq!(leaks(quiet), []);
}
