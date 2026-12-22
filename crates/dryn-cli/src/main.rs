// SPDX-License-Identifier: Zlib

//! The `dryn` command line interface.

mod project;

use std::io::Write;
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

fn build(path: &str) -> Result<dryn_vm::Program, String> {
    let src = read(path)?;
    let module = dryn_dscript::parse(&src).map_err(|e| e.to_string())?;
    dryn_dscript::compile(&module).map_err(|e| e.to_string())
}

/// Checks syntax, names and types of each file.
fn check(paths: &[String]) -> ExitCode {
    let mut failed = false;
    for path in paths {
        match build(path) {
            Ok(_) => println!("{path}: ok"),
            Err(e) => {
                eprintln!("{path}: {e}");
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

fn warn_leaks(path: &str, report: &dryn_vm::Report) {
    for leak in &report.leaks {
        let dryn_vm::Leak { class, count, line } = leak;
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

fn run(path: &str) -> ExitCode {
    let result = build(path).and_then(|program| {
        let mut out = std::io::stdout().lock();
        let result = dryn_vm::run(&program, &mut out).map_err(|e| e.to_string());
        let flushed = out.flush().map_err(|e| e.to_string());
        flushed.and(result)
    });
    match result {
        Ok(report) => {
            warn_leaks(path, &report);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Turns project folders (and no argument at all) into their entry file.
fn with_entries(paths: &[String], action: impl FnOnce(&[String]) -> ExitCode) -> ExitCode {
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
            ExitCode::FAILURE
        }
    }
}

fn command(args: &[String]) -> ExitCode {
    match args.split_first() {
        Some((cmd, _)) if cmd == "--version" || cmd == "-V" => {
            println!("dryn {VERSION}");
            ExitCode::SUCCESS
        }
        Some((cmd, [name])) if cmd == "new" => project::new(name),
        Some((cmd, paths)) if cmd == "check" => with_entries(paths, check),
        Some((cmd, paths)) if cmd == "run" && paths.len() <= 1 => {
            with_entries(paths, |files| run(&files[0]))
        }
        Some((cmd, rest)) if cmd == "fmt" => project::fmt(rest),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worker = std::thread::Builder::new()
        .stack_size(COMPILER_STACK)
        .spawn(move || command(&args));
    if let Ok(Ok(code)) = worker.map(std::thread::JoinHandle::join) {
        code
    } else {
        eprintln!("dryn: internal error");
        ExitCode::FAILURE
    }
}
