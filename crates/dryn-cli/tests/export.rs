// SPDX-License-Identifier: Zlib

//! `dryn export` with the real binary. It serves as the template of its own system.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]
// macOS is not a target yet.
#![cfg(any(windows, target_os = "linux"))]

use std::path::{Path, PathBuf};
use std::process::Command;

use dryn_pack::{Payload, Target};
use dryn_vm::{BYTECODE_VERSION, Program};

const PROGRAM: &str = env!("CARGO_BIN_EXE_dryn");

/// What this system exports to: its name, and the ending of its files.
#[cfg(windows)]
const OWN: (Target, &str, &str) = (Target::WindowsX64, "windows", "exe");
#[cfg(target_os = "linux")]
const OWN: (Target, &str, &str) = (Target::LinuxX64, "linux", "AppImage");

fn dryn(home: &Path, args: &[&str]) -> (bool, String) {
    let mut command = Command::new(PROGRAM);
    // Tests never reach the network: nobody answers at this proxy.
    command.env("HTTPS_PROXY", "http://127.0.0.1:9");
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
    let (target, system, ending) = OWN;
    let export = || dryn(&home, &["export", system, project_text]);

    let (ok, errors) = export();
    assert!(!ok && errors.contains("check the connection"), "{errors}");
    assert!(!home.exists());

    let template = dryn_pack::folder(&home, target);
    let program = std::fs::read(PROGRAM).unwrap();
    dryn_pack::seal(&template, target, BYTECODE_VERSION, &program, "MIT").unwrap();
    let build = project.join("build").join(system);
    let result = build.join(format!("Bloc de notas.{ending}"));
    let mut files = Vec::new();
    for _ in 0..2 {
        assert_eq!(export(), (true, String::new()));
        files.push(std::fs::read(&result).unwrap());
    }
    assert!(files[0] == files[1]);
    // Naming an icon changes the file, and it must be there.
    let named = manifest.replace("[app]", "[app]\nicon = \"assets/icon.png\"");
    std::fs::write(project.join("dryn.toml"), named).unwrap();
    let (ok, errors) = export();
    assert!(!ok && errors.contains("icon.png"), "{errors}");
    std::fs::create_dir(project.join("assets")).unwrap();
    let icon = include_bytes!("../../dryn-ui/tests/images/buttons.png");
    std::fs::write(project.join("assets/icon.png"), icon).unwrap();
    let (ok, errors) = export();
    assert!(!ok && errors.contains("square"), "{errors}");
    let icon = include_bytes!("../../dryn-pack/assets/app.png");
    std::fs::write(project.join("assets/icon.png"), icon).unwrap();
    assert_eq!(export(), (true, String::new()));
    let licenses = build.join("THIRD-PARTY-LICENSES.txt");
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
fn a_payload_can_be_built_and_inspected() {
    let root = folder("build");
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ds"), "print(1)\n").unwrap();
    // The name tries to clear the terminal.
    let manifest = "[app]\nid = \"a.b\"\nversion = \"1.2.3\"\nname = \"x\\u001b[2J\"\n";
    std::fs::write(root.join("dryn.toml"), manifest).unwrap();
    let path = root.to_str().unwrap();
    assert_eq!(dryn(&root, &["build", path]), (true, String::new()));
    let file = root.join("build/x_[2J.dpk");
    let inspect = || {
        let mut command = Command::new(PROGRAM);
        let output = command.arg("inspect").arg(&file).output().unwrap();
        let text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
        (output.status.success(), text)
    };
    let (ok, text) = inspect();
    assert!(ok && !text.contains('\u{1b}'), "{text}");
    for part in ["a.b", "1.2.3", "console", "bytecode/app"] {
        assert!(text.contains(part), "{text}");
    }
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[70] ^= 1;
    std::fs::write(&file, bytes).unwrap();
    let (ok, text) = inspect();
    assert!(!ok && text.contains("damaged"), "{text}");
}

/// A program for Linux can be prepared in any system, and the other way round it would need a real
/// one for Windows.
#[test]
fn an_app_for_linux_does_not_need_linux() {
    let root = folder("export-linux");
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ds"), "print(1)\n").unwrap();
    let manifest = "[app]\nid = \"com.example.one\"\nversion = \"1.2.3\"\nname = \"One\"\n";
    std::fs::write(root.join("dryn.toml"), manifest).unwrap();
    // The smallest one: a header that says that a list of sections follows, with nothing in it.
    let mut program = vec![0; 128];
    program[..6].copy_from_slice(b"\x7fELF\x02\x01");
    (program[0x28], program[0x3a], program[0x3c]) = (64, 64, 1);
    let target = Target::LinuxX64;
    let template = dryn_pack::folder(&root, target);
    dryn_pack::seal(&template, target, BYTECODE_VERSION, &program, "MIT").unwrap();

    let path = root.to_str().unwrap();
    assert_eq!(
        dryn(&root, &["export", "linux", path]),
        (true, String::new())
    );
    let file = root.join("build/linux/One.AppImage");
    let output = Command::new(PROGRAM).arg("inspect").arg(&file).output();
    let text = String::from_utf8(output.unwrap().stdout).unwrap();
    assert!(text.contains("com.example.one"), "{text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
}

#[test]
fn what_is_missing_is_explained() {
    let root = folder("export-wrong");
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ds"), "print(1)\n").unwrap();
    let path = root.to_str().unwrap();
    let export = |manifest: &str| {
        std::fs::write(root.join("dryn.toml"), manifest).unwrap();
        dryn(&root, &["export", OWN.1, path])
    };
    assert!(export("[app]\nversion = \"1.0\"\n").1.contains("`id`"));
    assert!(export("[app]\nid = \"a.b\"\n").1.contains("`version`"));
    for id in ["a", "a..b", "a.b/c", "a.1b", "a.\u{f1}", ""] {
        let errors = export(&format!("[app]\nid = \"{id}\"\nversion = \"1.0\"\n")).1;
        assert!(errors.contains("com.example.notes"), "{id}: {errors}");
    }
    let (ok, errors) = dryn(&root, &["export", "amiga", path]);
    assert!(!ok && errors.contains("amiga"));
}
