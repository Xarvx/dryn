// SPDX-License-Identifier: Zlib

//! `dryn export` with the real binary. Any valid executable serves as the template.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::Command;

use dryn_pack::{Payload, Target};
use dryn_vm::{BYTECODE_VERSION, Program};

const PROGRAM: &str = env!("CARGO_BIN_EXE_dryn");

fn dryn(home: &Path, args: &[&str]) -> (bool, String) {
    let mut command = Command::new(PROGRAM);
    let output = command.args(args).env("DRYN_HOME", home).output().unwrap();
    let errors = String::from_utf8(output.stderr).unwrap();
    (output.status.success(), errors)
}

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_same_project_gives_the_same_file() {
    let root = folder("export");
    let home = root.join("home");
    let project = root.join("app");
    std::fs::create_dir_all(project.join("src")).unwrap();
    let source = include_str!("../../../examples/notes/src/main.ds");
    std::fs::write(project.join("src/main.ds"), source).unwrap();
    let manifest = include_str!("../../../examples/notes/dryn.toml");
    std::fs::write(project.join("dryn.toml"), manifest).unwrap();
    let project_text = project.to_str().unwrap();
    let export = || dryn(&home, &["export", "windows", project_text]);

    let (ok, errors) = export();
    assert!(!ok && errors.contains("xtask template"), "{errors}");

    let template = dryn_pack::folder(&home, Target::WindowsX64);
    let program = std::fs::read(PROGRAM).unwrap();
    dryn_pack::seal(
        &template,
        Target::WindowsX64,
        BYTECODE_VERSION,
        &program,
        "MIT",
    )
    .unwrap();
    let result = project.join("build/windows/Bloc de notas.exe");
    let mut files = Vec::new();
    for _ in 0..2 {
        assert_eq!(export(), (true, String::new()));
        files.push(std::fs::read(&result).unwrap());
    }
    assert!(files[0] == files[1]);
    let licenses = project.join("build/windows/THIRD-PARTY-LICENSES.txt");
    assert_eq!(std::fs::read(licenses).unwrap(), b"MIT");

    let payload = Payload::open(Box::new(files.remove(0)), BYTECODE_VERSION).unwrap();
    let about = payload.manifest();
    assert_eq!(about.app_id, "com.example.notes");
    assert_eq!((about.title(), about.name.len()), ("Bloc de notas", 2));
    assert!(about.window.is_some());
    let program = Program::decode(&payload.read("bytecode/app").unwrap()).unwrap();
    assert!(program.app().is_some());
    dryn_vm::verify(&program).unwrap();
    // Nothing says where or by whom it was made, nor its lines.
    let mut stored = program.functions.iter().flat_map(|f| &f.lines);
    assert!(stored.all(|line| *line == 0));
}

#[test]
fn what_is_missing_is_explained() {
    let root = folder("export-wrong");
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ds"), "print(1)\n").unwrap();
    let path = root.to_str().unwrap();
    let export = |manifest: &str| {
        std::fs::write(root.join("dryn.toml"), manifest).unwrap();
        dryn(&root, &["export", "windows", path])
    };
    assert!(export("[app]\nversion = \"1.0\"\n").1.contains("`id`"));
    assert!(export("[app]\nid = \"a.b\"\n").1.contains("`version`"));
    let (ok, errors) = dryn(&root, &["export", "amiga", path]);
    assert!(!ok && errors.contains("amiga"));
}
