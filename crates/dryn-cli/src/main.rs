// SPDX-License-Identifier: Zlib

//! The `dryn` command line interface.

mod download;
mod export;
mod project;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dryn_pack::Icon;
use project::{App, Entry};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Largest source file that is read, so a wrong path cannot exhaust memory.
const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;

/// The parser and compiler are recursive; this covers the deepest code the parser accepts.
const COMPILER_STACK: usize = 64 * 1024 * 1024;

/// Size of the window of an app, in logical pixels.
const WINDOW: (u32, u32) = (800, 600);

/// Size of its icon under `dryn run`. The system makes it smaller where it needs to.
const ICON_SIDE: u32 = 48;

const USAGE: &str = "usage:
  dryn new <name>
  dryn run [file.ds | project]
  dryn check [file.ds | project]...
  dryn fmt [--check] [file.ds | folder]...
  dryn build [project]
  dryn export <windows | linux> [project]
  dryn inspect <file.dpk | exported app>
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
    title: String,
    id: Option<String>,
}

impl Built {
    fn file(&self, index: u32) -> &str {
        self.files.get(index as usize).map_or("?", String::as_str)
    }
}

/// Parses and compiles a file and what it imports, and shows the warnings. The error says
/// which file it is in.
fn build(entry: &Entry) -> Result<Built, String> {
    let path = &entry.path;
    let src = read(path).map_err(|e| format!("{path}: {e}"))?;
    let module = dryn_dscript::parse(&src).map_err(|e| format!("{path}: {e}"))?;
    let root = &entry.root;
    let shown = |module: &str| {
        if module == entry.module {
            path.clone()
        } else {
            module_path(root, module).to_string_lossy().into_owned()
        }
    };
    let app = entry.component.as_deref();
    let compiled = dryn_dscript::compile_program(&entry.module, module, app, |module| {
        load_module(root, module)
    })
    .map_err(|e| format!("{}: {e}", shown(&e.file)))?;
    for warning in &compiled.warnings {
        eprintln!("{}: {warning}", shown(&warning.file));
    }
    let program = compiled.program;
    let files = program.files.iter().map(|m| shown(m)).collect();
    Ok(Built {
        program,
        files,
        title: entry.title.clone(),
        id: entry.app.as_ref().and_then(|app| app.id.clone()),
    })
}

/// Checks syntax, names and types of each file.
fn check(entries: &[Entry]) -> ExitCode {
    let mut failed = false;
    for entry in entries {
        match build(entry) {
            Ok(_) => println!("{}: ok", entry.path),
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
    Open(Box<Built>, Icon),
}

fn run(entry: &Entry) -> Outcome {
    match build(entry) {
        Ok(built) if built.program.app.is_some() => {
            match entry
                .app
                .as_ref()
                .map_or_else(|| Ok(Icon::default()), App::icon)
            {
                Ok(icon) => Outcome::Open(Box::new(built), icon),
                Err(e) => {
                    eprintln!("{e}");
                    Outcome::Done(ExitCode::FAILURE)
                }
            }
        }
        Ok(built) => Outcome::Done(run_console(&entry.path, &built)),
        Err(e) => {
            eprintln!("{e}");
            Outcome::Done(ExitCode::FAILURE)
        }
    }
}

/// Shows the app and waits until its window closes.
fn open(built: &Built, icon: &Icon) -> ExitCode {
    let options = dryn_platform::Options {
        id: built.id.clone(),
        title: built.title.clone(),
        width: WINDOW.0,
        height: WINDOW.1,
        force_cpu: false,
        icon: Some(dryn_platform::Icon {
            side: ICON_SIDE,
            pixels: icon.resized(ICON_SIDE),
        }),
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
fn with_entries(paths: &[String], action: impl FnOnce(&[Entry]) -> Outcome) -> Outcome {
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
        Some((cmd, [target, project @ ..])) if cmd == "export" && project.len() <= 1 => {
            export::export(target, project.first().map_or(".", String::as_str))
        }
        Some((cmd, project)) if cmd == "build" && project.len() <= 1 => {
            export::build(project.first().map_or(".", String::as_str))
        }
        Some((cmd, [file])) if cmd == "inspect" => export::inspect(file),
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
        Ok(Ok(Outcome::Open(built, icon))) => open(&built, &icon),
        _ => {
            eprintln!("dryn: internal error");
            ExitCode::FAILURE
        }
    }
}
