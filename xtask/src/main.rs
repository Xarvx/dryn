// SPDX-License-Identifier: Zlib

//! Repository tasks for Dryn.
//!
//! Usage: `cargo xtask docs-sync [--write]` `cargo xtask template [--archive <folder>]`
//! or `cargo xtask cli <folder>`
//!
//! `docs-sync` checks that every canonical (English) document has a Spanish mirror
//! under `docs/es/`, and that the mirror records the current hash of its source.
//!
//! `template` compiles the runtime of this system and puts it where `dryn export` looks for it.
//! With `--archive` it also writes it as one file, ready to publish.
//!
//! `cli <folder>` compiles `dryn` and leaves it there with its licenses, ready to publish.

mod template;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// 64-bit FNV-1a hash, rendered as 16 lowercase hex digits.
///
/// Line endings are normalized to `\n` first so the hash is the same on every platform.
fn fnv1a_hex(text: &str) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    let normalized = text.replace("\r\n", "\n");
    for byte in normalized.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}

/// Builds the header comment a mirror must start with.
fn header_line(source: &str, hash: &str) -> String {
    format!("<!-- source: {source} | hash: {hash} -->")
}

/// Parses `<!-- source: <path> | hash: <hash> -->` into `(path, hash)`.
fn parse_header(line: &str) -> Option<(String, String)> {
    let inner = line
        .trim()
        .strip_prefix("<!--")?
        .strip_suffix("-->")?
        .trim();
    let rest = inner.strip_prefix("source:")?;
    let (source, hash) = rest.split_once("| hash:")?;
    Some((source.trim().to_owned(), hash.trim().to_owned()))
}

/// Removes the mirror header (and one blank line after it) from a mirror's text.
fn strip_header(text: &str) -> &str {
    match text.split_once('\n') {
        Some((first, rest)) if parse_header(first).is_some() => {
            rest.strip_prefix('\n').unwrap_or(rest)
        }
        _ => text,
    }
}

/// Lists the `*.md` files directly inside `dir`, sorted by name.
fn markdown_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    files
}

/// Returns `(source, mirror)` pairs, as paths relative to the repository root.
fn expected_pairs(root: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut pairs = vec![(
        PathBuf::from("CLAUDE.md"),
        PathBuf::from("docs/es/CLAUDE.md"),
    )];
    for dir in ["docs", "docs/decisions", "docs/reports"] {
        for file in markdown_files(&root.join(dir)) {
            if let Some(name) = file.file_name() {
                let mirror = Path::new("docs/es")
                    .join(dir.strip_prefix("docs/").unwrap_or(""))
                    .join(name);
                pairs.push((Path::new(dir).join(name), mirror));
            }
        }
    }
    pairs
}

fn slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Outcome of a `docs-sync` run.
#[derive(Debug, Default, PartialEq, Eq)]
struct Report {
    errors: Vec<String>,
    warnings: Vec<String>,
    stamped: Vec<String>,
}

/// Checks every pair. With `write`, stamps the header of each existing mirror.
fn docs_sync(root: &Path, write: bool) -> Report {
    let mut report = Report::default();
    for (source, mirror) in expected_pairs(root) {
        let (source_name, mirror_name) = (slash(&source), slash(&mirror));
        let Ok(source_text) = fs::read_to_string(root.join(&source)) else {
            report.errors.push(format!("cannot read {source_name}"));
            continue;
        };
        let hash = fnv1a_hex(&source_text);
        let Ok(mirror_text) = fs::read_to_string(root.join(&mirror)) else {
            report.errors.push(format!(
                "missing Spanish mirror: {mirror_name} (source: {source_name})"
            ));
            continue;
        };
        if write {
            let body = strip_header(&mirror_text);
            let stamped = format!("{}\n\n{}", header_line(&source_name, &hash), body);
            if stamped != mirror_text {
                if let Err(err) = fs::write(root.join(&mirror), stamped) {
                    report
                        .errors
                        .push(format!("cannot write {mirror_name}: {err}"));
                    continue;
                }
                report.stamped.push(mirror_name);
            }
            continue;
        }
        let first_line = mirror_text.lines().next().unwrap_or_default();
        match parse_header(first_line) {
            None => report.errors.push(format!(
                "{mirror_name}: first line must be `<!-- source: {source_name} | hash: <hash> -->`"
            )),
            Some((found_source, _)) if found_source != source_name => report.errors.push(format!(
                "{mirror_name}: header names source `{found_source}`, expected `{source_name}`"
            )),
            Some((_, found_hash)) if found_hash != hash => report.warnings.push(format!(
                "{mirror_name}: stale (source {source_name} changed; update the mirror, then run `cargo xtask docs-sync --write`)"
            )),
            Some(_) => {}
        }
    }
    report
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["template"] => return template::template(&repo_root(), None),
        ["template", "--archive", out] => {
            return template::template(&repo_root(), Some(Path::new(out)));
        }
        ["cli", out] => return template::cli(&repo_root(), Path::new(out)),
        _ => {}
    }
    if args.first().map(String::as_str) != Some("docs-sync") {
        eprintln!(
            "usage: cargo xtask docs-sync [--write] | template [--archive <folder>] | cli <folder>"
        );
        return ExitCode::from(2);
    }
    let write = args.iter().any(|a| a == "--write");
    let report = docs_sync(&repo_root(), write);
    for path in &report.stamped {
        println!("stamped {path}");
    }
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    for error in &report.errors {
        eprintln!("error: {error}");
    }
    if report.errors.is_empty() {
        println!("docs-sync: ok ({} warning(s))", report.warnings.len());
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_ignores_line_endings() {
        assert_eq!(fnv1a_hex("a\r\nb"), fnv1a_hex("a\nb"));
    }

    #[test]
    fn hash_matches_known_fnv_vector() {
        // FNV-1a 64 of "a" is af63dc4c8601ec8c.
        assert_eq!(fnv1a_hex("a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn header_round_trips() {
        let line = header_line("docs/roadmap.md", "00ff");
        assert_eq!(
            parse_header(&line),
            Some(("docs/roadmap.md".to_owned(), "00ff".to_owned()))
        );
    }

    #[test]
    fn strip_header_removes_header_and_blank_line() {
        let text = format!("{}\n\n# Title\n", header_line("x.md", "1"));
        assert_eq!(strip_header(&text), "# Title\n");
        assert_eq!(strip_header("# Title\n"), "# Title\n");
    }
}
