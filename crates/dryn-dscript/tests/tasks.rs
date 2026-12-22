// SPDX-License-Identifier: Zlib

//! `async`, `await`, `spawn` and the module `files`, without a window.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use dryn_dscript::{compile_program, parse, to_source};
use dryn_vm::{Instr, Program, verify};

fn build(src: &str) -> Result<Program, &'static str> {
    let module = parse(src).map_err(|e| e.code)?;
    // The formatter keeps the program as it is.
    assert_eq!(to_source(&module), src);
    compile_program("main", module, None, |_| Err("no such file".to_owned()))
        .map(|c| c.program)
        .map_err(|e| e.diagnostic.code)
}

/// What a program without a window prints, or its error.
fn run(src: &str) -> Result<String, &'static str> {
    let mut out = Vec::new();
    dryn_vm::run(&build(src)?, &mut out).map_err(|e| e.code)?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn tasks_run_when_the_rest_ends() {
    let src = "async fn double(n: Int) -> Int:
    return n * 2

async fn show(n: Int):
    print(await double(n))

fn plain(n: Int):
    spawn:
        print(\"plain {n}\")

ref type Box:
    n = 1
    pub fn grow(mut self):
        spawn:
            n = await double(n) + 1
            print(n)

let b = Box()
b.grow()
spawn show(4)
plain(7)
print(\"first\")
";
    assert_eq!(run(src).unwrap(), "first\n3\n8\nplain 7\n");
}

#[test]
fn waiting_has_its_place() {
    let f = "async fn f() -> Int:\n    return 1\n\n";
    let g = "fn g() -> Int:\n    return 1\n\n";
    for (src, code) in [
        (format!("{f}print(f())\n"), "E0502"),
        (format!("{f}f()\n"), "E0502"),
        (format!("{f}print(await f())\n"), "E0503"),
        (format!("{f}fn h():\n    await f()\n"), "E0503"),
        (format!("{g}async fn h():\n    print(await g())\n"), "E0501"),
        (format!("{g}spawn g()\n"), "E0501"),
        ("async fn h():\n    await 3\n".to_owned(), "E0215"),
        ("spawn 3\n".to_owned(), "E0501"),
        // The `await` belongs to the call outside, not to the one inside.
        (
            format!("{f}{g}async fn h():\n    print([await g(), f()])\n"),
            "E0501",
        ),
        ("var n = 1\nspawn:\n    n = 2\n".to_owned(), "E0220"),
    ] {
        assert_eq!(build(&src).err(), Some(code), "{src}");
    }
}

#[test]
fn the_errors_of_a_task_are_handled_inside() {
    let import = "import files\n";
    let save =
        "async fn save() fails files.FileError:\n    try await files.write_text(\"a\", \"b\")\n\n";
    for (src, code) in [
        (format!("{import}\n{save}spawn save()\n"), "E0226"),
        (
            format!("{import}\n{save}spawn:\n    try await save()\n"),
            "E0229",
        ),
        (
            format!("{import}\n{save}spawn:\n    await save()\n"),
            "E0226",
        ),
        (format!("{import}files.read_text(\"a\")\n"), "E0502"),
        (
            format!("{import}spawn:\n    await files.nothing()\n"),
            "E0305",
        ),
    ] {
        assert_eq!(build(&src).err(), Some(code), "{src}");
    }
    let good = format!(
        "{import}\n{save}spawn:\n    try:\n        await save()\n    catch e:\n        print(e.message)\n"
    );
    // Without a window nobody can answer.
    assert_eq!(run(&good), Err("R0008"));
}

#[test]
fn the_verifier_only_lets_tasks_wait() {
    let src = "async fn f() -> Int:\n    return 1\n\nspawn:\n    print(await f())\n";
    let good = build(src).unwrap();
    assert_eq!(verify(&good), Ok(()));
    let reason = |change: &dyn Fn(&mut Program)| {
        let mut p = good.clone();
        change(&mut p);
        verify(&p).map_err(|e| e.reason)
    };
    let spawn = good
        .functions
        .iter()
        .position(|f| f.name == "spawn")
        .unwrap();
    assert_eq!(
        reason(&|p| p.functions[spawn].is_async = false),
        Err("bad task")
    );
    assert_eq!(
        reason(&|p| p.functions[0].is_async = true),
        Err("bad entry function")
    );
    let call = good.functions[spawn]
        .code
        .iter()
        .find(|i| matches!(i, Instr::Call { .. }));
    let call = call.unwrap().clone();
    assert_eq!(
        reason(&|p| {
            p.functions[0].code[0] = call.clone();
            p.functions[0].registers = 9;
        }),
        Err("waiting outside a task")
    );
}
