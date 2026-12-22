// SPDX-License-Identifier: Zlib

//! A program made of several files: finds what is imported and compiles it together.
//!
//! Reading files is left to the caller, so the library does no input or output.

use std::collections::VecDeque;

use dryn_vm::Program;

use crate::ast::{Module, StmtKind};
use crate::compiler::{Unit, compile_units};
use crate::error::Diagnostic;
use crate::parser::parse;

/// The modules that come with the language.
const STANDARD: &[(&str, &str)] = &[("files", include_str!("std/files.ds"))];

/// Most files one program may have.
const MAX_FILES: usize = 1024;

/// An error or a warning, and the module it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    /// Dotted module name.
    pub file: String,
    /// What is wrong.
    pub diagnostic: Diagnostic,
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.diagnostic)
    }
}

impl std::error::Error for FileError {}

/// A program that compiled.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    /// The bytecode.
    pub program: Program,
    /// What should be better but does not stop it, in the order it was found.
    pub warnings: Vec<FileError>,
}

/// Compiles `entry`, named `entry_name`, and every module it imports, directly or not.
///
/// `component` names the component of the entry file that is the app. Without it, the app is
/// the only `pub component` of that file, if there is one.
///
/// `load` returns the source of a module given its dotted name, or why it cannot.
///
/// # Errors
///
/// Returns the first error found, with the module it is in.
pub fn compile_program(
    entry_name: &str,
    entry: Module,
    component: Option<&str>,
    mut load: impl FnMut(&str) -> Result<String, String>,
) -> Result<Compiled, FileError> {
    let mut files: Vec<(String, Module, bool)> = vec![(entry_name.to_owned(), entry, false)];
    let mut waiting = VecDeque::from([0]);
    while let Some(from) = waiting.pop_front() {
        let imports: Vec<(String, _)> = files[from]
            .1
            .body
            .iter()
            .filter_map(|s| match &s.kind {
                StmtKind::Import { path, .. } | StmtKind::FromImport { path, .. } => {
                    Some((path.clone(), s.pos))
                }
                _ => None,
            })
            .collect();
        for (path, pos) in imports {
            if files.iter().any(|(name, ..)| *name == path) {
                continue;
            }
            let failed = |code, message| FileError {
                file: files[from].0.clone(),
                diagnostic: Diagnostic {
                    code,
                    pos,
                    message,
                    help: None,
                },
            };
            if files.len() >= MAX_FILES {
                return Err(failed("E0307", "too many files".to_owned()));
            }
            // These names are taken: a file of the project cannot replace them.
            let standard = STANDARD.iter().find(|(name, _)| *name == path);
            let source = match standard {
                Some((_, source)) => (*source).to_owned(),
                None => load(&path)
                    .map_err(|why| failed("E0300", format!("cannot import `{path}`: {why}")))?,
            };
            let module = parse(&source).map_err(|diagnostic| FileError {
                file: path.clone(),
                diagnostic,
            })?;
            waiting.push_back(files.len());
            files.push((path, module, standard.is_some()));
        }
    }
    let units: Vec<Unit<'_>> = files
        .iter()
        .map(|(name, module, native)| Unit {
            name,
            module,
            native: *native,
        })
        .collect();
    let place = |(index, diagnostic): (usize, Diagnostic)| FileError {
        file: files[index].0.clone(),
        diagnostic,
    };
    let (program, warnings) = compile_units(&units, component).map_err(place)?;
    Ok(Compiled {
        program,
        warnings: warnings.into_iter().map(place).collect(),
    })
}
