// SPDX-License-Identifier: Zlib

//! Official DScript formatter.
//!
//! It only changes the space between tokens and the number of blank lines. Line breaks,
//! indentation, comments and literals stay as written, so formatting cannot change what a
//! program means. The result is checked against the original before it is returned.
//!
//! Style: one space around binary operators and `=`, after `,` and `:`; none inside brackets,
//! around `.` and `..`; at most one blank line; `LF` line ends; two spaces before a comment
//! (more are kept, so aligned comments stay aligned).

use dryn_dscript::Diagnostic;
use dryn_dscript::lexer::{Kind, Token, lex};

/// Why a file could not be formatted.
#[derive(Debug)]
pub enum FormatError {
    /// The source has a syntax error.
    Syntax(Diagnostic),
    /// The formatter would have changed the program. This is a bug in the formatter.
    Changed,
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(e) => write!(f, "{e}"),
            Self::Changed => f.write_str("formatter bug: the result differs; file left as it was"),
        }
    }
}

impl std::error::Error for FormatError {}

fn is_layout(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Newline | Kind::Indent | Kind::Dedent | Kind::Eof
    )
}

/// Formats a whole file.
///
/// # Errors
///
/// Returns [`FormatError::Syntax`] if the file does not parse.
pub fn format(src: &str) -> Result<String, FormatError> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    dryn_dscript::parse(src).map_err(FormatError::Syntax)?;
    let tokens = lex(src).map_err(|e| FormatError::Syntax(e.into()))?;

    let mut out = String::with_capacity(src.len());
    let mut before: Option<Token> = None;
    let mut prev: Option<Token> = None;
    for &t in tokens.iter().filter(|t| !is_layout(t.kind)) {
        let text = &src[t.start..t.end];
        let gap = &src[prev.map_or(0, |p| p.end)..t.start];
        if let Some((_, indent)) = gap.rsplit_once('\n') {
            if prev.is_some() {
                let breaks = gap.matches('\n').count().min(2);
                out.extend(std::iter::repeat_n('\n', breaks));
            }
            out.push_str(indent);
        } else if let Some(p) = prev {
            if matches!(t.kind, Kind::Comment | Kind::DocComment) {
                let spaces = gap.len().max(2);
                out.extend(std::iter::repeat_n(' ', spaces));
            } else if space_between(src, before, p, t) {
                out.push(' ');
            }
        } else {
            out.push_str(gap);
        }
        if matches!(t.kind, Kind::Comment | Kind::DocComment) {
            push_comment(&mut out, text);
        } else {
            out.push_str(text);
        }
        before = prev;
        prev = Some(t);
    }
    if !out.is_empty() {
        out.push('\n');
    }
    if same_program(src, &out) {
        Ok(out)
    } else {
        Err(FormatError::Changed)
    }
}

/// `#note` becomes `# note`; trailing blanks go away.
fn push_comment(out: &mut String, text: &str) {
    let text = text.trim_end();
    let marks = text.len() - text.trim_start_matches('#').len();
    let (head, body) = text.split_at(marks);
    out.push_str(head);
    if body.starts_with(char::is_alphanumeric) {
        out.push(' ');
    }
    out.push_str(body);
}

/// Whether two tokens on one line are separated by a space. `before` precedes `prev`.
fn space_between(src: &str, before: Option<Token>, prev: Token, next: Token) -> bool {
    let a = &src[prev.start..prev.end];
    let b = &src[next.start..next.end];
    if matches!(prev.kind, Kind::Punct("(" | "[" | "{" | "." | ".."))
        || matches!(
            next.kind,
            Kind::Punct(")" | "]" | "}" | "," | ":" | "." | ".." | "?")
        )
    {
        return false;
    }
    // A call, an index, a type argument, `fn(...)` or `pub(pkg)`.
    if matches!(b, "(" | "[")
        && (prev.kind == Kind::Ident || matches!(a, ")" | "]" | "self" | "fn" | "pub"))
    {
        return false;
    }
    // A minus sign that negates sticks to its number.
    if a == "-" && prev.line == next.line {
        let negates = before.is_none_or(|t| {
            t.line != prev.line
                || matches!(t.kind, Kind::Keyword(k) if !matches!(k, "true" | "false" | "none" | "self"))
                || matches!(t.kind, Kind::Punct(p) if !matches!(p, ")" | "]" | "}" | "?"))
        });
        return !negates;
    }
    true
}

/// The same tokens in the same block structure, ignoring the space inside comments.
fn same_program(a: &str, b: &str) -> bool {
    let (Ok(x), Ok(y)) = (lex(a), lex(b)) else {
        return false;
    };
    let text = |src: &str, t: &Token| {
        if is_layout(t.kind) {
            String::new()
        } else if matches!(t.kind, Kind::Comment | Kind::DocComment) {
            src[t.start..t.end].split_whitespace().collect()
        } else {
            src[t.start..t.end].to_owned()
        }
    };
    x.len() == y.len()
        && x.iter()
            .zip(&y)
            .all(|(s, t)| s.kind == t.kind && text(a, s) == text(b, t))
}
