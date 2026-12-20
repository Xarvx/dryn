// SPDX-License-Identifier: Zlib

//! Prototype V2: lexer for DScript with `INDENT`, `DEDENT` and `:` blocks.
//!
//! Rules implemented (from `docs/dscript-spec.md`, section 2, plus the decisions listed in the
//! V2 report):
//!
//! * Indentation is 4 spaces per level. A tab in code is an error.
//! * A logical line that ends in `:` (ignoring a trailing comment) opens a block; the next
//!   logical line must be exactly one level deeper.
//! * A line that does not open a block cannot be followed by a deeper line.
//! * Newlines inside `()`, `[]`, `{}` do not end the statement.
//! * A line ending in `,`, `+`, `and` or `or` continues on the next line.
//! * Blank lines and comment-only lines never affect layout.
//! * Strings may contain `{expr}` interpolations, which may contain nested strings.

use std::fmt;

/// Maximum nesting of strings inside interpolations, so hostile input cannot overflow the stack.
pub const MAX_STRING_NESTING: u32 = 64;

/// Spaces per indentation level.
pub const INDENT_WIDTH: usize = 4;

const KEYWORDS: &[&str] = &[
    "let", "var", "const", "if", "elif", "else", "for", "in", "while", "match", "fn", "return",
    "type", "ref", "enum", "choice", "pub", "self", "mut", "drop", "import", "from", "as", "try",
    "catch", "fail", "fails", "async", "await", "spawn", "offload", "shared", "component", "state",
    "view", "prop", "on", "watch", "extern", "break", "continue", "and", "or", "true", "false",
    "none", "weak",
];

// Longest first so that `..` wins over `.`, `->` over `-`, and so on.
const PUNCT: &[&str] = &[
    "..", "->", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "+", "-", "*", "/", "%", "=",
    "<", ">", "(", ")", "[", "]", "{", "}", ".", ",", ":", "?",
];

/// Kind of a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Identifier (ASCII letters, digits and `_`).
    Ident,
    /// Reserved word.
    Keyword(&'static str),
    /// Integer literal, with optional `_` separators.
    Int,
    /// Float literal (digits, `.`, digits).
    Float,
    /// Text literal `"..."` or `"""..."""` (raw source, including interpolations).
    Str,
    /// Translatable literal `t"..."`.
    TStr,
    /// Bytes literal `b"..."`.
    Bytes,
    /// Operator or punctuation.
    Punct(&'static str),
    /// End of a logical line.
    Newline,
    /// One level deeper.
    Indent,
    /// One level shallower.
    Dedent,
    /// `# comment` (does not affect layout).
    Comment,
    /// `## doc comment` (does not affect layout).
    DocComment,
    /// End of input.
    Eof,
}

/// A token with its byte span and 1-based position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// What the token is.
    pub kind: Kind,
    /// Start byte offset.
    pub start: usize,
    /// End byte offset (exclusive).
    pub end: usize,
    /// 1-based line.
    pub line: u32,
    /// 1-based column, counted in bytes.
    pub col: u32,
}

/// Why lexing failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// A tab character in code.
    Tab,
    /// Indentation that is not a multiple of 4 spaces.
    BadIndent,
    /// A deeper line where no block was opened.
    UnexpectedIndent,
    /// A block was opened with `:` but no deeper line follows.
    ExpectedIndent,
    /// Character that is not part of the language.
    InvalidChar,
    /// A `\r` that is not followed by `\n`.
    LoneCarriageReturn,
    /// A string that is not closed.
    UnterminatedString,
    /// Strings nested deeper than [`MAX_STRING_NESTING`].
    NestingTooDeep,
    /// Closing bracket that does not match.
    MismatchedBracket,
    /// Opening bracket never closed.
    UnclosedBracket,
    /// Malformed number.
    InvalidNumber,
    /// Input ended right after a continuation operator.
    UnexpectedEof,
}

/// A lexing error with position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    /// Error class.
    pub kind: ErrorKind,
    /// 1-based line.
    pub line: u32,
    /// 1-based column in bytes.
    pub col: u32,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at {}:{}", self.kind, self.line, self.col)
    }
}

impl std::error::Error for LexError {}

struct Lexer<'a> {
    src: &'a [u8],
    text: &'a str,
    i: usize,
    line: u32,
    line_start: usize,
    tokens: Vec<Token>,
    levels: Vec<()>, // one entry per open indentation level beyond the base
    brackets: Vec<(u8, u32, u32)>,
    last_sig: Option<Kind>,
    opened_block: bool,
}

type Res<T> = Result<T, LexError>;

impl<'a> Lexer<'a> {
    fn err<T>(&self, kind: ErrorKind, at: usize) -> Res<T> {
        let col = u32::try_from(at.saturating_sub(self.line_start) + 1).unwrap_or(u32::MAX);
        Err(LexError { kind, line: self.line, col })
    }

    fn push(&mut self, kind: Kind, start: usize, end: usize, line: u32, line_start: usize) {
        let col = u32::try_from(start.saturating_sub(line_start) + 1).unwrap_or(u32::MAX);
        self.tokens.push(Token { kind, start, end, line, col });
        if !matches!(kind, Kind::Comment | Kind::DocComment) {
            self.last_sig = Some(kind);
        }
    }

    fn peek(&self, off: usize) -> u8 {
        self.src.get(self.i + off).copied().unwrap_or(0)
    }

    fn at_end(&self) -> bool {
        self.i >= self.src.len()
    }

    fn newline_here(&self) -> Option<usize> {
        match self.src.get(self.i) {
            Some(b'\n') => Some(1),
            Some(b'\r') if self.peek(1) == b'\n' => Some(2),
            _ => None,
        }
    }

    fn consume_newline(&mut self, len: usize) {
        self.i += len;
        self.line += 1;
        self.line_start = self.i;
    }

    fn comment(&mut self) {
        let start = self.i;
        let doc = self.peek(1) == b'#';
        while !self.at_end() && self.newline_here().is_none() && self.peek(0) != b'\r' {
            self.i += 1;
        }
        let kind = if doc { Kind::DocComment } else { Kind::Comment };
        let (line, ls) = (self.line, self.line_start);
        self.push(kind, start, self.i, line, ls);
    }

    /// Handles the start of a physical line when a new logical line may begin.
    /// Returns `false` at end of input.
    fn begin_logical_line(&mut self) -> Res<bool> {
        loop {
            let mut spaces = 0;
            while self.peek(0) == b' ' {
                self.i += 1;
                spaces += 1;
            }
            if self.peek(0) == b'\t' {
                return self.err(ErrorKind::Tab, self.i);
            }
            if self.at_end() {
                return Ok(false);
            }
            if let Some(n) = self.newline_here() {
                self.consume_newline(n);
                continue;
            }
            if self.peek(0) == b'\r' {
                return self.err(ErrorKind::LoneCarriageReturn, self.i);
            }
            if self.peek(0) == b'#' {
                self.comment();
                if let Some(n) = self.newline_here() {
                    self.consume_newline(n);
                    continue;
                }
                if self.peek(0) == b'\r' {
                    return self.err(ErrorKind::LoneCarriageReturn, self.i);
                }
                return Ok(false);
            }
            if spaces % INDENT_WIDTH != 0 {
                return self.err(ErrorKind::BadIndent, self.i);
            }
            let level = spaces / INDENT_WIDTH;
            let current = self.levels.len();
            let (line, ls, at) = (self.line, self.line_start, self.i);
            if level > current {
                if level != current + 1 || !self.opened_block {
                    return self.err(ErrorKind::UnexpectedIndent, at);
                }
                self.levels.push(());
                self.push(Kind::Indent, at, at, line, ls);
            } else {
                if self.opened_block {
                    return self.err(ErrorKind::ExpectedIndent, at);
                }
                while self.levels.len() > level {
                    self.levels.pop();
                    self.push(Kind::Dedent, at, at, line, ls);
                }
            }
            self.opened_block = false;
            return Ok(true);
        }
    }

    fn number(&mut self) -> Res<()> {
        let start = self.i;
        let mut float = false;
        self.digits()?;
        if self.peek(0) == b'.' && self.peek(1).is_ascii_digit() {
            float = true;
            self.i += 1;
            self.digits()?;
        }
        if self.peek(0).is_ascii_alphabetic() || self.peek(0) == b'_' {
            return self.err(ErrorKind::InvalidNumber, self.i);
        }
        let (line, ls) = (self.line, self.line_start);
        self.push(if float { Kind::Float } else { Kind::Int }, start, self.i, line, ls);
        Ok(())
    }

    fn digits(&mut self) -> Res<()> {
        let mut prev_digit = false;
        while self.peek(0).is_ascii_digit() || self.peek(0) == b'_' {
            if self.peek(0) == b'_' {
                if !prev_digit || !self.peek(1).is_ascii_digit() {
                    return self.err(ErrorKind::InvalidNumber, self.i);
                }
                prev_digit = false;
            } else {
                prev_digit = true;
            }
            self.i += 1;
        }
        Ok(())
    }

    fn string(&mut self, kind: Kind, start: usize) -> Res<()> {
        let (line, ls) = (self.line, self.line_start);
        let triple = self.peek(0) == b'"' && self.peek(1) == b'"' && self.peek(2) == b'"';
        self.i += if triple { 3 } else { 1 };
        self.string_body(triple, 1)?;
        self.push(kind, start, self.i, line, ls);
        Ok(())
    }

    /// Scans until the closing quote(s). `self.i` is just after the opening quote(s).
    fn string_body(&mut self, triple: bool, depth: u32) -> Res<()> {
        if depth > MAX_STRING_NESTING {
            return self.err(ErrorKind::NestingTooDeep, self.i);
        }
        let open = self.i;
        loop {
            if self.at_end() {
                return self.err(ErrorKind::UnterminatedString, open);
            }
            match self.peek(0) {
                b'\\' => {
                    self.i += 1;
                    if let Some(n) = self.newline_here() {
                        if !triple {
                            return self.err(ErrorKind::UnterminatedString, open);
                        }
                        self.consume_newline(n);
                    } else if !self.at_end() {
                        self.i += 1;
                    }
                }
                b'"' => {
                    if !triple {
                        self.i += 1;
                        return Ok(());
                    }
                    if self.peek(1) == b'"' && self.peek(2) == b'"' {
                        self.i += 3;
                        return Ok(());
                    }
                    self.i += 1;
                }
                b'\n' | b'\r' => {
                    if !triple {
                        return self.err(ErrorKind::UnterminatedString, open);
                    }
                    let n = self.newline_here().unwrap_or(1);
                    self.consume_newline(n);
                }
                b'{' => {
                    self.i += 1;
                    self.interpolation(triple, depth)?;
                }
                _ => self.i += 1,
            }
        }
    }

    /// Scans `{ ... }` inside a string. `self.i` is just after the `{`.
    fn interpolation(&mut self, triple: bool, depth: u32) -> Res<()> {
        let open = self.i;
        let mut braces = 1u32;
        loop {
            if self.at_end() {
                return self.err(ErrorKind::UnterminatedString, open);
            }
            match self.peek(0) {
                b'"' => {
                    let nested_triple = self.peek(1) == b'"' && self.peek(2) == b'"';
                    self.i += if nested_triple { 3 } else { 1 };
                    self.string_body(nested_triple, depth + 1)?;
                }
                b'{' => {
                    braces += 1;
                    self.i += 1;
                }
                b'}' => {
                    braces -= 1;
                    self.i += 1;
                    if braces == 0 {
                        return Ok(());
                    }
                }
                b'\n' | b'\r' => {
                    if !triple {
                        return self.err(ErrorKind::UnterminatedString, open);
                    }
                    let n = self.newline_here().unwrap_or(1);
                    self.consume_newline(n);
                }
                _ => self.i += 1,
            }
        }
    }

    fn word(&mut self) -> Res<()> {
        let start = self.i;
        while self.peek(0).is_ascii_alphanumeric() || self.peek(0) == b'_' {
            self.i += 1;
        }
        let word = &self.text[start..self.i];
        if self.peek(0) == b'"' && (word == "t" || word == "b") {
            let kind = if word == "t" { Kind::TStr } else { Kind::Bytes };
            return self.string(kind, start);
        }
        let kind = KEYWORDS
            .iter()
            .find(|k| **k == word)
            .map_or(Kind::Ident, |k| Kind::Keyword(k));
        let (line, ls) = (self.line, self.line_start);
        self.push(kind, start, self.i, line, ls);
        Ok(())
    }

    fn punct(&mut self) -> Res<()> {
        let rest = &self.text[self.i..];
        let Some(p) = PUNCT.iter().find(|p| rest.starts_with(**p)) else {
            return match rest.chars().next() {
                Some(_) => self.err(ErrorKind::InvalidChar, self.i),
                None => Ok(()),
            };
        };
        let start = self.i;
        let (line, ls) = (self.line, self.line_start);
        match *p {
            "(" | "[" | "{" => {
                let col = u32::try_from(start - ls + 1).unwrap_or(u32::MAX);
                self.brackets.push((self.src[start], line, col));
            }
            ")" | "]" | "}" => {
                let want = match *p {
                    ")" => b'(',
                    "]" => b'[',
                    _ => b'{',
                };
                match self.brackets.pop() {
                    Some((open, _, _)) if open == want => {}
                    _ => return self.err(ErrorKind::MismatchedBracket, start),
                }
            }
            _ => {}
        }
        self.i += p.len();
        self.push(Kind::Punct(p), start, self.i, line, ls);
        Ok(())
    }

    fn continues(&self) -> bool {
        matches!(
            self.last_sig,
            Some(Kind::Punct("," | "+") | Kind::Keyword("and" | "or"))
        )
    }

    fn run(&mut self) -> Res<()> {
        let mut need_line_start = true;
        loop {
            if need_line_start {
                if !self.begin_logical_line()? {
                    break;
                }
                need_line_start = false;
                self.last_sig = None;
            }
            let c = self.peek(0);
            if self.at_end() {
                break;
            }
            if let Some(n) = self.newline_here() {
                let (line, ls, at) = (self.line, self.line_start, self.i);
                self.consume_newline(n);
                if !self.brackets.is_empty() || self.continues() {
                    continue;
                }
                self.push(Kind::Newline, at, at, line, ls);
                self.opened_block = self.last_sig_before_newline_is_colon();
                self.last_sig = None;
                need_line_start = true;
                continue;
            }
            match c {
                b' ' => self.i += 1,
                b'\t' => return self.err(ErrorKind::Tab, self.i),
                b'\r' => return self.err(ErrorKind::LoneCarriageReturn, self.i),
                b'#' => self.comment(),
                b'"' => {
                    let start = self.i;
                    self.string(Kind::Str, start)?;
                }
                b'0'..=b'9' => self.number()?,
                b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.word()?,
                _ => self.punct()?,
            }
        }
        self.finish()
    }

    fn last_sig_before_newline_is_colon(&self) -> bool {
        // The newline token was just pushed, so the last significant token is the newline;
        // look at the token before it, skipping comments.
        self.tokens
            .iter()
            .rev()
            .skip(1)
            .find(|t| !matches!(t.kind, Kind::Comment | Kind::DocComment))
            .is_some_and(|t| t.kind == Kind::Punct(":"))
    }

    fn finish(&mut self) -> Res<()> {
        if let Some(&(_, line, col)) = self.brackets.last() {
            return Err(LexError { kind: ErrorKind::UnclosedBracket, line, col });
        }
        let at = self.src.len();
        let (line, ls) = (self.line, self.line_start);
        let pending_line = self.last_sig.is_some();
        if pending_line {
            if self.continues() {
                return self.err(ErrorKind::UnexpectedEof, at);
            }
            self.push(Kind::Newline, at, at, line, ls);
            self.opened_block = self.last_sig_before_newline_is_colon();
        }
        if self.opened_block {
            return self.err(ErrorKind::ExpectedIndent, at);
        }
        while self.levels.pop().is_some() {
            self.push(Kind::Dedent, at, at, line, ls);
        }
        self.push(Kind::Eof, at, at, line, ls);
        Ok(())
    }
}

/// Splits DScript source into tokens, including layout tokens.
///
/// # Errors
///
/// Returns the first [`LexError`] found.
pub fn lex(src: &str) -> Result<Vec<Token>, LexError> {
    let text = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut lexer = Lexer {
        src: text.as_bytes(),
        text,
        i: 0,
        line: 1,
        line_start: 0,
        tokens: Vec::new(),
        levels: Vec::new(),
        brackets: Vec::new(),
        last_sig: None,
        opened_block: false,
    };
    lexer.run()?;
    Ok(lexer.tokens)
}

/// Renders tokens as a compact string for tests: `let x = #1 NL EOF`.
#[must_use]
pub fn render(tokens: &[Token], src: &str, with_comments: bool) -> String {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut out = Vec::new();
    for t in tokens {
        let text = &src[t.start..t.end];
        let s = match t.kind {
            Kind::Ident => text.to_owned(),
            Kind::Keyword(k) | Kind::Punct(k) => k.to_owned(),
            Kind::Int => format!("#{text}"),
            Kind::Float => format!("#f{text}"),
            Kind::Str => format!("S[{text}]"),
            Kind::TStr => format!("T[{text}]"),
            Kind::Bytes => format!("B[{text}]"),
            Kind::Newline => "NL".to_owned(),
            Kind::Indent => "IND".to_owned(),
            Kind::Dedent => "DED".to_owned(),
            Kind::Comment if with_comments => "C".to_owned(),
            Kind::DocComment if with_comments => "DOC".to_owned(),
            Kind::Comment | Kind::DocComment => continue,
            Kind::Eof => "EOF".to_owned(),
        };
        out.push(s);
    }
    out.join(" ")
}

/// Checks structural invariants of a successful token stream. Returns a description of the
/// first violation.
#[must_use]
pub fn check_invariants(tokens: &[Token], src_len: usize) -> Option<String> {
    let mut depth: i64 = 0;
    let mut prev_end = 0usize;
    let mut prev_sig: Option<Kind> = None;
    for (n, t) in tokens.iter().enumerate() {
        if t.start > t.end || t.end > src_len {
            return Some(format!("token {n} has a bad span"));
        }
        if t.start < prev_end {
            return Some(format!("token {n} starts before the previous one ends"));
        }
        prev_end = t.start;
        match t.kind {
            Kind::Indent => {
                depth += 1;
                if prev_sig != Some(Kind::Newline) {
                    return Some("INDENT must follow NL".to_owned());
                }
                let nl = tokens[..n].iter().rposition(|x| x.kind == Kind::Newline);
                let before_nl = nl.and_then(|k| {
                    tokens[..k]
                        .iter()
                        .rev()
                        .find(|x| !matches!(x.kind, Kind::Comment | Kind::DocComment))
                });
                if before_nl.map(|x| x.kind) != Some(Kind::Punct(":")) {
                    return Some("INDENT must follow a line ending in `:`".to_owned());
                }
            }
            Kind::Dedent => {
                depth -= 1;
                if depth < 0 {
                    return Some("DEDENT without INDENT".to_owned());
                }
            }
            Kind::Eof if n + 1 != tokens.len() => return Some("EOF is not last".to_owned()),
            _ => {}
        }
        if !matches!(t.kind, Kind::Comment | Kind::DocComment) {
            prev_sig = Some(t.kind);
        }
    }
    if depth != 0 {
        return Some("unbalanced INDENT/DEDENT".to_owned());
    }
    if tokens.last().map(|t| t.kind) != Some(Kind::Eof) {
        return Some("stream does not end with EOF".to_owned());
    }
    None
}
