// SPDX-License-Identifier: Zlib

//! Projects on disk: `dryn new`, finding the entry file and `dryn fmt`.
//!
//! The layout follows section 3 of `docs/tooling-spec.md`. Components do not exist yet, so a
//! new project is a console program that starts at `src/main.ds`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::read;

const MANIFEST: &str = "dryn.toml";
const ENTRY: &str = "src/main.ds";

/// The file to run for `path`: itself, or the entry of the project in that folder.
pub(crate) fn entry(path: &str) -> Result<String, String> {
    let given = Path::new(path);
    if !given.is_dir() {
        return Ok(path.to_owned());
    }
    if !given.join(MANIFEST).is_file() {
        return Err(format!(
            "`{path}` is not a Dryn project: it has no {MANIFEST}"
        ));
    }
    let file = if path == "." {
        PathBuf::from_iter(ENTRY.split('/'))
    } else {
        given
            .components()
            .chain(Path::new(ENTRY).components())
            .collect()
    };
    Ok(file.to_string_lossy().into_owned())
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn create(name: &str) -> io::Result<()> {
    let root = Path::new(name);
    // Fails if the folder exists, so nothing is ever overwritten.
    std::fs::create_dir(root)?;
    std::fs::create_dir(root.join("src"))?;
    let id = name.replace('-', "_").to_ascii_lowercase();
    std::fs::write(
        root.join(MANIFEST),
        format!(
            "[app]\nid = \"com.example.{id}\"\nname = \"{name}\"\nversion = \"0.1.0\"\nentry = \"main\"\n"
        ),
    )?;
    std::fs::write(
        root.join(ENTRY),
        format!("## Entry point of {name}.\n\nprint(\"Hello from {name}\")\n"),
    )?;
    std::fs::write(root.join(".gitignore"), "/build/\n")
}

pub(crate) fn new(name: &str) -> ExitCode {
    if !valid_name(name) {
        eprintln!("dryn: use a name with letters, digits, `_` or `-`, starting with a letter");
        return ExitCode::FAILURE;
    }
    match create(name) {
        Ok(()) => {
            println!("created {name}\n\n  cd {name}\n  dryn run");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("dryn: cannot create `{name}`: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Every `.ds` file under `path`. Links are not followed, so the walk always ends.
fn sources(path: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = std::fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let kind = entry.file_type()?;
        let child = entry.path();
        if kind.is_dir() {
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if !hidden && entry.file_name() != "target" {
                sources(&child, out)?;
            }
        } else if kind.is_file() && child.extension().is_some_and(|e| e == "ds") {
            out.push(child);
        }
    }
    Ok(())
}

/// Formats one file; `true` if it was not already formatted.
fn format_file(path: &Path, check: bool) -> Result<bool, String> {
    let src = read(&path.to_string_lossy())?;
    let formatted = dryn_fmt::format(&src).map_err(|e| e.to_string())?;
    if formatted == src {
        return Ok(false);
    }
    if !check {
        std::fs::write(path, formatted).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// `dryn fmt [--check] [paths]`; with no path, the current project.
pub(crate) fn fmt(args: &[String]) -> ExitCode {
    let check = args.iter().any(|a| a == "--check");
    let mut paths: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--check")
        .collect();
    if let Some(option) = paths.iter().find(|p| p.starts_with('-')) {
        eprintln!("dryn: unknown option `{option}`");
        return ExitCode::from(2);
    }
    if paths.is_empty() {
        if !Path::new(MANIFEST).is_file() {
            eprintln!("dryn: no {MANIFEST} here; name a file or folder");
            return ExitCode::FAILURE;
        }
        paths.push(".");
    }
    let mut files = Vec::new();
    for path in paths {
        let path = Path::new(path);
        if path.is_dir() {
            if let Err(e) = sources(path, &mut files) {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        } else {
            files.push(path.to_path_buf());
        }
    }
    let mut failed = false;
    for file in files {
        match format_file(&file, check) {
            Ok(true) if check => {
                println!("{}: not formatted", file.display());
                failed = true;
            }
            Ok(true) => println!("{}: formatted", file.display()),
            Ok(false) => {}
            Err(e) => {
                eprintln!("{}: {e}", file.display());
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
