// SPDX-License-Identifier: Zlib

//! Writes a syntax tree back as source text.
//!
//! Parsing the result gives the same tree, comments included; only positions differ. The tree
//! does not keep blank lines, redundant parentheses or how a literal was spelled, so those come
//! out in one standard way. To tidy a file without losing them, use `dryn fmt` instead.

use crate::ast::{
    Arg, Arm, BinOp, Block, Condition, DeclKind, Expr, ExprKind, Function, Member, MemberKind,
    Module, Param, Pattern, Receiver, Stmt, StmtKind, TextPart, Type, Variant, Visibility,
};

/// How tightly an expression holds together, weakest first.
mod level {
    pub(super) const ANY: u8 = 0;
    pub(super) const OR: u8 = 1;
    pub(super) const AND: u8 = 2;
    pub(super) const NOT: u8 = 3;
    pub(super) const COMPARE: u8 = 4;
    pub(super) const RANGE: u8 = 5;
    pub(super) const ADD: u8 = 6;
    pub(super) const MULTIPLY: u8 = 7;
    pub(super) const UNARY: u8 = 8;
    pub(super) const POSTFIX: u8 = 9;
    pub(super) const PRIMARY: u8 = 10;
}

/// Writes a whole file.
#[must_use]
pub fn to_source(module: &Module) -> String {
    let mut p = Printer::default();
    let mut after_declaration = false;
    for (i, stmt) in module.body.iter().enumerate() {
        let declaration = matches!(
            stmt.kind,
            StmtKind::Function(_)
                | StmtKind::Type { .. }
                | StmtKind::Enum { .. }
                | StmtKind::Component { .. }
        );
        if i > 0 && (declaration || after_declaration) {
            p.out.push('\n');
        }
        p.stmt(stmt);
        after_declaration = declaration;
    }
    for comment in &module.trailing_comments {
        p.line(comment, None);
    }
    p.out
}

#[derive(Default)]
struct Printer {
    out: String,
    depth: usize,
}

impl Printer {
    fn line(&mut self, text: &str, comment: Option<&str>) {
        for _ in 0..self.depth {
            self.out.push_str("    ");
        }
        self.out.push_str(text);
        if let Some(comment) = comment {
            self.out.push_str("  ");
            self.out.push_str(comment);
        }
        self.out.push('\n');
    }

    fn comments(&mut self, comments: &[String]) {
        for comment in comments {
            self.line(comment, None);
        }
    }

    fn indented(&mut self, inside: impl FnOnce(&mut Self)) {
        self.depth += 1;
        inside(self);
        self.depth -= 1;
    }

    /// A header ending in `:` and its block.
    fn block(&mut self, header: &str, comment: Option<&str>, body: &Block) {
        self.line(&format!("{header}:"), comment);
        self.indented(|p| {
            for stmt in body {
                p.stmt(stmt);
            }
        });
    }

    // One `match` arm per statement reads better than many small functions.
    #[allow(clippy::too_many_lines)]
    fn stmt(&mut self, stmt: &Stmt) {
        self.comments(&stmt.comments);
        let comment = stmt.comment_after.as_deref();
        match &stmt.kind {
            StmtKind::Declare {
                vis,
                kind,
                names,
                ty,
                value,
            } => {
                let keyword = match kind {
                    DeclKind::Let => "let",
                    DeclKind::Var => "var",
                    DeclKind::Const => "const",
                };
                let names = match names.as_slice() {
                    [name] => name.clone(),
                    _ => format!("({})", names.join(", ")),
                };
                let ty = ty
                    .as_ref()
                    .map_or_else(String::new, |t| format!(": {}", type_text(t)));
                let text = format!(
                    "{}{keyword} {names}{ty} = {}",
                    visibility(*vis),
                    expr(value, level::ANY)
                );
                self.line(&text, comment);
            }
            StmtKind::Assign { target, op, value } => {
                let op = op.map_or("", symbol);
                let text = format!(
                    "{} {op}= {}",
                    expr(target, level::ANY),
                    expr(value, level::ANY)
                );
                self.line(&text, comment);
            }
            StmtKind::Expr(e) => self.line(&expr(e, level::ANY), comment),
            StmtKind::If {
                branches,
                otherwise,
                otherwise_comment,
            } => {
                for (i, branch) in branches.iter().enumerate() {
                    let cond = match &branch.cond {
                        Condition::Expr(e) => expr(e, level::ANY),
                        Condition::Let { name, value } => {
                            format!("let {name} = {}", expr(value, level::ANY))
                        }
                    };
                    let (word, comment) = if i == 0 {
                        ("if", comment)
                    } else {
                        ("elif", branch.comment_after.as_deref())
                    };
                    self.block(&format!("{word} {cond}"), comment, &branch.body);
                }
                if let Some(body) = otherwise {
                    self.block("else", otherwise_comment.as_deref(), body);
                }
            }
            StmtKind::For { name, iter, body } => {
                let header = format!("for {name} in {}", expr(iter, level::ANY));
                self.block(&header, comment, body);
            }
            StmtKind::While { cond, body } => {
                let header = format!("while {}", expr(cond, level::ANY));
                self.block(&header, comment, body);
            }
            StmtKind::Match { value, arms } => {
                self.line(&format!("match {}:", expr(value, level::ANY)), comment);
                self.indented(|p| arms.iter().for_each(|arm| p.arm(arm)));
            }
            StmtKind::Return(None) => self.line("return", comment),
            StmtKind::Return(Some(e)) => {
                self.line(&format!("return {}", expr(e, level::ANY)), comment);
            }
            StmtKind::Break => self.line("break", comment),
            StmtKind::Continue => self.line("continue", comment),
            StmtKind::Fail(e) => self.line(&format!("fail {}", expr(e, level::ANY)), comment),
            StmtKind::Try {
                body,
                name,
                handler_comment,
                handler,
            } => {
                self.block("try", comment, body);
                self.block(
                    &format!("catch {name}"),
                    handler_comment.as_deref(),
                    handler,
                );
            }
            StmtKind::Function(f) => self.function(f, comment),
            StmtKind::Type {
                vis,
                by_ref,
                name,
                members,
            } => {
                let keyword = if *by_ref { "ref type" } else { "type" };
                self.line(&format!("{}{keyword} {name}:", visibility(*vis)), comment);
                self.indented(|p| members.iter().for_each(|m| p.member(m)));
            }
            StmtKind::Enum {
                vis,
                with_data,
                name,
                variants,
            } => {
                let keyword = if *with_data { "choice" } else { "enum" };
                self.line(&format!("{}{keyword} {name}:", visibility(*vis)), comment);
                self.indented(|p| variants.iter().for_each(|v| p.variant(v)));
            }
            StmtKind::Component { vis, name, members } => {
                self.line(&format!("{}component {name}:", visibility(*vis)), comment);
                self.indented(|p| members.iter().for_each(|m| p.member(m)));
            }
            StmtKind::Widget {
                name,
                value,
                properties,
                body,
            } => {
                let mut text = name.clone();
                if let Some(value) = value {
                    text = format!("{text} {}", expr(value, level::ANY));
                }
                for p in properties {
                    text = format!("{text} {} = {}", p.name, expr(&p.value, level::ANY));
                }
                match body {
                    Some(body) => self.block(&text, comment, body),
                    None => self.line(&text, comment),
                }
            }
            StmtKind::On {
                event,
                binding,
                body,
            } => {
                let binding = binding
                    .as_ref()
                    .map_or_else(String::new, |b| format!(" {b}"));
                self.block(&format!("on {event}{binding}"), comment, body);
            }
            StmtKind::Spawn(call) => {
                self.line(&format!("spawn {}", expr(call, level::ANY)), comment);
            }
            StmtKind::SpawnBlock(body) => self.block("spawn", comment, body),
            StmtKind::Emit(event) => self.line(&format!("emit {event}"), comment),
            StmtKind::Import { path, alias } => {
                let alias = alias
                    .as_ref()
                    .map_or_else(String::new, |a| format!(" as {a}"));
                self.line(&format!("import {path}{alias}"), comment);
            }
            StmtKind::FromImport { path, names } => {
                let text = format!("from {path} import {}", names.join(", "));
                self.line(&text, comment);
            }
        }
    }

    fn arm(&mut self, arm: &Arm) {
        self.comments(&arm.comments);
        let pattern = match &arm.pattern {
            Pattern::Wildcard => "_".to_owned(),
            Pattern::Value(e) => expr(e, level::ADD),
            Pattern::Range(a, b) => {
                format!("{}..{}", expr(a, level::ADD), expr(b, level::ADD))
            }
            Pattern::Case { name, bindings } => format!("{name}({})", bindings.join(", ")),
        };
        self.block(&pattern, arm.comment_after.as_deref(), &arm.body);
    }

    fn function(&mut self, f: &Function, comment: Option<&str>) {
        let receiver = f.receiver.map(|r| match r {
            Receiver::Read => "self".to_owned(),
            Receiver::Mutate => "mut self".to_owned(),
        });
        let params: Vec<String> = receiver
            .into_iter()
            .chain(f.params.iter().map(param))
            .collect();
        let mut header = format!(
            "{}{}fn {}({})",
            visibility(f.vis),
            if f.is_async { "async " } else { "" },
            f.name,
            params.join(", ")
        );
        if let Some(ty) = &f.ret {
            header.push_str(" -> ");
            header.push_str(&type_text(ty));
        }
        if let Some(ty) = &f.fails {
            header.push_str(" fails ");
            header.push_str(&type_text(ty));
        }
        self.block(&header, comment, &f.body);
    }

    fn member(&mut self, member: &Member) {
        self.comments(&member.comments);
        let comment = member.comment_after.as_deref();
        match &member.kind {
            MemberKind::Field(f) | MemberKind::State(f) | MemberKind::Prop(f) => {
                let keyword = match member.kind {
                    MemberKind::State(_) => "state ",
                    MemberKind::Prop(_) => "prop ",
                    _ => "",
                };
                let mut text = format!("{}{}{}", visibility(f.vis), keyword, f.name);
                if let Some(ty) = &f.ty {
                    text.push_str(": ");
                    text.push_str(&type_text(ty));
                }
                if let Some(value) = &f.default {
                    text.push_str(" = ");
                    text.push_str(&expr(value, level::ANY));
                }
                self.line(&text, comment);
            }
            MemberKind::Event { vis, name } => {
                self.line(&format!("{}event {name}", visibility(*vis)), comment);
            }
            MemberKind::Method(f) => self.function(f, comment),
            MemberKind::View(body) => self.block("view", comment, body),
            MemberKind::Drop(body) => self.block("drop", comment, body),
        }
    }

    fn variant(&mut self, variant: &Variant) {
        self.comments(&variant.comments);
        let mut text = variant.name.clone();
        if !variant.data.is_empty() {
            let data: Vec<String> = variant.data.iter().map(type_text).collect();
            text = format!("{text}({})", data.join(", "));
        }
        self.line(&text, variant.comment_after.as_deref());
    }
}

fn visibility(vis: Visibility) -> &'static str {
    match vis {
        Visibility::Private => "",
        Visibility::Package => "pub(pkg) ",
        Visibility::Public => "pub ",
    }
}

fn type_text(ty: &Type) -> String {
    match ty {
        Type::Named { name, args } if args.is_empty() => name.clone(),
        Type::Named { name, args } => {
            let args: Vec<String> = args.iter().map(type_text).collect();
            format!("{name}[{}]", args.join(", "))
        }
        Type::Optional(inner) => format!("{}?", type_text(inner)),
        Type::Weak(inner) => format!("weak {}", type_text(inner)),
    }
}

fn param(p: &Param) -> String {
    let mut text = p.name.clone();
    if let Some(ty) = &p.ty {
        text.push_str(": ");
        text.push_str(&type_text(ty));
    }
    if let Some(value) = &p.default {
        text.push_str(" = ");
        text.push_str(&expr(value, level::ANY));
    }
    text
}

fn symbol(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "and",
        BinOp::Or => "or",
    }
}

fn level_of(kind: &ExprKind) -> u8 {
    match kind {
        ExprKind::Lambda(..) => level::ANY,
        ExprKind::Binary(op, ..) => match op {
            BinOp::Or => level::OR,
            BinOp::And => level::AND,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => level::COMPARE,
            BinOp::Add | BinOp::Sub => level::ADD,
            BinOp::Mul | BinOp::Div | BinOp::Rem => level::MULTIPLY,
        },
        ExprKind::Not(_) => level::NOT,
        ExprKind::Range(..) => level::RANGE,
        ExprKind::Negate(_) | ExprKind::Try(_) | ExprKind::Await(_) => level::UNARY,
        ExprKind::Call(..) | ExprKind::Member(..) | ExprKind::Index(..) => level::POSTFIX,
        _ => level::PRIMARY,
    }
}

fn list(items: &[Expr]) -> String {
    let items: Vec<String> = items.iter().map(|e| expr(e, level::ANY)).collect();
    items.join(", ")
}

fn argument(a: &Arg) -> String {
    let value = expr(&a.value, level::ANY);
    match &a.name {
        Some(name) => format!("{name} = {value}"),
        None => value,
    }
}

/// Writes `e`, inside parentheses if it holds together less than `needed`.
fn expr(e: &Expr, needed: u8) -> String {
    let own = level_of(&e.kind);
    let text = match &e.kind {
        ExprKind::Int(v) => v.to_string(),
        ExprKind::Float(v) => {
            let mut text = v.to_string();
            if !text.contains('.') {
                text.push_str(".0");
            }
            text
        }
        ExprKind::Bool(v) => v.to_string(),
        ExprKind::None => "none".to_owned(),
        ExprKind::SelfValue => "self".to_owned(),
        ExprKind::Name(name) => name.clone(),
        ExprKind::Text(parts) => quoted(parts),
        ExprKind::Translatable(parts) => format!("t{}", quoted(parts)),
        ExprKind::Bytes(bytes) => {
            // Bytes literals come from source text, so they are UTF-8.
            let text = String::from_utf8_lossy(bytes).into_owned();
            format!("b{}", quoted(&[TextPart::Literal(text)]))
        }
        ExprKind::List(items) => format!("[{}]", list(items)),
        ExprKind::Map(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{}: {}", expr(k, level::ANY), expr(v, level::ANY)))
                .collect();
            format!("{{{}}}", entries.join(", "))
        }
        ExprKind::Tuple(items) => match items.as_slice() {
            [one] => format!("({},)", expr(one, level::ANY)),
            _ => format!("({})", list(items)),
        },
        ExprKind::Negate(inner) => format!("-{}", expr(inner, level::UNARY)),
        ExprKind::Not(inner) => format!("not {}", expr(inner, level::NOT)),
        ExprKind::Try(inner) => format!("try {}", expr(inner, level::UNARY)),
        ExprKind::Await(inner) => format!("await {}", expr(inner, level::UNARY)),
        ExprKind::Binary(op, left, right) => {
            // Chains group to the left; comparisons do not chain at all.
            let left_needs = if own == level::COMPARE { own + 1 } else { own };
            format!(
                "{} {} {}",
                expr(left, left_needs),
                symbol(*op),
                expr(right, own + 1)
            )
        }
        ExprKind::Range(from, to) => {
            format!("{}..{}", expr(from, level::ADD), expr(to, level::ADD))
        }
        ExprKind::Call(callee, args) => {
            let args: Vec<String> = args.iter().map(argument).collect();
            format!("{}({})", expr(callee, level::POSTFIX), args.join(", "))
        }
        ExprKind::Member(base, name) => {
            // `1.x` would read as a number.
            let number = matches!(base.kind, ExprKind::Int(_) | ExprKind::Float(_));
            let needed = if number {
                level::PRIMARY + 1
            } else {
                level::POSTFIX
            };
            format!("{}.{name}", expr(base, needed))
        }
        ExprKind::Index(base, index) => format!(
            "{}[{}]",
            expr(base, level::POSTFIX),
            expr(index, level::ANY)
        ),
        ExprKind::Lambda(params, body) => {
            let params: Vec<String> = params.iter().map(param).collect();
            format!("fn({}): {}", params.join(", "), expr(body, level::ANY))
        }
    };
    if own < needed {
        format!("({text})")
    } else {
        text
    }
}

fn quoted(parts: &[TextPart]) -> String {
    let mut out = String::from('"');
    for part in parts {
        match part {
            TextPart::Literal(text) => {
                for c in text.chars() {
                    match c {
                        '\n' => out.push_str("\\n"),
                        '\t' => out.push_str("\\t"),
                        '\r' => out.push_str("\\r"),
                        '"' | '\\' | '{' | '}' => {
                            out.push('\\');
                            out.push(c);
                        }
                        other => out.push(other),
                    }
                }
            }
            TextPart::Expr(e) => {
                out.push('{');
                out.push_str(&expr(e, level::ANY));
                out.push('}');
            }
        }
    }
    out.push('"');
    out
}
