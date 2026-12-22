// SPDX-License-Identifier: Zlib

//! The `dryn` command line interface.

mod project;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Largest source file that is read, so a wrong path cannot exhaust memory.
const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;

/// The parser and compiler are recursive; this covers the deepest code the parser accepts.
const COMPILER_STACK: usize = 64 * 1024 * 1024;

const USAGE: &str = "usage:
  dryn new <name>
  dryn run [file.ds | project]
  dryn check [file.ds | project]...
  dryn fmt [--check] [file.ds | folder]...
  dryn --version";

fn read(path: &str) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_SOURCE_BYTES {
        return Err("the file is larger than 4 MB".to_owned());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

/// The file of module `a.b` next to the entry file: `a/b.ds`.
fn module_path(root: &Path, module: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    path.extend(module.split('.'));
    path.set_extension("ds");
    path
}

/// Reads an imported module. Names must match exactly, even where the system ignores case,
/// so that a program behaves the same everywhere.
fn load_module(root: &Path, module: &str) -> Result<String, String> {
    let mut dir = root.to_path_buf();
    let mut parts = module.split('.').peekable();
    while let Some(part) = parts.next() {
        let wanted = if parts.peek().is_some() {
            part.to_owned()
        } else {
            format!("{part}.ds")
        };
        let listed = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir.as_path()
        };
        let found = std::fs::read_dir(listed)
            .map_err(|e| e.to_string())?
            .any(|entry| entry.is_ok_and(|e| e.file_name() == *wanted));
        if !found {
            return Err(format!("there is no `{}`", dir.join(&wanted).display()));
        }
        dir.push(wanted);
    }
    read(&dir.to_string_lossy())
}

/// A compiled program and the path of each of its files.
struct Built {
    program: dryn_vm::Program,
    files: Vec<String>,
}

impl Built {
    fn file(&self, index: u32) -> &str {
        self.files.get(index as usize).map_or("?", String::as_str)
    }
}

/// Parses and compiles a file and what it imports. The error says which file it is in.
fn build(path: &str) -> Result<Built, String> {
    let src = read(path).map_err(|e| format!("{path}: {e}"))?;
    let entry = dryn_dscript::parse(&src).map_err(|e| format!("{path}: {e}"))?;
    let file = Path::new(path);
    let root = file.parent().unwrap_or_else(|| Path::new(""));
    let name = file
        .file_stem()
        .map_or_else(|| "main".to_owned(), |s| s.to_string_lossy().into_owned());
    let shown = |module: &str| {
        if module == name {
            path.to_owned()
        } else {
            module_path(root, module).to_string_lossy().into_owned()
        }
    };
    let program = dryn_dscript::compile_program(&name, entry, |module| load_module(root, module))
        .map_err(|e| format!("{}: {e}", shown(&e.file)))?;
    let files = program.files.iter().map(|m| shown(m)).collect();
    Ok(Built { program, files })
}

/// Checks syntax, names and types of each file.
fn check(paths: &[String]) -> ExitCode {
    let mut failed = false;
    for path in paths {
        match build(path) {
            Ok(_) => println!("{path}: ok"),
            Err(e) => {
                eprintln!("{e}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn warn_leaks(built: &Built, report: &dryn_vm::Report) {
    for leak in &report.leaks {
        let dryn_vm::Leak {
            class,
            count,
            file,
            line,
        } = leak;
        let path = built.file(*file);
        let what = if *count == 1 {
            "object was"
        } else {
            "objects were"
        };
        eprintln!(
            "{path}: warning[W0001] line {line}: {count} `{class}` {what} never freed\n  \
             help: they hold each other in a cycle; make one of those references `weak`"
        );
    }
}

/// What is left to do once a command has run.
enum Outcome {
    Done(ExitCode),
    /// A program with a component: its window belongs to the main thread.
    Open(Box<Built>),
}

fn run(path: &str) -> Outcome {
    match build(path) {
        Ok(built) if built.program.component.is_some() => Outcome::Open(Box::new(built)),
        Ok(built) => Outcome::Done(run_console(path, &built)),
        Err(e) => {
            eprintln!("{e}");
            Outcome::Done(ExitCode::FAILURE)
        }
    }
}

/// The window title: the file name, or the folder of a project.
fn title(path: &str) -> String {
    let path = Path::new(path);
    let name = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned());
    let project = path
        .ends_with(project::ENTRY)
        .then(|| std::path::absolute(path).ok())
        .flatten()
        .and_then(|p| p.ancestors().nth(2).and_then(name));
    project.or_else(|| name(path)).unwrap_or_default()
}

/// Shows the app and waits until its window closes.
fn open(built: &Built) -> ExitCode {
    let options = dryn_platform::Options {
        title: title(built.file(0)),
        width: 800,
        height: 600,
        force_cpu: false,
    };
    let out = Box::new(std::io::stdout());
    match dryn_runtime::run(built.program.clone(), options, out) {
        Ok(report) => {
            warn_leaks(built, &report);
            ExitCode::SUCCESS
        }
        Err(dryn_runtime::AppError::Program(e)) => {
            eprintln!("{}: {e}", built.file(e.file));
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("dryn: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_console(path: &str, built: &Built) -> ExitCode {
    let mut out = std::io::stdout().lock();
    let result = dryn_vm::run(&built.program, &mut out);
    if let Err(e) = out.flush() {
        eprintln!("{path}: cannot write the output: {e}");
        return ExitCode::FAILURE;
    }
    match result {
        Ok(report) => {
            warn_leaks(built, &report);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", built.file(e.file));
            ExitCode::FAILURE
        }
    }
}

/// Turns project folders (and no argument at all) into their entry file.
fn with_entries(paths: &[String], action: impl FnOnce(&[String]) -> Outcome) -> Outcome {
    let paths = if paths.is_empty() {
        vec![".".to_owned()]
    } else {
        paths.to_vec()
    };
    match paths
        .iter()
        .map(|p| project::entry(p))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(files) => action(&files),
        Err(e) => {
            eprintln!("dryn: {e}");
            Outcome::Done(ExitCode::FAILURE)
        }
    }
}

fn command(args: &[String]) -> Outcome {
    Outcome::Done(match args.split_first() {
        Some((cmd, _)) if cmd == "--version" || cmd == "-V" => {
            println!("dryn {VERSION}");
            ExitCode::SUCCESS
        }
        Some((cmd, [name])) if cmd == "new" => project::new(name),
        Some((cmd, paths)) if cmd == "check" => {
            return with_entries(paths, |files| Outcome::Done(check(files)));
        }
        Some((cmd, paths)) if cmd == "run" && paths.len() <= 1 => {
            return with_entries(paths, |files| run(&files[0]));
        }
        Some((cmd, rest)) if cmd == "fmt" => project::fmt(rest),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worker = std::thread::Builder::new()
        .stack_size(COMPILER_STACK)
        .spawn(move || command(&args));
    match worker.map(std::thread::JoinHandle::join) {
        Ok(Ok(Outcome::Done(code))) => code,
        Ok(Ok(Outcome::Open(built))) => open(&built),
        _ => {
            eprintln!("dryn: internal error");
            ExitCode::FAILURE
        }
    }
}
