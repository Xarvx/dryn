// SPDX-License-Identifier: Zlib

//! The `dryn` command line interface.

use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Largest source file `dryn check` reads, so a wrong path cannot exhaust memory.
const MAX_SOURCE_BYTES: u64 = 4 * 1024 * 1024;

const USAGE: &str = "usage:\n  dryn check <file.ds>...\n  dryn --version";

fn read(path: &str) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_SOURCE_BYTES {
        return Err("the file is larger than 4 MB".to_owned());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

/// Checks the syntax of each file. Name and type checks arrive later in M2.
fn check(paths: &[String]) -> ExitCode {
    let mut failed = false;
    for path in paths {
        match read(path) {
            Ok(src) => match dryn_dscript::parse(&src) {
                Ok(_) => println!("{path}: syntax ok"),
                Err(e) => {
                    eprintln!("{path}: {e}");
                    failed = true;
                }
            },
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((cmd, _)) if cmd == "--version" || cmd == "-V" => {
            println!("dryn {VERSION}");
            ExitCode::SUCCESS
        }
        Some((cmd, paths)) if cmd == "check" && !paths.is_empty() => check(paths),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
