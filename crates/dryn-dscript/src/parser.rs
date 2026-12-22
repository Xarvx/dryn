// SPDX-License-Identifier: Zlib

//! Recursive descent parser for the M2 language subset.
//!
//! Binding strength, weakest first: `or`, `and`, `not`, comparisons (not chainable), `..`, `+ -`,
//! `* / %`, unary `-` and `try`, then calls, indexing and member access.

use unicode_normalization::UnicodeNormalization;

use crate::ast::{
    Arg, Arm, BinOp, Block, Branch, Condition, DeclKind, Expr, ExprKind, Field, Function, Member,
    MemberKind, Module, Param, Pattern, Pos, Property, Receiver, Stmt, StmtKind, TextPart, Type,
    Variant, Visibility,
};
use crate::error::Diagnostic;
use crate::lexer::{Kind, Token, lex};

/// Nesting limit for blocks, types and expressions, so hostile input cannot overflow the stack.
pub const MAX_DEPTH: u32 = 64;

/// Longest run of one operator level or of `.`, `()` and `[]`, which also deepens the tree.
pub const MAX_CHAIN: u32 = 256;

type Res<T> = Result<T, Diagnostic>;

/// Keywords of features that arrive in later milestones.
const LATER: &[&str] = &["watch", "async", "spawn", "offload", "shared", "extern"];

struct Parser<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    i: usize,
    depth: u32,
    /// Open `(`, `[` and `{`; comments inside them are set aside as they are passed.
    brackets: u32,
    /// Added to every position: used when parsing `{expr}` inside a text.
    origin: Option<Pos>,
    comments: Vec<String>,
    /// Inside a `view:`, where a name starts a widget.
    in_view: bool,
}

/// Parses a whole source file.
///
/// # Errors
///
/// Returns the first [`Diagnostic`] found.
pub fn parse(src: &str) -> Res<Module> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut p = Parser {
        src,
        tokens: lex(src)?,
        i: 0,
        depth: 0,
        brackets: 0,
        origin: None,
        comments: Vec::new(),
        in_view: false,
    };
    let mut body = Vec::new();
    loop {
        p.skip_comments();
        if p.peek() == Kind::Eof {
            break;
        }
        body.push(p.statement()?);
    }
    Ok(Module {
        body,
        trailing_comments: std::mem::take(&mut p.comments),
    })
}

impl<'a> Parser<'a> {
    // ---- token helpers ----

    fn token(&self) -> Token {
        self.tokens[self.i.min(self.tokens.len() - 1)]
    }

    fn peek(&self) -> Kind {
        self.token().kind
    }

    /// The kind `n` significant tokens ahead.
    fn peek_at(&self, n: usize) -> Kind {
        self.tokens[self.i..]
            .iter()
            .filter(|t| !matches!(t.kind, Kind::Comment | Kind::DocComment))
            .nth(n)
            .map_or(Kind::Eof, |t| t.kind)
    }

    fn text(&self, t: Token) -> &'a str {
        &self.src[t.start..t.end]
    }

    fn pos(&self) -> Pos {
        let t = self.token();
        self.origin.unwrap_or(Pos {
            line: t.line,
            col: t.col,
        })
    }

    /// Moves to the next token. Comments met inside brackets are kept for the next statement.
    fn bump(&mut self) -> Token {
        let t = self.token();
        self.i += 1;
        match t.kind {
            Kind::Punct("(" | "[" | "{") => self.brackets += 1,
            Kind::Punct(")" | "]" | "}") => self.brackets = self.brackets.saturating_sub(1),
            _ => {}
        }
        if self.brackets > 0 {
            self.skip_comments();
        }
        t
    }

    fn skip_comments(&mut self) {
        while matches!(self.peek(), Kind::Comment | Kind::DocComment) {
            let t = self.bump();
            self.comments.push(self.text(t).to_owned());
        }
    }

    fn error<T>(
        &self,
        code: &'static str,
        message: impl Into<String>,
        help: Option<&'static str>,
    ) -> Res<T> {
        Err(Diagnostic {
            code,
            pos: self.pos(),
            message: message.into(),
            help,
        })
    }

    fn describe(&self) -> String {
        match self.peek() {
            Kind::Newline => "the end of the line".to_owned(),
            Kind::Eof => "the end of the file".to_owned(),
            Kind::Indent => "an indented line".to_owned(),
            Kind::Dedent => "the end of the block".to_owned(),
            _ => format!("`{}`", self.text(self.token())),
        }
    }

    fn unexpected<T>(&self, wanted: &str) -> Res<T> {
        if let Kind::Keyword(k) = self.peek()
            && LATER.contains(&k)
        {
            return self.error(
                "E0102",
                format!("`{k}` is not supported yet"),
                Some("it arrives in a later milestone"),
            );
        }
        self.error(
            "E0101",
            format!("expected {wanted}, found {}", self.describe()),
            None,
        )
    }

    fn is_punct(&self, p: &str) -> bool {
        matches!(self.peek(), Kind::Punct(q) if q == p)
    }

    fn is_word(&self, k: &str) -> bool {
        matches!(self.peek(), Kind::Keyword(q) if q == k)
    }

    /// `event` and `emit` are only special right before a name, so both still work as names.
    fn eat_before_name(&mut self, word: &str) -> bool {
        let found = self.peek() == Kind::Ident
            && self.text(self.token()) == word
            && self.peek_at(1) == Kind::Ident;
        if found {
            self.bump();
        }
        found
    }

    fn eat(&mut self, p: &str) -> bool {
        let found = self.is_punct(p);
        if found {
            self.bump();
        }
        found
    }

    fn eat_word(&mut self, k: &str) -> bool {
        let found = self.is_word(k);
        if found {
            self.bump();
        }
        found
    }

    fn expect(&mut self, p: &str) -> Res<()> {
        if self.eat(p) {
            Ok(())
        } else {
            self.unexpected(&format!("`{p}`"))
        }
    }

    fn name(&mut self) -> Res<String> {
        if self.peek() == Kind::Ident {
            let t = self.bump();
            Ok(self.text(t).nfc().collect())
        } else {
            self.unexpected("a name")
        }
    }

    fn dotted_name(&mut self) -> Res<String> {
        let mut name = self.name()?;
        while self.eat(".") {
            name.push('.');
            name.push_str(&self.name()?);
        }
        Ok(name)
    }

    /// Ends a simple statement, returning a comment on the same line.
    fn end_line(&mut self) -> Res<Option<String>> {
        let comment = matches!(self.peek(), Kind::Comment | Kind::DocComment).then(|| {
            let t = self.bump();
            self.text(t).to_owned()
        });
        match self.peek() {
            Kind::Newline => {
                self.bump();
                Ok(comment)
            }
            Kind::Eof => Ok(comment),
            _ => self.unexpected("the end of the line"),
        }
    }

    fn enter(&mut self) -> Res<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.error(
                "E0103",
                "code nested too deeply",
                Some("split it into smaller functions"),
            );
        }
        Ok(())
    }

    // ---- blocks and statements ----

    /// Parses what follows the `:` of a block header: an indented block or one statement.
    fn block(&mut self, header_comment: &mut Option<String>) -> Res<Block> {
        self.expect(":")?;
        if matches!(self.peek(), Kind::Comment | Kind::DocComment)
            && self.peek_at(0) == Kind::Newline
        {
            let t = self.bump();
            *header_comment = Some(self.text(t).to_owned());
        }
        if self.peek() != Kind::Newline {
            // Short form: `if done: exit()`.
            return Ok(vec![self.statement()?]);
        }
        self.bump();
        self.skip_comments();
        if self.peek() != Kind::Indent {
            return self.unexpected("an indented block");
        }
        self.bump();
        let mut body = Vec::new();
        loop {
            self.skip_comments();
            if self.peek() == Kind::Dedent {
                self.bump();
                return Ok(body);
            }
            body.push(self.statement()?);
        }
    }

    fn statement(&mut self) -> Res<Stmt> {
        self.enter()?;
        let comments = std::mem::take(&mut self.comments);
        let pos = self.pos();
        let mut comment_after = None;
        let kind = self.statement_kind(&mut comment_after)?;
        self.depth -= 1;
        Ok(Stmt {
            pos,
            comments,
            comment_after,
            kind,
        })
    }

    fn visibility(&mut self) -> Res<Visibility> {
        if !self.eat_word("pub") {
            return Ok(Visibility::Private);
        }
        if !self.eat("(") {
            return Ok(Visibility::Public);
        }
        let pkg = self.name()?;
        if pkg != "pkg" {
            return self.error("E0104", "only `pub(pkg)` is allowed", None);
        }
        self.expect(")")?;
        Ok(Visibility::Package)
    }

    fn statement_kind(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        if self.in_view {
            return self.view_statement(comment);
        }
        let vis = self.visibility()?;
        let kind = match self.peek() {
            Kind::Keyword("component") => self.component(vis, comment)?,
            Kind::Keyword("let") => self.declare(vis, DeclKind::Let, comment)?,
            Kind::Keyword("var") => self.declare(vis, DeclKind::Var, comment)?,
            Kind::Keyword("const") => self.declare(vis, DeclKind::Const, comment)?,
            Kind::Keyword("fn") if self.peek_at(1) == Kind::Ident => {
                StmtKind::Function(self.function(vis, comment)?)
            }
            Kind::Keyword("async") if self.peek_at(1) == Kind::Keyword("fn") => {
                StmtKind::Function(self.function(vis, comment)?)
            }
            Kind::Keyword("type") => self.type_decl(vis, false, comment)?,
            Kind::Keyword("ref") => {
                self.bump();
                if !self.is_word("type") {
                    return self.unexpected("`type` after `ref`");
                }
                self.type_decl(vis, true, comment)?
            }
            Kind::Keyword("enum") => self.enum_decl(vis, false, comment)?,
            Kind::Keyword("choice") => self.enum_decl(vis, true, comment)?,
            _ if vis != Visibility::Private => return self.unexpected("a declaration after `pub`"),
            Kind::Keyword("if") => self.if_stmt(comment)?,
            Kind::Keyword("for") => self.for_stmt(comment)?,
            Kind::Keyword("while") => {
                self.bump();
                let cond = self.expr()?;
                StmtKind::While {
                    cond,
                    body: self.block(comment)?,
                }
            }
            Kind::Keyword("match") => self.match_stmt(comment)?,
            Kind::Keyword("try") if self.peek_at(1) == Kind::Punct(":") => {
                self.try_stmt(comment)?
            }
            Kind::Keyword("return") => {
                self.bump();
                let value = match self.peek() {
                    Kind::Newline | Kind::Eof | Kind::Comment | Kind::DocComment => None,
                    _ => Some(self.expr()?),
                };
                *comment = self.end_line()?;
                StmtKind::Return(value)
            }
            Kind::Keyword("break") => {
                self.bump();
                *comment = self.end_line()?;
                StmtKind::Break
            }
            Kind::Keyword("continue") => {
                self.bump();
                *comment = self.end_line()?;
                StmtKind::Continue
            }
            Kind::Keyword("fail") => {
                self.bump();
                let e = self.expr()?;
                *comment = self.end_line()?;
                StmtKind::Fail(e)
            }
            Kind::Keyword("spawn") => self.spawn_stmt(comment)?,
            Kind::Keyword("import") => {
                self.bump();
                let path = self.dotted_name()?;
                let alias = if self.eat_word("as") {
                    Some(self.name()?)
                } else {
                    None
                };
                *comment = self.end_line()?;
                StmtKind::Import { path, alias }
            }
            Kind::Keyword("from") => {
                self.bump();
                let path = self.dotted_name()?;
                if !self.eat_word("import") {
                    return self.unexpected("`import`");
                }
                let mut names = vec![self.name()?];
                while self.eat(",") {
                    names.push(self.name()?);
                }
                *comment = self.end_line()?;
                StmtKind::FromImport { path, names }
            }
            _ if self.eat_before_name("emit") => {
                let event = self.name()?;
                *comment = self.end_line()?;
                StmtKind::Emit(event)
            }
            _ => self.expr_or_assign(comment)?,
        };
        Ok(kind)
    }

    fn spawn_stmt(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        self.bump();
        if self.is_punct(":") {
            return Ok(StmtKind::SpawnBlock(self.block(comment)?));
        }
        let call = self.expr()?;
        *comment = self.end_line()?;
        Ok(StmtKind::Spawn(call))
    }

    fn declare(
        &mut self,
        vis: Visibility,
        kind: DeclKind,
        comment: &mut Option<String>,
    ) -> Res<StmtKind> {
        self.bump();
        let mut names = Vec::new();
        if self.eat("(") {
            names.push(self.name()?);
            while self.eat(",") {
                names.push(self.name()?);
            }
            self.expect(")")?;
        } else {
            names.push(self.name()?);
        }
        let ty = if self.eat(":") {
            Some(self.ty()?)
        } else {
            None
        };
        if !self.eat("=") {
            return self.error(
                "E0105",
                "a declaration needs a value",
                Some("write `= value`"),
            );
        }
        let value = self.expr()?;
        *comment = self.end_line()?;
        Ok(StmtKind::Declare {
            vis,
            kind,
            names,
            ty,
            value,
        })
    }

    fn expr_or_assign(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        let target = self.expr()?;
        let op = match self.peek() {
            Kind::Punct("=") => Some(None),
            Kind::Punct("+=") => Some(Some(BinOp::Add)),
            Kind::Punct("-=") => Some(Some(BinOp::Sub)),
            Kind::Punct("*=") => Some(Some(BinOp::Mul)),
            Kind::Punct("/=") => Some(Some(BinOp::Div)),
            Kind::Punct("%=") => Some(Some(BinOp::Rem)),
            _ => None,
        };
        let kind = if let Some(op) = op {
            if !matches!(
                target.kind,
                ExprKind::Name(_) | ExprKind::Member(..) | ExprKind::Index(..)
            ) {
                return self.error(
                    "E0106",
                    "this cannot be assigned to",
                    Some("assign to a name, a field or an element"),
                );
            }
            self.bump();
            StmtKind::Assign {
                target,
                op,
                value: self.expr()?,
            }
        } else {
            StmtKind::Expr(target)
        };
        *comment = self.end_line()?;
        Ok(kind)
    }

    fn condition(&mut self) -> Res<Condition> {
        if self.eat_word("let") {
            let name = self.name()?;
            self.expect("=")?;
            Ok(Condition::Let {
                name,
                value: self.expr()?,
            })
        } else {
            Ok(Condition::Expr(self.expr()?))
        }
    }

    fn for_stmt(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        self.bump();
        let name = self.name()?;
        if !self.eat_word("in") {
            return self.unexpected("`in`");
        }
        let iter = self.expr()?;
        Ok(StmtKind::For {
            name,
            iter,
            body: self.block(comment)?,
        })
    }

    fn if_stmt(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        self.bump();
        let cond = self.condition()?;
        let body = self.block(comment)?;
        let mut branches = vec![Branch {
            cond,
            comment_after: None,
            body,
        }];
        let mut otherwise = None;
        let mut otherwise_comment = None;
        loop {
            // Comments between branches belong to the next statement inside it.
            let mark = self.i;
            self.skip_comments();
            if self.eat_word("elif") {
                let cond = self.condition()?;
                let mut comment_after = None;
                let body = self.block(&mut comment_after)?;
                branches.push(Branch {
                    cond,
                    comment_after,
                    body,
                });
            } else if self.eat_word("else") {
                otherwise = Some(self.block(&mut otherwise_comment)?);
                break;
            } else {
                // Not part of this `if`: give the comments back.
                let taken = self.tokens[mark..self.i].len();
                self.comments.truncate(self.comments.len() - taken);
                self.i = mark;
                break;
            }
        }
        Ok(StmtKind::If {
            branches,
            otherwise,
            otherwise_comment,
        })
    }

    fn try_stmt(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        self.bump();
        let body = self.block(comment)?;
        self.skip_comments();
        if !self.eat_word("catch") {
            return self.unexpected("`catch` after the `try` block");
        }
        let name = self.name()?;
        let mut handler_comment = None;
        let handler = self.block(&mut handler_comment)?;
        Ok(StmtKind::Try {
            body,
            name,
            handler_comment,
            handler,
        })
    }

    /// Opens the indented body of `match`, `type`, `enum` or `choice`.
    fn open_body(&mut self, comment: &mut Option<String>) -> Res<()> {
        self.expect(":")?;
        if matches!(self.peek(), Kind::Comment | Kind::DocComment) {
            let t = self.bump();
            *comment = Some(self.text(t).to_owned());
        }
        if self.peek() != Kind::Newline {
            return self.unexpected("a new indented line");
        }
        self.bump();
        self.skip_comments();
        if self.peek() != Kind::Indent {
            return self.unexpected("an indented block");
        }
        self.bump();
        Ok(())
    }

    /// Returns `true` and consumes the dedent when the body is over.
    fn body_done(&mut self) -> bool {
        self.skip_comments();
        let done = self.peek() == Kind::Dedent;
        if done {
            self.bump();
        }
        done
    }

    fn match_stmt(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        self.bump();
        let value = self.expr()?;
        self.open_body(comment)?;
        let mut arms = Vec::new();
        while !self.body_done() {
            let comments = std::mem::take(&mut self.comments);
            let pattern = self.pattern()?;
            let mut comment_after = None;
            let body = self.block(&mut comment_after)?;
            arms.push(Arm {
                comments,
                comment_after,
                pattern,
                body,
            });
        }
        Ok(StmtKind::Match { value, arms })
    }

    fn pattern(&mut self) -> Res<Pattern> {
        let e = self.additive()?;
        if matches!(&e.kind, ExprKind::Name(n) if n == "_") {
            return Ok(Pattern::Wildcard);
        }
        if self.eat("..") {
            return Ok(Pattern::Range(e, self.additive()?));
        }
        if let ExprKind::Call(callee, args) = &e.kind {
            let ExprKind::Name(name) = &callee.kind else {
                return self.error("E0107", "this is not a valid pattern", None);
            };
            let mut bindings = Vec::new();
            for a in args {
                match (&a.name, &a.value.kind) {
                    (None, ExprKind::Name(n)) => bindings.push(n.clone()),
                    _ => {
                        return self.error(
                            "E0107",
                            "a case pattern only binds names",
                            Some("write `name(value)`"),
                        );
                    }
                }
            }
            return Ok(Pattern::Case {
                name: name.clone(),
                bindings,
            });
        }
        Ok(Pattern::Value(e))
    }

    /// Whether `fn` or `async fn` comes next.
    fn at_function(&self) -> bool {
        self.is_word("fn") || self.is_word("async") && self.peek_at(1) == Kind::Keyword("fn")
    }

    fn function(&mut self, vis: Visibility, comment: &mut Option<String>) -> Res<Function> {
        let is_async = self.eat_word("async");
        self.bump();
        let name = self.name()?;
        self.expect("(")?;
        let mut receiver = None;
        if self.is_word("self") || self.is_word("mut") {
            receiver = Some(if self.eat_word("mut") {
                Receiver::Mutate
            } else {
                Receiver::Read
            });
            if !self.eat_word("self") {
                return self.unexpected("`self`");
            }
            if !self.is_punct(")") {
                self.expect(",")?;
            }
        }
        let params = self.params()?;
        let ret = if self.eat("->") {
            Some(self.ty()?)
        } else {
            None
        };
        let fails = if self.eat_word("fails") {
            Some(self.ty()?)
        } else {
            None
        };
        let body = self.block(comment)?;
        Ok(Function {
            vis,
            name,
            receiver,
            params,
            ret,
            fails,
            is_async,
            body,
        })
    }

    /// Parses `a: T, b = 1)`, including the closing parenthesis.
    fn params(&mut self) -> Res<Vec<Param>> {
        let mut params = Vec::new();
        while !self.eat(")") {
            let pos = self.pos();
            let name = self.name()?;
            let ty = if self.eat(":") {
                Some(self.ty()?)
            } else {
                None
            };
            let default = if self.eat("=") {
                Some(self.expr()?)
            } else {
                None
            };
            params.push(Param {
                name,
                ty,
                default,
                pos,
            });
            if !self.is_punct(")") {
                self.expect(",")?;
            }
        }
        Ok(params)
    }

    fn type_decl(
        &mut self,
        vis: Visibility,
        by_ref: bool,
        comment: &mut Option<String>,
    ) -> Res<StmtKind> {
        self.bump();
        let name = self.name()?;
        self.open_body(comment)?;
        let mut members = Vec::new();
        while !self.body_done() {
            let comments = std::mem::take(&mut self.comments);
            let mut comment_after = None;
            if self.eat_word("drop") {
                if !by_ref {
                    return self.error(
                        "E0108",
                        "only a `ref type` can have `drop`",
                        Some("use `ref type`"),
                    );
                }
                let kind = MemberKind::Drop(self.block(&mut comment_after)?);
                members.push(Member {
                    comments,
                    comment_after,
                    kind,
                });
                continue;
            }
            let vis = self.visibility()?;
            if self.at_function() {
                let kind = MemberKind::Method(self.function(vis, &mut comment_after)?);
                members.push(Member {
                    comments,
                    comment_after,
                    kind,
                });
                continue;
            }
            let field = self.name()?;
            let ty = if self.eat(":") {
                Some(self.ty()?)
            } else {
                None
            };
            let default = if self.eat("=") {
                Some(self.expr()?)
            } else {
                None
            };
            if ty.is_none() && default.is_none() {
                return self.error(
                    "E0109",
                    "a field needs a type or a value",
                    Some("write `name: Type`"),
                );
            }
            comment_after = self.end_line()?;
            let kind = MemberKind::Field(Field {
                vis,
                name: field,
                ty,
                default,
            });
            members.push(Member {
                comments,
                comment_after,
                kind,
            });
        }
        Ok(StmtKind::Type {
            vis,
            by_ref,
            name,
            members,
        })
    }

    fn component(&mut self, vis: Visibility, comment: &mut Option<String>) -> Res<StmtKind> {
        self.bump();
        let name = self.name()?;
        self.open_body(comment)?;
        let mut members = Vec::new();
        while !self.body_done() {
            let comments = std::mem::take(&mut self.comments);
            let mut comment_after = None;
            let vis = self.visibility()?;
            let kind = if self.eat_word("prop") {
                let name = self.name()?;
                let ty = if self.eat(":") {
                    Some(self.ty()?)
                } else {
                    None
                };
                let default = if self.eat("=") {
                    Some(self.expr()?)
                } else {
                    None
                };
                if ty.is_none() && default.is_none() {
                    return self.error(
                        "E0109",
                        "a `prop` needs a type or a value",
                        Some("write `pub prop name: Type`"),
                    );
                }
                comment_after = self.end_line()?;
                MemberKind::Prop(Field {
                    vis,
                    name,
                    ty,
                    default,
                })
            } else if self.eat_word("state") {
                let name = self.name()?;
                let ty = if self.eat(":") {
                    Some(self.ty()?)
                } else {
                    None
                };
                if !self.eat("=") {
                    return self.error(
                        "E0105",
                        "a `state` needs a first value",
                        Some("write `= value`"),
                    );
                }
                let default = Some(self.expr()?);
                comment_after = self.end_line()?;
                MemberKind::State(Field {
                    vis,
                    name,
                    ty,
                    default,
                })
            } else if self.eat_before_name("event") {
                let name = self.name()?;
                comment_after = self.end_line()?;
                MemberKind::Event { vis, name }
            } else if self.at_function() {
                MemberKind::Method(self.function(vis, &mut comment_after)?)
            } else if vis == Visibility::Private && self.eat_word("view") {
                if self.is_word("on") {
                    return self.error(
                        "E0102",
                        "a view for some platforms is not supported yet",
                        Some("it arrives in a later milestone"),
                    );
                }
                self.in_view = true;
                let body = self.block(&mut comment_after)?;
                self.in_view = false;
                MemberKind::View(body)
            } else if self.is_word("let") {
                return self.error(
                    "E0102",
                    "`let` in a component is not supported yet",
                    Some("use a function that returns the value"),
                );
            } else {
                return self.unexpected("`prop`, `event`, `state`, `fn` or `view`");
            };
            members.push(Member {
                comments,
                comment_after,
                kind,
            });
        }
        Ok(StmtKind::Component { vis, name, members })
    }

    /// What a view may contain: widgets, `if`, `for` and the handlers of a widget.
    fn view_statement(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        match self.peek() {
            Kind::Keyword("if") => self.if_stmt(comment),
            Kind::Keyword("for") => self.for_stmt(comment),
            Kind::Keyword("on") => {
                self.bump();
                let event = self.name()?;
                let binding = if self.peek() == Kind::Ident {
                    Some(self.name()?)
                } else {
                    None
                };
                self.in_view = false;
                let body = self.block(comment)?;
                self.in_view = true;
                Ok(StmtKind::On {
                    event,
                    binding,
                    body,
                })
            }
            Kind::Ident => self.widget(comment),
            _ => self.unexpected("a widget, `if`, `for` or `on`"),
        }
    }

    fn widget(&mut self, comment: &mut Option<String>) -> Res<StmtKind> {
        // `Card` or `cards.Card`.
        let name = self.dotted_name()?;
        let property = |p: &Self| p.peek() == Kind::Ident && p.peek_at(1) == Kind::Punct("=");
        let ends = |p: &Self| {
            matches!(
                p.peek(),
                Kind::Punct(":") | Kind::Newline | Kind::Eof | Kind::Comment | Kind::DocComment
            )
        };
        let value = if ends(self) || property(self) {
            None
        } else {
            Some(self.expr()?)
        };
        let mut properties = Vec::new();
        while property(self) {
            let pos = self.pos();
            let name = self.name()?;
            self.expect("=")?;
            let value = self.expr()?;
            properties.push(Property { name, value, pos });
        }
        let body = if self.is_punct(":") {
            Some(self.block(comment)?)
        } else {
            *comment = self.end_line()?;
            None
        };
        Ok(StmtKind::Widget {
            name,
            value,
            properties,
            body,
        })
    }

    fn enum_decl(
        &mut self,
        vis: Visibility,
        with_data: bool,
        comment: &mut Option<String>,
    ) -> Res<StmtKind> {
        self.bump();
        let name = self.name()?;
        self.open_body(comment)?;
        let mut variants = Vec::new();
        while !self.body_done() {
            let comments = std::mem::take(&mut self.comments);
            let case = self.name()?;
            let mut data = Vec::new();
            if self.is_punct("(") {
                if !with_data {
                    return self.error(
                        "E0110",
                        "an `enum` case carries no data",
                        Some("use `choice`"),
                    );
                }
                self.bump();
                while !self.eat(")") {
                    data.push(self.ty()?);
                    if !self.is_punct(")") {
                        self.expect(",")?;
                    }
                }
            }
            let comment_after = self.end_line()?;
            variants.push(Variant {
                name: case,
                data,
                comments,
                comment_after,
            });
        }
        Ok(StmtKind::Enum {
            vis,
            with_data,
            name,
            variants,
        })
    }

    // ---- types ----

    fn ty(&mut self) -> Res<Type> {
        self.enter()?;
        let mut ty = if self.eat_word("weak") {
            Type::Weak(Box::new(self.ty()?))
        } else {
            let name = self.dotted_name()?;
            let mut args = Vec::new();
            if self.eat("[") {
                while !self.eat("]") {
                    args.push(self.ty()?);
                    if !self.is_punct("]") {
                        self.expect(",")?;
                    }
                }
            }
            Type::Named { name, args }
        };
        while self.eat("?") {
            ty = Type::Optional(Box::new(ty));
        }
        self.depth -= 1;
        Ok(ty)
    }

    // ---- expressions ----

    fn expr(&mut self) -> Res<Expr> {
        self.enter()?;
        let e = self.binary(0)?;
        self.depth -= 1;
        Ok(e)
    }

    /// Levels: 0 `or`, 1 `and`, 2 comparison, then range and arithmetic.
    fn binary(&mut self, level: u8) -> Res<Expr> {
        match level {
            0 | 1 => {
                let (word, op) = if level == 0 {
                    ("or", BinOp::Or)
                } else {
                    ("and", BinOp::And)
                };
                let mut left = self.binary(level + 1)?;
                let mut links = 0;
                while self.is_word(word) {
                    self.link(&mut links)?;
                    self.bump();
                    let right = self.binary(level + 1)?;
                    left = Expr {
                        pos: left.pos,
                        kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
                    };
                }
                Ok(left)
            }
            _ => self.negation(),
        }
    }

    fn negation(&mut self) -> Res<Expr> {
        let pos = self.pos();
        if !self.eat_word("not") {
            return self.comparison();
        }
        self.enter()?;
        let inner = self.negation()?;
        self.depth -= 1;
        Ok(Expr {
            pos,
            kind: ExprKind::Not(Box::new(inner)),
        })
    }

    fn compare_op(&self) -> Option<BinOp> {
        match self.peek() {
            Kind::Punct("==") => Some(BinOp::Eq),
            Kind::Punct("!=") => Some(BinOp::Ne),
            Kind::Punct("<") => Some(BinOp::Lt),
            Kind::Punct("<=") => Some(BinOp::Le),
            Kind::Punct(">") => Some(BinOp::Gt),
            Kind::Punct(">=") => Some(BinOp::Ge),
            _ => None,
        }
    }

    fn comparison(&mut self) -> Res<Expr> {
        let left = self.range()?;
        let Some(op) = self.compare_op() else {
            return Ok(left);
        };
        self.bump();
        let right = self.range()?;
        if self.compare_op().is_some() {
            return self.error(
                "E0111",
                "comparisons cannot be chained",
                Some("join them with `and`"),
            );
        }
        Ok(Expr {
            pos: left.pos,
            kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
        })
    }

    fn range(&mut self) -> Res<Expr> {
        let left = self.additive()?;
        if !self.eat("..") {
            return Ok(left);
        }
        let right = self.additive()?;
        Ok(Expr {
            pos: left.pos,
            kind: ExprKind::Range(Box::new(left), Box::new(right)),
        })
    }

    fn additive(&mut self) -> Res<Expr> {
        self.chain(
            &[("+", BinOp::Add), ("-", BinOp::Sub)],
            Self::multiplicative,
        )
    }

    fn multiplicative(&mut self) -> Res<Expr> {
        self.chain(
            &[("*", BinOp::Mul), ("/", BinOp::Div), ("%", BinOp::Rem)],
            Self::unary,
        )
    }

    /// Counts one more link of a chain.
    fn link(&self, links: &mut u32) -> Res<()> {
        *links += 1;
        if *links > MAX_CHAIN {
            return self.error(
                "E0103",
                "expression too long",
                Some("split it with intermediate `let` values"),
            );
        }
        Ok(())
    }

    /// A left-associative chain.
    fn chain(&mut self, ops: &[(&str, BinOp)], next: fn(&mut Self) -> Res<Expr>) -> Res<Expr> {
        let mut left = next(self)?;
        let mut links = 0;
        while let Some(&(_, op)) = ops.iter().find(|(p, _)| self.is_punct(p)) {
            self.link(&mut links)?;
            self.bump();
            let right = next(self)?;
            left = Expr {
                pos: left.pos,
                kind: ExprKind::Binary(op, Box::new(left), Box::new(right)),
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Res<Expr> {
        let pos = self.pos();
        if self.eat("-") {
            self.enter()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(Expr {
                pos,
                kind: ExprKind::Negate(Box::new(inner)),
            });
        }
        if self.eat_word("try") {
            self.enter()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(Expr {
                pos,
                kind: ExprKind::Try(Box::new(inner)),
            });
        }
        if self.eat_word("await") {
            self.enter()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(Expr {
                pos,
                kind: ExprKind::Await(Box::new(inner)),
            });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Res<Expr> {
        let mut e = self.primary()?;
        let mut links = 0;
        loop {
            let pos = e.pos;
            let kind = if self.eat("(") {
                ExprKind::Call(Box::new(e), self.args()?)
            } else if self.eat("[") {
                let index = self.expr()?;
                // `channel[Int]()` and generics are not part of M2.
                self.expect("]")?;
                ExprKind::Index(Box::new(e), Box::new(index))
            } else if self.eat(".") {
                ExprKind::Member(Box::new(e), self.name()?)
            } else {
                return Ok(e);
            };
            self.link(&mut links)?;
            e = Expr { pos, kind };
        }
    }

    /// Parses call arguments, including the closing parenthesis.
    fn args(&mut self) -> Res<Vec<Arg>> {
        let mut args: Vec<Arg> = Vec::new();
        while !self.eat(")") {
            let name = if self.peek() == Kind::Ident && self.peek_at(1) == Kind::Punct("=") {
                let name = self.name()?;
                self.bump();
                Some(name)
            } else {
                None
            };
            if name.is_none() && args.iter().any(|a| a.name.is_some()) {
                return self.error(
                    "E0112",
                    "a positional argument cannot follow a named one",
                    None,
                );
            }
            args.push(Arg {
                name,
                value: self.expr()?,
            });
            if !self.is_punct(")") {
                self.expect(",")?;
            }
        }
        Ok(args)
    }

    /// Parses comma separated expressions up to `close`.
    fn list_until(&mut self, close: &str) -> Res<Vec<Expr>> {
        let mut items = Vec::new();
        while !self.eat(close) {
            items.push(self.expr()?);
            if !self.is_punct(close) {
                self.expect(",")?;
            }
        }
        Ok(items)
    }

    fn primary(&mut self) -> Res<Expr> {
        self.skip_comments();
        let pos = self.pos();
        let t = self.token();
        let kind = match t.kind {
            Kind::Int => {
                let digits: String = self.text(t).chars().filter(|c| *c != '_').collect();
                match digits.parse::<u64>() {
                    Ok(v) if v <= i64::MIN.unsigned_abs() => {
                        self.bump();
                        ExprKind::Int(v)
                    }
                    _ => return self.error("E0113", "integer too large for `Int`", None),
                }
            }
            Kind::Float => {
                let digits: String = self.text(t).chars().filter(|c| *c != '_').collect();
                match digits.parse::<f64>() {
                    Ok(v) if v.is_finite() => {
                        self.bump();
                        ExprKind::Float(v)
                    }
                    _ => return self.error("E0114", "number too large for `Float`", None),
                }
            }
            Kind::Str => ExprKind::Text(self.text_parts(0)?),
            Kind::TStr => ExprKind::Translatable(self.text_parts(1)?),
            Kind::Bytes => {
                let mut out = Vec::new();
                for part in self.text_parts(1)? {
                    match part {
                        TextPart::Literal(s) => out.extend_from_slice(s.as_bytes()),
                        TextPart::Expr(_) => {
                            return self.error(
                                "E0115",
                                "bytes cannot interpolate values",
                                Some("write `\\{` for a brace"),
                            );
                        }
                    }
                }
                ExprKind::Bytes(out)
            }
            Kind::Ident => ExprKind::Name(self.name()?),
            Kind::Keyword("true") => {
                self.bump();
                ExprKind::Bool(true)
            }
            Kind::Keyword("false") => {
                self.bump();
                ExprKind::Bool(false)
            }
            Kind::Keyword("none") => {
                self.bump();
                ExprKind::None
            }
            Kind::Keyword("self") => {
                self.bump();
                ExprKind::SelfValue
            }
            Kind::Keyword("fn") => {
                self.bump();
                self.expect("(")?;
                let params = self.params()?;
                self.expect(":")?;
                ExprKind::Lambda(params, Box::new(self.expr()?))
            }
            Kind::Punct("[") => {
                self.bump();
                ExprKind::List(self.list_until("]")?)
            }
            Kind::Punct("{") => {
                self.bump();
                let mut entries = Vec::new();
                while !self.eat("}") {
                    let key = self.expr()?;
                    self.expect(":")?;
                    entries.push((key, self.expr()?));
                    if !self.is_punct("}") {
                        self.expect(",")?;
                    }
                }
                ExprKind::Map(entries)
            }
            Kind::Punct("(") => {
                self.bump();
                let first = self.expr()?;
                if self.eat(")") {
                    return Ok(first);
                }
                self.expect(",")?;
                let mut items = vec![first];
                items.extend(self.list_until(")")?);
                ExprKind::Tuple(items)
            }
            _ => return self.unexpected("a value"),
        };
        Ok(Expr { pos, kind })
    }

    /// Splits a text token into literal and `{expr}` parts. `prefix` is the length of `t` or `b`.
    fn text_parts(&mut self, prefix: usize) -> Res<Vec<TextPart>> {
        let pos = self.pos();
        let raw = &self.text(self.token())[prefix..];
        let quotes = if raw.len() >= 6 && raw.starts_with("\"\"\"") {
            3
        } else {
            1
        };
        let body = &raw[quotes..raw.len() - quotes];
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut chars = body.char_indices();
        while let Some((at, c)) = chars.next() {
            match c {
                '\\' => match chars.next().map(|(_, e)| e) {
                    Some('n') => literal.push('\n'),
                    Some('t') => literal.push('\t'),
                    Some('r') => literal.push('\r'),
                    Some(e @ ('"' | '\\' | '{' | '}')) => literal.push(e),
                    _ => {
                        return self.error(
                            "E0116",
                            "unknown escape in text",
                            Some("use `\\n`, `\\t`, `\\\"`, `\\\\`, `\\{` or `\\}`"),
                        );
                    }
                },
                '\r' if body[at..].starts_with("\r\n") => {}
                '{' => {
                    let Some(len) = closing_brace(&body[at + 1..]) else {
                        return self.error(
                            "E0117",
                            "`{` that is never closed",
                            Some("write `\\{` for a brace"),
                        );
                    };
                    if !literal.is_empty() {
                        parts.push(TextPart::Literal(std::mem::take(&mut literal)));
                    }
                    let inner = &body[at + 1..at + 1 + len];
                    parts.push(TextPart::Expr(Box::new(self.embedded(inner, pos)?)));
                    while chars.offset() <= at + 1 + len {
                        chars.next();
                    }
                }
                _ => literal.push(c),
            }
        }
        if !literal.is_empty() {
            parts.push(TextPart::Literal(literal));
        }
        self.bump();
        Ok(parts)
    }

    /// Parses the expression between `{` and `}`; errors point at the enclosing text.
    fn embedded(&mut self, inner: &str, pos: Pos) -> Res<Expr> {
        let at_text = |mut d: Diagnostic| {
            d.pos = pos;
            d
        };
        let inner = inner.trim();
        let tokens = lex(inner).map_err(|e| at_text(e.into()))?;
        let mut sub = Parser {
            src: inner,
            tokens,
            i: 0,
            depth: self.depth,
            brackets: 0,
            origin: Some(pos),
            in_view: false,
            comments: Vec::new(),
        };
        let e = sub.expr()?;
        match sub.peek() {
            Kind::Newline | Kind::Eof => Ok(e),
            _ => sub.unexpected("`}`"),
        }
    }
}

/// Byte length of the expression before the `}` that closes an interpolation.
fn closing_brace(s: &str) -> Option<usize> {
    let mut braces = 0u32;
    let mut in_text = false;
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '"' => in_text = !in_text,
            '{' if !in_text => braces += 1,
            '}' if !in_text => {
                if braces == 0 {
                    return Some(i);
                }
                braces -= 1;
            }
            _ => {}
        }
    }
    None
}
