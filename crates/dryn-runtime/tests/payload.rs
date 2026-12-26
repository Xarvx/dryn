// SPDX-License-Identifier: Zlib

//! The runtime with an app, as `dryn export` leaves it.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]
// macOS does not run a signed program that has grown. There the app is another file.
#![cfg(not(target_os = "macos"))]

use std::collections::BTreeMap;
use std::process::Command;

use dryn_pack::{AppMeta, Icon, Kind, Manifest};
use dryn_vm::BYTECODE_VERSION;

/// What a console program prints once it is in the runtime, and whether it ends well.
fn run(name: &str, source: &str) -> (bool, String, String) {
    let module = dryn_dscript::parse(source).unwrap();
    let mut program = dryn_dscript::compile(&module).unwrap();
    program.remove_debug();
    let code = program.encode().unwrap();
    let manifest = Manifest {
        app_id: "com.example.test".to_owned(),
        name: BTreeMap::new(),
        version: "1.0.0".to_owned(),
        entry: "main".to_owned(),
        languages: Vec::new(),
        default_language: "en".to_owned(),
        window: None,
        limit: 0,
    };
    let entries = [(Kind::Bytecode, "bytecode/app", code.as_slice())];
    let payload = dryn_pack::write(manifest.clone(), BYTECODE_VERSION, &entries).unwrap();

    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    // A copy keeps the permission to run.
    std::fs::copy(env!("CARGO_BIN_EXE_dryn-runtime"), &path).unwrap();
    let template = std::fs::read(&path).unwrap();
    let meta = AppMeta {
        app: &manifest,
        icon: &Icon::default(),
    };
    let export = if cfg!(windows) {
        dryn_pack::windows
    } else {
        dryn_pack::appimage
    };
    std::fs::write(&path, export(&template, &payload, meta).unwrap()).unwrap();
    let output = Command::new(&path).output().unwrap();
    // Windows may still be looking at it. The next run writes over it.
    let _ = std::fs::remove_file(path);
    let text = |bytes| String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
    let (out, err) = (text(output.stdout), text(output.stderr));
    (output.status.success(), out, err)
}

#[test]
fn the_runtime_runs_the_app_in_it() {
    let source = include_str!("../../../examples/basics.ds");
    let (ok, out, errors) = run("app-basics", source);
    assert!(ok && errors.is_empty(), "{errors}");
    assert_ne!(out, "");
}

#[test]
fn an_error_has_no_line_without_debug_data() {
    let source = "let items = [1]\nlet i = 5\nprint(items[i])\n";
    let (ok, _, errors) = run("app-error", source);
    assert!(!ok);
    assert!(errors.starts_with("error[R"), "{errors}");
    assert!(!errors.contains("line"), "{errors}");
}
