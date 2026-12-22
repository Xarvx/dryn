// SPDX-License-Identifier: Zlib

//! Parse errors: a stable code, a position, a message and, when useful, a suggestion.
//!
//! The English texts live here so they can move to the translation catalogs (`docs/i18n-spec.md`).

use std::fmt;

use crate::ast::Pos;
use crate::lexer::{ErrorKind, LexError};

/// Something wrong in the source: an error, or a warning that does not stop the compiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Stable code such as `E0101`. Those of warnings begin with `W`.
    pub code: &'static str,
    /// Where.
    pub pos: Pos,
    /// What is wrong.
    pub message: String,
    /// How to fix it.
    pub help: Option<&'static str>,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = if self.code.starts_with('W') {
            "warning"
        } else {
            "error"
        };
        write!(
            f,
            "{kind}[{}] {}:{}: {}",
            self.code, self.pos.line, self.pos.col, self.message
        )?;
        if let Some(help) = self.help {
            write!(f, "\n  help: {help}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Diagnostic {}

impl From<LexError> for Diagnostic {
    fn from(e: LexError) -> Self {
        use ErrorKind as K;
        let (code, message, help) = match e.kind {
            K::Tab => (
                "E0001",
                "tab character in code",
                Some("indent with 4 spaces"),
            ),
            K::BadIndent => (
                "E0002",
                "indentation is not a multiple of 4 spaces",
                Some("use 4 spaces per level"),
            ),
            K::UnexpectedIndent => (
                "E0003",
                "this line is indented but no block was opened",
                Some("end the previous line with `:`, or remove the indentation"),
            ),
            K::ExpectedIndent => (
                "E0004",
                "a block was opened with `:` but it is empty",
                Some("add an indented line below"),
            ),
            K::InvalidChar => ("E0005", "character that is not part of the language", None),
            K::LoneCarriageReturn => ("E0006", "carriage return without line feed", None),
            K::UnterminatedString => (
                "E0007",
                "text that is never closed",
                Some("add the closing quote"),
            ),
            K::NestingTooDeep => ("E0008", "texts nested too deeply", None),
            K::MismatchedBracket => ("E0009", "closing bracket does not match", None),
            K::UnclosedBracket => ("E0010", "bracket that is never closed", None),
            K::InvalidNumber => ("E0011", "malformed number", None),
            K::UnexpectedEof => ("E0012", "the file ends after an operator", None),
        };
        Self {
            code,
            pos: Pos {
                line: e.line,
                col: e.col,
            },
            message: message.to_owned(),
            help,
        }
    }
}
