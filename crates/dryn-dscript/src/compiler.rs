// SPDX-License-Identifier: Zlib

//! Type checker and bytecode compiler, in one pass over the tree.
//!
//! Types are inferred from left to right; an expected type flows downwards so that `[]` and
//! enum cases can be understood. Parts of the language that are not implemented yet are
//! reported with `E0200` instead of being accepted silently.

use std::collections::{HashMap, HashSet};

use dryn_vm::{BinOp as Op, Function as Code, Instr, OnError, Program, Reg, Step, Value};

use crate::ast::{
    Arg, BinOp, Block, Branch, Condition, DeclKind, Expr, ExprKind, Function, MemberKind, Module,
    Pattern, Pos, Stmt, StmtKind, TextPart, Type, Visibility,
};
use crate::error::Diagnostic;

type Res<T> = Result<T, Diagnostic>;

/// A call that can fail and still has no handler: its instruction and error type.
type Pending = Option<(usize, Ty)>;

/// Registers one function may use.
const MAX_REGISTERS: u32 = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Ty {
    Unit,
    Int,
    Float,
    Bool,
    Text,
    List(Box<Ty>),
    Record(usize),
    /// `enum` or `choice`; the table says which.
    Enum(usize),
    Optional(Box<Ty>),
}

struct FieldInfo<'a> {
    name: &'a str,
    ty: Ty,
    default: Option<&'a Expr>,
    public: bool,
}

struct RecordInfo<'a> {
    name: &'a str,
    fields: Vec<FieldInfo<'a>>,
}

struct EnumInfo<'a> {
    name: &'a str,
    cases: Vec<&'a str>,
    /// Data types of each case; only a `choice` has any.
    data: Vec<Vec<Ty>>,
    with_data: bool,
}

struct ParamInfo<'a> {
    name: &'a str,
    ty: Ty,
    default: Option<&'a Expr>,
}

struct Signature<'a> {
    params: Vec<ParamInfo<'a>>,
    ret: Ty,
    fails: Option<Ty>,
}

#[derive(Default)]
struct Tables<'a> {
    records: Vec<RecordInfo<'a>>,
    enums: Vec<EnumInfo<'a>>,
    record_ids: HashMap<&'a str, usize>,
    enum_ids: HashMap<&'a str, usize>,
    signatures: Vec<Signature<'a>>,
    function_ids: HashMap<&'a str, usize>,
    consts: HashMap<&'a str, &'a Expr>,
    constants: Vec<Value>,
    /// Set while compiling a `const` or a default, where nothing may be called or created.
    constant_context: bool,
}

#[derive(Debug, Clone)]
struct Local {
    reg: Reg,
    ty: Ty,
    mutable: bool,
}

/// An open `try:` block.
struct TryBlock {
    /// Register that receives the error.
    reg: Reg,
    /// Error type, fixed by the first thing that can fail.
    ty: Option<Ty>,
    /// Calls and jumps that must end at the `catch`.
    patches: Vec<usize>,
}

struct Loop {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

/// State of the function being compiled.
struct Body {
    code: Vec<Instr>,
    lines: Vec<u32>,
    scopes: Vec<HashMap<String, Local>>,
    next: Reg,
    high: Reg,
    line: u32,
    ret: Ty,
    loops: Vec<Loop>,
    fails: Option<Ty>,
    top_level: bool,
    tries: Vec<TryBlock>,
}

impl Body {
    fn new(ret: Ty) -> Self {
        Self {
            code: Vec::new(),
            lines: Vec::new(),
            scopes: vec![HashMap::new()],
            next: 0,
            high: 0,
            line: 0,
            ret,
            loops: Vec::new(),
            fails: None,
            top_level: false,
            tries: Vec::new(),
        }
    }

    fn emit(&mut self, i: Instr) -> usize {
        self.code.push(i);
        self.lines.push(self.line);
        self.code.len() - 1
    }

    fn here(&self) -> usize {
        self.code.len()
    }

    fn patch(&mut self, at: usize, target: usize) {
        if let Some(
            Instr::Jump { to }
            | Instr::JumpIfFalse { to, .. }
            | Instr::JumpIfTrue { to, .. }
            | Instr::JumpIfNone { to, .. }
            | Instr::Call {
                on_error: Some(OnError { to, .. }),
                ..
            },
        ) = self.code.get_mut(at)
        {
            *to = target;
        }
    }

    fn lookup(&self, name: &str) -> Option<&Local> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    fn finish(self, name: &str) -> Code {
        Code {
            name: name.to_owned(),
            registers: self.high,
            code: self.code,
            lines: self.lines,
        }
    }
}

fn error<T>(
    pos: Pos,
    code: &'static str,
    message: impl Into<String>,
    help: Option<&'static str>,
) -> Res<T> {
    Err(Diagnostic {
        code,
        pos,
        message: message.into(),
        help,
    })
}

fn unsupported<T>(pos: Pos, what: &str) -> Res<T> {
    error(
        pos,
        "E0200",
        format!("{what} is not supported yet"),
        Some("it is planned; see the M2 report"),
    )
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Checks a parsed module and compiles it to bytecode.
///
/// # Errors
///
/// Returns the first [`Diagnostic`] found: an unknown name, a type that does not match, or a
/// part of the language that is not implemented yet.
pub fn compile(module: &Module) -> Res<Program> {
    let mut t = Tables::default();
    declare_types(&mut t, module)?;
    let functions = declare_functions(&mut t, module)?;

    let mut compiled = Vec::with_capacity(functions.len() + 1);
    let mut main = Body::new(Ty::Unit);
    main.top_level = true;
    for stmt in &module.body {
        match &stmt.kind {
            StmtKind::Function(_) | StmtKind::Type { .. } | StmtKind::Enum { .. } => {}
            _ => t.statement(&mut main, stmt)?,
        }
    }
    main.emit(Instr::Return { src: None });
    compiled.push(main.finish("main"));

    for (pos, f) in functions {
        compiled.push(t.function(pos, f)?);
    }
    Ok(Program {
        functions: compiled,
        constants: t.constants,
        enums: t
            .enums
            .iter()
            .map(|e| e.cases.iter().map(|c| (*c).to_owned()).collect())
            .collect(),
    })
}

/// First pass: names of types and cases, then field types.
fn declare_types<'a>(t: &mut Tables<'a>, module: &'a Module) -> Res<()> {
    let mut seen = HashSet::new();
    for stmt in &module.body {
        let name = match &stmt.kind {
            StmtKind::Type { by_ref: true, .. } => return unsupported(stmt.pos, "`ref type`"),
            StmtKind::Type { name, .. } => {
                t.record_ids.insert(name, t.records.len());
                t.records.push(RecordInfo {
                    name,
                    fields: Vec::new(),
                });
                name
            }
            StmtKind::Enum {
                name,
                variants,
                with_data,
                ..
            } => {
                let mut cases: Vec<&str> = Vec::new();
                for v in variants {
                    if cases.contains(&v.name.as_str()) {
                        return error(stmt.pos, "E0201", format!("`{}` repeats", v.name), None);
                    }
                    cases.push(&v.name);
                }
                t.enum_ids.insert(name, t.enums.len());
                t.enums.push(EnumInfo {
                    name,
                    cases,
                    data: Vec::new(),
                    with_data: *with_data,
                });
                name
            }
            StmtKind::Function(f) => &f.name,
            _ => continue,
        };
        if !seen.insert(name.as_str()) {
            return error(
                stmt.pos,
                "E0201",
                format!("`{name}` is declared twice"),
                None,
            );
        }
    }
    for stmt in &module.body {
        let StmtKind::Enum { name, variants, .. } = &stmt.kind else {
            continue;
        };
        let mut data = Vec::with_capacity(variants.len());
        for v in variants {
            let types: Res<Vec<Ty>> = v.data.iter().map(|ty| t.resolve(ty, stmt.pos)).collect();
            data.push(types?);
        }
        if let Some(id) = t.enum_ids.get(name.as_str()) {
            t.enums[*id].data = data;
        }
    }
    for stmt in &module.body {
        let StmtKind::Type { name, members, .. } = &stmt.kind else {
            continue;
        };
        let mut fields: Vec<FieldInfo<'a>> = Vec::new();
        for member in members {
            let field = match &member.kind {
                MemberKind::Field(f) => f,
                MemberKind::Method(_) => return unsupported(stmt.pos, "a method"),
                MemberKind::Drop(_) => return unsupported(stmt.pos, "`drop`"),
            };
            let written = field
                .ty
                .as_ref()
                .map(|ty| t.resolve(ty, stmt.pos))
                .transpose()?;
            let ty = match (written, &field.default) {
                (written, Some(value)) => t.constant_type(value, written.as_ref())?,
                (Some(ty), None) => ty,
                (None, None) => return error(stmt.pos, "E0202", "a field needs a type", None),
            };
            if fields.iter().any(|f| f.name == field.name) {
                return error(stmt.pos, "E0201", format!("`{}` repeats", field.name), None);
            }
            fields.push(FieldInfo {
                name: &field.name,
                ty,
                default: field.default.as_ref(),
                public: field.vis != Visibility::Private,
            });
        }
        if let Some(id) = t.record_ids.get(name.as_str()) {
            t.records[*id].fields = fields;
        }
    }
    Ok(())
}

/// Second pass: constants and function signatures.
fn declare_functions<'a>(t: &mut Tables<'a>, module: &'a Module) -> Res<Vec<(Pos, &'a Function)>> {
    let mut functions = Vec::new();
    for stmt in &module.body {
        match &stmt.kind {
            StmtKind::Declare {
                kind: DeclKind::Const,
                names,
                value,
                ..
            } => {
                t.constant_type(value, None)?;
                if let [name] = names.as_slice() {
                    t.consts.insert(name, value);
                }
            }
            StmtKind::Function(f) => {
                let fails = f
                    .fails
                    .as_ref()
                    .map(|ty| t.resolve(ty, stmt.pos))
                    .transpose()?;
                let mut params: Vec<ParamInfo<'a>> = Vec::new();
                for p in &f.params {
                    let written = p.ty.as_ref().map(|ty| t.resolve(ty, p.pos)).transpose()?;
                    let ty = match (written, &p.default) {
                        (written, Some(value)) => t.constant_type(value, written.as_ref())?,
                        (Some(ty), None) => ty,
                        (None, None) => {
                            return error(
                                p.pos,
                                "E0202",
                                format!("parameter `{}` needs a type", p.name),
                                Some("write `name: Type`"),
                            );
                        }
                    };
                    if params.iter().any(|q| q.name == p.name) {
                        return error(p.pos, "E0201", format!("`{}` repeats", p.name), None);
                    }
                    params.push(ParamInfo {
                        name: &p.name,
                        ty,
                        default: p.default.as_ref(),
                    });
                }
                let ret = match &f.ret {
                    Some(ty) => t.resolve(ty, stmt.pos)?,
                    None => Ty::Unit,
                };
                functions.push((stmt.pos, f));
                // Function 0 is the top level.
                t.function_ids.insert(&f.name, functions.len());
                t.signatures.push(Signature { params, ret, fails });
            }
            _ => {}
        }
    }
    Ok(functions)
}

/// Whether every path through the block ends in `return`.
fn always_returns(block: &Block) -> bool {
    block.last().is_some_and(|s| match &s.kind {
        StmtKind::Return(_) | StmtKind::Fail(_) => true,
        StmtKind::Try { body, handler, .. } => always_returns(body) && always_returns(handler),
        StmtKind::If {
            branches,
            otherwise: Some(otherwise),
            ..
        } => branches.iter().all(|b| always_returns(&b.body)) && always_returns(otherwise),
        // `match` was already checked to cover every case.
        StmtKind::Match { arms, .. } => arms.iter().all(|a| always_returns(&a.body)),
        _ => false,
    })
}

impl<'a> Tables<'a> {
    fn name_of(&self, ty: &Ty) -> String {
        match ty {
            Ty::Unit => "nothing".to_owned(),
            Ty::Int => "Int".to_owned(),
            Ty::Float => "Float".to_owned(),
            Ty::Bool => "Bool".to_owned(),
            Ty::Text => "Text".to_owned(),
            Ty::List(inner) => format!("List[{}]", self.name_of(inner)),
            Ty::Record(i) => self.records[*i].name.to_owned(),
            Ty::Enum(i) => self.enums[*i].name.to_owned(),
            Ty::Optional(inner) => format!("{}?", self.name_of(inner)),
        }
    }

    fn mismatch<T>(&self, pos: Pos, wanted: &Ty, found: &Ty) -> Res<T> {
        error(
            pos,
            "E0203",
            format!(
                "expected {}, found {}",
                self.name_of(wanted),
                self.name_of(found)
            ),
            None,
        )
    }

    fn require(&self, pos: Pos, wanted: &Ty, found: &Ty) -> Res<()> {
        // A `T` is also a valid `T?`.
        if wanted == found || matches!(wanted, Ty::Optional(inner) if **inner == *found) {
            Ok(())
        } else {
            self.mismatch(pos, wanted, found)
        }
    }

    fn resolve(&self, ty: &Type, pos: Pos) -> Res<Ty> {
        let (name, args) = match ty {
            Type::Named { name, args } => (name, args),
            Type::Weak(_) => return unsupported(pos, "`weak`"),
            Type::Optional(inner) => {
                let inner = self.resolve(inner, pos)?;
                if matches!(inner, Ty::Optional(_)) {
                    return error(pos, "E0204", "a type can only be optional once", None);
                }
                return Ok(Ty::Optional(Box::new(inner)));
            }
        };
        let simple = match name.as_str() {
            "Int" => Some(Ty::Int),
            "Float" => Some(Ty::Float),
            "Bool" => Some(Ty::Bool),
            "Text" => Some(Ty::Text),
            "List" => {
                let [inner] = args.as_slice() else {
                    return error(pos, "E0204", "`List` takes one type: `List[Int]`", None);
                };
                return Ok(Ty::List(Box::new(self.resolve(inner, pos)?)));
            }
            "Map" | "Bytes" | "Time" | "Duration" => {
                return unsupported(pos, &format!("`{name}`"));
            }
            _ => None,
        };
        let found = simple
            .or_else(|| self.record_ids.get(name.as_str()).map(|i| Ty::Record(*i)))
            .or_else(|| self.enum_ids.get(name.as_str()).map(|i| Ty::Enum(*i)));
        match found {
            Some(t) if args.is_empty() => Ok(t),
            _ => error(pos, "E0204", format!("unknown type `{name}`"), None),
        }
    }

    /// Compiles something that may only use literals and constants, never the local
    /// variables around the place where it is used.
    fn constant_expr(
        &mut self,
        b: &mut Body,
        value: &'a Expr,
        expected: Option<&Ty>,
    ) -> Res<(Reg, Ty)> {
        let scopes = std::mem::replace(&mut b.scopes, vec![HashMap::new()]);
        let outer = std::mem::replace(&mut self.constant_context, true);
        let result = self.expr(b, value, expected);
        self.constant_context = outer;
        b.scopes = scopes;
        result
    }

    /// Checks a `const` or default value and returns its type.
    fn constant_type(&mut self, value: &'a Expr, expected: Option<&Ty>) -> Res<Ty> {
        let mut scratch = Body::new(Ty::Unit);
        let (_, ty) = self.constant_expr(&mut scratch, value, expected)?;
        if let Some(wanted) = expected {
            self.require(value.pos, wanted, &ty)?;
            return Ok(wanted.clone());
        }
        Ok(ty)
    }

    fn register(b: &mut Body, pos: Pos, n: u32) -> Res<Reg> {
        let first = b.next;
        b.next = b.next.saturating_add(n);
        if b.next > MAX_REGISTERS {
            return error(
                pos,
                "E0206",
                "this function is too large",
                Some("split it into smaller functions"),
            );
        }
        b.high = b.high.max(b.next);
        Ok(first)
    }

    fn constant(&mut self, b: &mut Body, pos: Pos, value: Value) -> Res<Reg> {
        let k = count(self.constants.len());
        self.constants.push(value);
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::Const { dst, k });
        Ok(dst)
    }

    fn function(&mut self, pos: Pos, f: &'a Function) -> Res<Code> {
        let id = self.function_ids[f.name.as_str()] - 1;
        let ret = self.signatures[id].ret.clone();
        let mut b = Body::new(ret.clone());
        b.fails.clone_from(&self.signatures[id].fails);
        b.line = pos.line;
        let params: Vec<(&str, Ty)> = self.signatures[id]
            .params
            .iter()
            .map(|p| (p.name, p.ty.clone()))
            .collect();
        for (name, ty) in params {
            let reg = Self::register(&mut b, pos, 1)?;
            let local = Local {
                reg,
                ty,
                mutable: false,
            };
            b.scopes[0].insert(name.to_owned(), local);
        }
        for stmt in &f.body {
            self.statement(&mut b, stmt)?;
        }
        if ret != Ty::Unit && !always_returns(&f.body) {
            return error(
                pos,
                "E0207",
                format!("`{}` does not return a value on every path", f.name),
                Some("end every branch with `return`"),
            );
        }
        b.emit(Instr::Return { src: None });
        Ok(b.finish(&f.name))
    }

    /// Compiles a block in its own scope and releases what it declared.
    fn scoped(&mut self, b: &mut Body, block: &'a Block) -> Res<()> {
        let mark = b.next;
        b.scopes.push(HashMap::new());
        for stmt in block {
            self.statement(b, stmt)?;
        }
        let scope = b.scopes.pop().unwrap_or_default();
        let holds_data = scope
            .values()
            .any(|l| !matches!(l.ty, Ty::Int | Ty::Float | Ty::Bool | Ty::Unit));
        if holds_data {
            b.emit(Instr::Clear {
                start: mark,
                count: b.next - mark,
            });
        }
        b.next = mark;
        Ok(())
    }

    fn declare(b: &mut Body, pos: Pos, name: &str, local: Local) -> Res<()> {
        if name == "print" {
            return error(pos, "E0201", "`print` is a built-in function", None);
        }
        let scope = b.scopes.last_mut();
        if scope.is_some_and(|s| s.insert(name.to_owned(), local).is_some()) {
            return error(
                pos,
                "E0201",
                format!("`{name}` is already declared here"),
                Some("use another name, or assign with `=`"),
            );
        }
        Ok(())
    }

    // One `match` arm per construct reads better than many small functions.
    #[allow(clippy::too_many_lines)]
    fn statement(&mut self, b: &mut Body, stmt: &'a Stmt) -> Res<()> {
        let pos = stmt.pos;
        b.line = pos.line;
        let mark = b.next;
        match &stmt.kind {
            StmtKind::Declare {
                kind,
                names,
                ty,
                value,
                ..
            } => {
                let [name] = names.as_slice() else {
                    return unsupported(pos, "declaring several names at once");
                };
                let wanted = ty.as_ref().map(|t| self.resolve(t, pos)).transpose()?;
                // The variable keeps the lowest free register; temporaries go above it.
                let reg = Self::register(b, pos, 1)?;
                let (src, found) = self.expr(b, value, wanted.as_ref())?;
                if let Some(wanted) = &wanted {
                    self.require(value.pos, wanted, &found)?;
                }
                if found == Ty::Unit {
                    return error(value.pos, "E0208", "this gives no value", None);
                }
                b.emit(Instr::Move { dst: reg, src });
                b.next = reg + 1;
                let mutable = *kind == DeclKind::Var;
                return Self::declare(
                    b,
                    pos,
                    name,
                    Local {
                        reg,
                        ty: wanted.unwrap_or(found),
                        mutable,
                    },
                );
            }
            StmtKind::Assign { target, op, value } => self.assign(b, target, *op, value)?,
            StmtKind::Expr(e) => self.effect(b, e)?,
            StmtKind::If {
                branches,
                otherwise,
                ..
            } => self.if_stmt(b, branches, otherwise.as_ref())?,
            StmtKind::While { cond, body } => {
                let start = b.here();
                let c = self.boolean(b, cond)?;
                let exit = b.emit(Instr::JumpIfFalse { cond: c, to: 0 });
                b.loops.push(Loop {
                    breaks: Vec::new(),
                    continues: Vec::new(),
                });
                self.scoped(b, body)?;
                b.emit(Instr::Jump { to: start });
                let end = b.here();
                b.patch(exit, end);
                Self::close_loop(b, start, end);
            }
            StmtKind::For { name, iter, body } => self.for_stmt(b, pos, name, iter, body)?,
            StmtKind::Match { value, arms } => self.match_stmt(b, pos, value, arms)?,
            StmtKind::Break | StmtKind::Continue => {
                let at = b.emit(Instr::Jump { to: 0 });
                let is_break = stmt.kind == StmtKind::Break;
                let Some(l) = b.loops.last_mut() else {
                    return error(
                        pos,
                        "E0209",
                        "`break` and `continue` only work in a loop",
                        None,
                    );
                };
                if is_break {
                    l.breaks.push(at);
                } else {
                    l.continues.push(at);
                }
            }
            StmtKind::Return(value) => {
                let wanted = b.ret.clone();
                let src = match value {
                    Some(e) => {
                        if wanted == Ty::Unit {
                            return error(
                                pos,
                                "E0210",
                                "this function does not return a value",
                                Some("declare the return type with `-> Type`"),
                            );
                        }
                        let (r, found) = self.expr(b, e, Some(&wanted))?;
                        self.require(e.pos, &wanted, &found)?;
                        Some(r)
                    }
                    None if wanted != Ty::Unit => {
                        return error(pos, "E0210", "`return` needs a value here", None);
                    }
                    None => None,
                };
                b.emit(Instr::Return { src });
            }
            StmtKind::Function(_) | StmtKind::Type { .. } | StmtKind::Enum { .. } => {
                return error(
                    pos,
                    "E0211",
                    "declare this at the top level of the file",
                    None,
                );
            }
            StmtKind::Fail(value) => self.fail(b, pos, value)?,
            StmtKind::Try {
                body,
                name,
                handler,
                ..
            } => self.try_stmt(b, pos, body, name, handler)?,
            StmtKind::Import { .. } | StmtKind::FromImport { .. } => {
                return unsupported(pos, "`import`");
            }
        }
        b.next = mark;
        Ok(())
    }

    fn close_loop(b: &mut Body, again: usize, end: usize) {
        if let Some(l) = b.loops.pop() {
            for at in l.breaks {
                b.patch(at, end);
            }
            for at in l.continues {
                b.patch(at, again);
            }
        }
    }

    fn boolean(&mut self, b: &mut Body, e: &'a Expr) -> Res<Reg> {
        let (r, ty) = self.expr(b, e, Some(&Ty::Bool))?;
        self.require(e.pos, &Ty::Bool, &ty)?;
        Ok(r)
    }

    fn if_stmt(
        &mut self,
        b: &mut Body,
        branches: &'a [Branch],
        otherwise: Option<&'a Block>,
    ) -> Res<()> {
        let mut ends = Vec::new();
        for branch in branches {
            let skip = match &branch.cond {
                Condition::Expr(cond) => {
                    b.line = cond.pos.line;
                    let c = self.boolean(b, cond)?;
                    let skip = b.emit(Instr::JumpIfFalse { cond: c, to: 0 });
                    self.scoped(b, &branch.body)?;
                    skip
                }
                Condition::Let { name, value } => {
                    b.line = value.pos.line;
                    let mark = b.next;
                    let reg = Self::register(b, value.pos, 1)?;
                    let (src, ty) = self.expr(b, value, None)?;
                    let Ty::Optional(inner) = ty else {
                        return error(
                            value.pos,
                            "E0203",
                            "`if let` needs an optional value `T?`",
                            None,
                        );
                    };
                    b.emit(Instr::Move { dst: reg, src });
                    let skip = b.emit(Instr::JumpIfNone { cond: reg, to: 0 });
                    b.scopes.push(HashMap::new());
                    let local = Local {
                        reg,
                        ty: *inner,
                        mutable: false,
                    };
                    Self::declare(b, value.pos, name, local)?;
                    self.scoped(b, &branch.body)?;
                    b.scopes.pop();
                    b.next = mark;
                    skip
                }
            };
            ends.push(b.emit(Instr::Jump { to: 0 }));
            let next = b.here();
            b.patch(skip, next);
        }
        if let Some(block) = otherwise {
            self.scoped(b, block)?;
        }
        let end = b.here();
        for at in ends {
            b.patch(at, end);
        }
        Ok(())
    }

    fn for_stmt(
        &mut self,
        b: &mut Body,
        pos: Pos,
        name: &str,
        iter: &'a Expr,
        body: &'a Block,
    ) -> Res<()> {
        let mark = b.next;
        // `index` walks the range or the list; `limit` is the end of the range.
        let index = Self::register(b, pos, 1)?;
        let limit = Self::register(b, pos, 1)?;
        let item = Self::register(b, pos, 1)?;
        let one = self.constant(b, pos, Value::Int(1))?;
        let test = Self::register(b, pos, 1)?;
        let (list, item_ty, start) = if let ExprKind::Range(from, to) = &iter.kind {
            for (e, dst) in [(from, index), (to, limit)] {
                let (r, ty) = self.expr(b, e, Some(&Ty::Int))?;
                self.require(e.pos, &Ty::Int, &ty)?;
                b.emit(Instr::Move { dst, src: r });
            }
            let start = b.here();
            b.emit(Instr::Bin {
                op: Op::Lt,
                dst: test,
                a: index,
                b: limit,
            });
            (None, Ty::Int, start)
        } else {
            let (r, ty) = self.expr(b, iter, None)?;
            let Ty::List(inner) = ty else {
                return error(iter.pos, "E0203", "`for` needs a list or a range", None);
            };
            // A copy, so changing the variable inside the loop does not change the loop.
            let list = Self::register(b, pos, 1)?;
            b.emit(Instr::Move { dst: list, src: r });
            let zero = self.constant(b, pos, Value::Int(0))?;
            b.emit(Instr::Move {
                dst: index,
                src: zero,
            });
            (Some(list), *inner, b.here())
        };
        // Leaving a list loop happens when the index reaches the length.
        let exit = if let Some(list) = list {
            b.emit(Instr::AtEnd {
                dst: test,
                list,
                index,
            });
            b.emit(Instr::JumpIfTrue { cond: test, to: 0 })
        } else {
            b.emit(Instr::JumpIfFalse { cond: test, to: 0 })
        };
        match list {
            Some(list) => b.emit(Instr::Get {
                dst: item,
                obj: list,
                step: Step::Index(index),
            }),
            None => b.emit(Instr::Move {
                dst: item,
                src: index,
            }),
        };
        b.loops.push(Loop {
            breaks: Vec::new(),
            continues: Vec::new(),
        });
        b.scopes.push(HashMap::new());
        Self::declare(
            b,
            pos,
            name,
            Local {
                reg: item,
                ty: item_ty,
                mutable: false,
            },
        )?;
        self.scoped(b, body)?;
        b.scopes.pop();
        let again = b.here();
        b.emit(Instr::Bin {
            op: Op::Add,
            dst: index,
            a: index,
            b: one,
        });
        b.emit(Instr::Jump { to: start });
        let end = b.here();
        b.patch(exit, end);
        Self::close_loop(b, again, end);
        b.emit(Instr::Clear {
            start: mark,
            count: b.next - mark,
        });
        b.next = mark;
        Ok(())
    }

    // One `match` arm per construct reads better than many small functions.
    #[allow(
        clippy::too_many_lines,
        clippy::many_single_char_names,
        clippy::single_match_else
    )]
    fn match_stmt(
        &mut self,
        b: &mut Body,
        pos: Pos,
        value: &'a Expr,
        arms: &'a [crate::ast::Arm],
    ) -> Res<()> {
        let (r, ty) = self.expr(b, value, None)?;
        if !matches!(ty, Ty::Int | Ty::Text | Ty::Bool | Ty::Enum(_)) {
            return error(
                value.pos,
                "E0203",
                format!("cannot `match` {}", self.name_of(&ty)),
                None,
            );
        }
        let subject = Self::register(b, pos, 1)?;
        b.emit(Instr::Move {
            dst: subject,
            src: r,
        });
        let test = Self::register(b, pos, 1)?;
        // A `choice` is compared by its case, kept as the first element of the value.
        let choice = matches!(ty, Ty::Enum(id) if self.enums[id].with_data);
        let tag = if choice {
            let tag = Self::register(b, pos, 1)?;
            b.emit(Instr::Get {
                dst: tag,
                obj: subject,
                step: Step::Field(0),
            });
            tag
        } else {
            subject
        };
        let mut ends = Vec::new();
        let mut cases = HashSet::new();
        let mut booleans = HashSet::new();
        let mut catch_all = false;
        for arm in arms {
            b.line = arm.body.first().map_or(pos.line, |s| s.pos.line);
            if catch_all {
                return error(pos, "E0212", "an arm after `_` never runs", None);
            }
            let mut skips = Vec::new();
            let mut bound_names: Vec<(&str, Reg, Ty)> = Vec::new();
            let mark = b.next;
            match &arm.pattern {
                Pattern::Wildcard => catch_all = true,
                Pattern::Range(from, to) => {
                    for (e, op) in [(from, Op::Ge), (to, Op::Lt)] {
                        let (bound, found) = self.expr(b, e, Some(&ty))?;
                        self.require(e.pos, &Ty::Int, &ty)?;
                        self.require(e.pos, &ty, &found)?;
                        b.emit(Instr::Bin {
                            op,
                            dst: test,
                            a: subject,
                            b: bound,
                        });
                        skips.push(b.emit(Instr::JumpIfFalse { cond: test, to: 0 }));
                    }
                }
                Pattern::Value(e) => {
                    let case = match (&ty, &e.kind) {
                        // `loading` or `State.loading`.
                        (Ty::Enum(_), ExprKind::Name(n)) => Some(n),
                        (Ty::Enum(id), ExprKind::Member(base, n)) if matches!(&base.kind, ExprKind::Name(e) if e == self.enums[*id].name) => {
                            Some(n)
                        }
                        _ => None,
                    };
                    let wanted = match (&ty, case) {
                        (Ty::Enum(id), Some(n)) => {
                            let Some(c) = self.enums[*id].cases.iter().position(|c| c == n) else {
                                return error(
                                    e.pos,
                                    "E0213",
                                    format!("`{}` has no case `{n}`", self.enums[*id].name),
                                    None,
                                );
                            };
                            if self.enums[*id].data.get(c).is_some_and(|d| !d.is_empty()) {
                                return error(
                                    e.pos,
                                    "E0216",
                                    format!("`{n}` carries data"),
                                    Some("name it: `case(value):`"),
                                );
                            }
                            if !cases.insert(c) {
                                return error(e.pos, "E0212", "this case repeats", None);
                            }
                            self.constant(b, e.pos, Value::Case(count(c)))?
                        }
                        _ => {
                            if let ExprKind::Name(n) = &e.kind
                                && !self.consts.contains_key(n.as_str())
                            {
                                return error(
                                    e.pos,
                                    "E0225",
                                    "a pattern must be a value, a constant or `_`",
                                    None,
                                );
                            }
                            let (bound, found) = self.expr(b, e, Some(&ty))?;
                            self.require(e.pos, &ty, &found)?;
                            if let ExprKind::Bool(v) = e.kind {
                                booleans.insert(v);
                            }
                            bound
                        }
                    };
                    b.emit(Instr::Bin {
                        op: Op::Eq,
                        dst: test,
                        a: tag,
                        b: wanted,
                    });
                    skips.push(b.emit(Instr::JumpIfFalse { cond: test, to: 0 }));
                }
                Pattern::Case { name, bindings } => {
                    let Ty::Enum(id) = ty else {
                        return error(pos, "E0213", "only a `choice` case carries data", None);
                    };
                    let Some(c) = self.enums[id].cases.iter().position(|c| c == name) else {
                        return error(
                            pos,
                            "E0213",
                            format!("`{}` has no case `{name}`", self.enums[id].name),
                            None,
                        );
                    };
                    let data = self.enums[id].data[c].clone();
                    if data.len() != bindings.len() {
                        return error(
                            pos,
                            "E0216",
                            format!("`{name}` carries {} value(s)", data.len()),
                            None,
                        );
                    }
                    if !cases.insert(c) {
                        return error(pos, "E0212", "this case repeats", None);
                    }
                    let wanted = self.constant(b, pos, Value::Case(count(c)))?;
                    b.emit(Instr::Bin {
                        op: Op::Eq,
                        dst: test,
                        a: tag,
                        b: wanted,
                    });
                    skips.push(b.emit(Instr::JumpIfFalse { cond: test, to: 0 }));
                    for (at, (binding, ty)) in (1..).zip(bindings.iter().zip(data)) {
                        let dst = Self::register(b, pos, 1)?;
                        b.emit(Instr::Get {
                            dst,
                            obj: subject,
                            step: Step::Field(at),
                        });
                        bound_names.push((binding, dst, ty));
                    }
                }
            }
            b.scopes.push(HashMap::new());
            for (name, reg, ty) in bound_names {
                let local = Local {
                    reg,
                    ty,
                    mutable: false,
                };
                Self::declare(b, pos, name, local)?;
            }
            self.scoped(b, &arm.body)?;
            b.scopes.pop();
            b.next = mark;
            ends.push(b.emit(Instr::Jump { to: 0 }));
            let next = b.here();
            for at in skips {
                b.patch(at, next);
            }
        }
        let complete = catch_all
            || match ty {
                Ty::Enum(id) => cases.len() == self.enums[id].cases.len(),
                Ty::Bool => booleans.len() == 2,
                _ => false,
            };
        if !complete {
            return error(
                pos,
                "E0214",
                "`match` does not cover every case",
                Some("add the missing cases, or `_:`"),
            );
        }
        let end = b.here();
        for at in ends {
            b.patch(at, end);
        }
        Ok(())
    }

    /// An expression used as a statement: only calls make sense.
    fn effect(&mut self, b: &mut Body, e: &'a Expr) -> Res<()> {
        if let ExprKind::Try(_) = e.kind {
            self.expr(b, e, None)?;
            return Ok(());
        }
        let ExprKind::Call(callee, args) = &e.kind else {
            return error(e.pos, "E0215", "this value is not used", None);
        };
        match &callee.kind {
            ExprKind::Name(n) if n == "print" => {
                let [Arg { name: None, value }] = args.as_slice() else {
                    return error(e.pos, "E0216", "`print` takes one value", None);
                };
                let (src, ty) = self.expr(b, value, None)?;
                let enum_id = self.printable(value.pos, &ty)?;
                b.emit(Instr::Print { src, enum_id });
            }
            ExprKind::Member(target, method) if method == "push" => {
                let (root, path, ty) = self.place(b, target)?;
                let Ty::List(inner) = ty else {
                    return error(target.pos, "E0203", "only a list has `push`", None);
                };
                let [Arg { name: None, value }] = args.as_slice() else {
                    return error(e.pos, "E0216", "`push` takes one value", None);
                };
                let (src, found) = self.expr(b, value, Some(&inner))?;
                self.require(value.pos, &inner, &found)?;
                b.emit(Instr::Push { root, path, src });
            }
            _ => {
                self.expr(b, e, None)?;
            }
        }
        Ok(())
    }

    /// Enum id for printing, or an error for types without a text form.
    fn printable(&self, pos: Pos, ty: &Ty) -> Res<Option<u32>> {
        match ty {
            Ty::Int | Ty::Float | Ty::Bool | Ty::Text => Ok(None),
            Ty::Enum(i) if !self.enums[*i].with_data => Ok(Some(count(*i))),
            _ => error(
                pos,
                "E0217",
                format!("{} has no text form", self.name_of(ty)),
                Some("show its fields or elements one by one"),
            ),
        }
    }

    fn field(&self, pos: Pos, ty: &Ty, name: &str) -> Res<(u32, Ty)> {
        let Ty::Record(id) = ty else {
            return error(
                pos,
                "E0218",
                format!("{} has no member `{name}`", self.name_of(ty)),
                None,
            );
        };
        let record = &self.records[*id];
        let Some(i) = record.fields.iter().position(|f| f.name == name) else {
            return error(
                pos,
                "E0218",
                format!("`{}` has no field `{name}`", record.name),
                None,
            );
        };
        if !record.fields[i].public {
            return error(
                pos,
                "E0219",
                format!("field `{name}` of `{}` is private", record.name),
                Some("declare it with `pub` to use it outside the type"),
            );
        }
        Ok((count(i), record.fields[i].ty.clone()))
    }

    /// Resolves something that can be modified: a `var`, or a field or element inside one.
    fn place(&mut self, b: &mut Body, e: &'a Expr) -> Res<(Reg, Vec<Step>, Ty)> {
        match &e.kind {
            ExprKind::Name(name) => match b.lookup(name) {
                Some(l) if l.mutable => Ok((l.reg, Vec::new(), l.ty.clone())),
                Some(_) => error(
                    e.pos,
                    "E0220",
                    format!("`{name}` cannot change"),
                    Some("declare it with `var`"),
                ),
                None => error(e.pos, "E0221", format!("unknown name `{name}`"), None),
            },
            ExprKind::Member(base, name) => {
                let (root, mut path, ty) = self.place(b, base)?;
                let (i, ty) = self.field(e.pos, &ty, name)?;
                path.push(Step::Field(i));
                Ok((root, path, ty))
            }
            ExprKind::Index(base, index) => {
                let (root, mut path, ty) = self.place(b, base)?;
                let Ty::List(inner) = ty else {
                    return error(e.pos, "E0203", "only a list can be indexed", None);
                };
                let (r, found) = self.expr(b, index, Some(&Ty::Int))?;
                self.require(index.pos, &Ty::Int, &found)?;
                // A private copy, so the index cannot change before it is used.
                let at = Self::register(b, e.pos, 1)?;
                b.emit(Instr::Move { dst: at, src: r });
                path.push(Step::Index(at));
                Ok((root, path, *inner))
            }
            _ => error(e.pos, "E0222", "this cannot be modified", None),
        }
    }

    fn assign(
        &mut self,
        b: &mut Body,
        target: &'a Expr,
        op: Option<BinOp>,
        value: &'a Expr,
    ) -> Res<()> {
        let (root, path, ty) = self.place(b, target)?;
        let (mut src, found) = self.expr(b, value, Some(&ty))?;
        self.require(value.pos, &ty, &found)?;
        if let Some(op) = op {
            let mut current = root;
            for step in &path {
                let dst = Self::register(b, target.pos, 1)?;
                b.emit(Instr::Get {
                    dst,
                    obj: current,
                    step: *step,
                });
                current = dst;
            }
            let dst = Self::register(b, target.pos, 1)?;
            let (op, _) = self.operator(target.pos, op, &ty)?;
            b.emit(Instr::Bin {
                op,
                dst,
                a: current,
                b: src,
            });
            src = dst;
        }
        b.emit(Instr::Set { root, path, src });
        Ok(())
    }

    /// The instruction and result type of an operator on two values of type `ty`.
    fn operator(&self, pos: Pos, op: BinOp, ty: &Ty) -> Res<(Op, Ty)> {
        let number = matches!(ty, Ty::Int | Ty::Float);
        let ordered = number || *ty == Ty::Text;
        let (instr, ok, result) = match op {
            BinOp::Add => (Op::Add, number, ty.clone()),
            BinOp::Sub => (Op::Sub, number, ty.clone()),
            BinOp::Mul => (Op::Mul, number, ty.clone()),
            BinOp::Div => (Op::Div, number, ty.clone()),
            BinOp::Rem => (Op::Rem, number, ty.clone()),
            BinOp::Eq => (Op::Eq, *ty != Ty::Unit, Ty::Bool),
            BinOp::Ne => (Op::Ne, *ty != Ty::Unit, Ty::Bool),
            BinOp::Lt => (Op::Lt, ordered, Ty::Bool),
            BinOp::Le => (Op::Le, ordered, Ty::Bool),
            BinOp::Gt => (Op::Gt, ordered, Ty::Bool),
            BinOp::Ge => (Op::Ge, ordered, Ty::Bool),
            // Handled before, because they do not always evaluate the right side.
            BinOp::And | BinOp::Or => (Op::Eq, false, Ty::Bool),
        };
        if ok {
            Ok((instr, result))
        } else {
            error(
                pos,
                "E0223",
                format!("this operator does not work with {}", self.name_of(ty)),
                None,
            )
        }
    }

    /// Compiles an expression and returns the register holding it, with its type.
    // One `match` arm per construct reads better than many small functions.
    #[allow(clippy::too_many_lines)]
    fn expr(&mut self, b: &mut Body, e: &'a Expr, expected: Option<&Ty>) -> Res<(Reg, Ty)> {
        let pos = e.pos;
        Ok(match &e.kind {
            ExprKind::Int(v) => {
                let Ok(v) = i64::try_from(*v) else {
                    return error(pos, "E0113", "integer too large for `Int`", None);
                };
                (self.constant(b, pos, Value::Int(v))?, Ty::Int)
            }
            ExprKind::Float(v) => (self.constant(b, pos, Value::Float(*v))?, Ty::Float),
            ExprKind::Bool(v) => (self.constant(b, pos, Value::Bool(*v))?, Ty::Bool),
            ExprKind::Text(parts) => (self.text(b, pos, parts)?, Ty::Text),
            ExprKind::Name(name) => {
                if let Some(l) = b.lookup(name) {
                    (l.reg, l.ty.clone())
                } else if let Some(value) = self.consts.get(name.as_str()).copied() {
                    // Removed while compiling, so a constant cannot refer to itself forever.
                    let key = self.consts.keys().copied().find(|k| *k == name);
                    let key = key.unwrap_or_default();
                    self.consts.remove(key);
                    let result = self.constant_expr(b, value, expected);
                    self.consts.insert(key, value);
                    result?
                } else {
                    return error(
                        pos,
                        "E0221",
                        format!("unknown name `{name}`"),
                        Some("top-level variables are not visible inside functions yet"),
                    );
                }
            }
            ExprKind::Negate(inner) => {
                // `-9223372036854775808` only fits once negated.
                if let ExprKind::Int(v) = inner.kind
                    && v == i64::MIN.unsigned_abs()
                {
                    return Ok((self.constant(b, pos, Value::Int(i64::MIN))?, Ty::Int));
                }
                let (src, ty) = self.expr(b, inner, expected)?;
                if !matches!(ty, Ty::Int | Ty::Float) {
                    return error(pos, "E0223", "only numbers can be negated", None);
                }
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Neg { dst, src });
                (dst, ty)
            }
            ExprKind::Not(inner) => {
                let src = self.boolean(b, inner)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Not { dst, src });
                (dst, Ty::Bool)
            }
            ExprKind::Binary(BinOp::Or, left, right) => self.or(b, pos, left, right)?,
            ExprKind::Binary(op @ BinOp::And, left, right) => {
                let dst = Self::register(b, pos, 1)?;
                let l = self.boolean(b, left)?;
                b.emit(Instr::Move { dst, src: l });
                let skip = if *op == BinOp::And {
                    b.emit(Instr::JumpIfFalse { cond: dst, to: 0 })
                } else {
                    b.emit(Instr::JumpIfTrue { cond: dst, to: 0 })
                };
                let r = self.boolean(b, right)?;
                b.emit(Instr::Move { dst, src: r });
                let end = b.here();
                b.patch(skip, end);
                (dst, Ty::Bool)
            }
            ExprKind::Binary(op, left, right) => {
                let arithmetic = matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
                );
                let (l, ty) = self.expr(b, left, expected.filter(|_| arithmetic))?;
                let (r, other) = self.expr(b, right, Some(&ty))?;
                self.require(right.pos, &ty, &other)?;
                let (op, result) = self.operator(pos, *op, &ty)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Bin {
                    op,
                    dst,
                    a: l,
                    b: r,
                });
                (dst, result)
            }
            ExprKind::List(items) => {
                let mut inner = match expected {
                    Some(Ty::List(t)) => Some((**t).clone()),
                    _ => None,
                };
                let start = Self::register(b, pos, count(items.len()))?;
                for (slot, item) in (start..).zip(items) {
                    let (r, ty) = self.expr(b, item, inner.as_ref())?;
                    match &inner {
                        Some(wanted) => self.require(item.pos, wanted, &ty)?,
                        None => inner = Some(ty),
                    }
                    b.emit(Instr::Move { dst: slot, src: r });
                }
                let Some(inner) = inner else {
                    return error(
                        pos,
                        "E0224",
                        "the type of this empty list is unknown",
                        Some("write it: `var items: List[Int] = []`"),
                    );
                };
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Pack {
                    dst,
                    start,
                    count: count(items.len()),
                    record: false,
                });
                (dst, Ty::List(Box::new(inner)))
            }
            ExprKind::Index(base, index) => {
                let (obj, ty) = self.expr(b, base, None)?;
                let Ty::List(inner) = ty else {
                    return error(pos, "E0203", "only a list can be indexed", None);
                };
                let (i, found) = self.expr(b, index, Some(&Ty::Int))?;
                self.require(index.pos, &Ty::Int, &found)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Get {
                    dst,
                    obj,
                    step: Step::Index(i),
                });
                (dst, *inner)
            }
            ExprKind::Member(base, name) => {
                // `State.loading`
                if let ExprKind::Name(n) = &base.kind
                    && b.lookup(n).is_none()
                    && let Some(id) = self.enum_ids.get(n.as_str()).copied()
                {
                    let Some(c) = self.enums[id].cases.iter().position(|c| c == name) else {
                        return error(pos, "E0213", format!("`{n}` has no case `{name}`"), None);
                    };
                    if self.enums[id].with_data {
                        return Ok((self.choice(b, pos, id, c, &[])?, Ty::Enum(id)));
                    }
                    return Ok((self.constant(b, pos, Value::Case(count(c)))?, Ty::Enum(id)));
                }
                let (obj, ty) = self.expr(b, base, None)?;
                let (i, ty) = self.field(pos, &ty, name)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Get {
                    dst,
                    obj,
                    step: Step::Field(i),
                });
                (dst, ty)
            }
            ExprKind::Call(callee, args) => {
                let (dst, ty, pending) = self.call(b, pos, callee, args)?;
                if let Some((at, error_type)) = pending {
                    Self::route_to_catch(b, pos, at, &error_type)?;
                }
                (dst, ty)
            }
            ExprKind::None => match expected {
                Some(ty @ Ty::Optional(_)) => (self.constant(b, pos, Value::Unit)?, ty.clone()),
                Some(ty) => return self.mismatch(pos, ty, &Ty::Optional(Box::new(ty.clone()))),
                None => {
                    return error(
                        pos,
                        "E0224",
                        "the type of this `none` is unknown",
                        Some("write it: `var name: Text? = none`"),
                    );
                }
            },
            ExprKind::SelfValue => return unsupported(pos, "`self`"),
            ExprKind::Translatable(_) => return unsupported(pos, "translatable text `t\"...\"`"),
            ExprKind::Bytes(_) => return unsupported(pos, "`b\"...\"`"),
            ExprKind::Map(_) => return unsupported(pos, "`Map`"),
            ExprKind::Tuple(_) => return unsupported(pos, "a tuple"),
            ExprKind::Try(inner) => self.try_expr(b, pos, inner)?,
            ExprKind::Range(..) => return unsupported(pos, "a range outside `for` and `match`"),
            ExprKind::Lambda(..) => return unsupported(pos, "an anonymous function"),
        })
    }

    fn text(&mut self, b: &mut Body, pos: Pos, parts: &'a [TextPart]) -> Res<Reg> {
        match parts {
            [] => return self.constant(b, pos, Value::Text("".into())),
            [TextPart::Literal(s)] => {
                return self.constant(b, pos, Value::Text(s.as_str().into()));
            }
            _ => {}
        }
        let start = Self::register(b, pos, count(parts.len()))?;
        let mut enums = Vec::with_capacity(parts.len());
        for (slot, part) in (start..).zip(parts) {
            let (src, enum_id) = match part {
                TextPart::Literal(s) => {
                    (self.constant(b, pos, Value::Text(s.as_str().into()))?, None)
                }
                TextPart::Expr(e) => {
                    let (r, ty) = self.expr(b, e, None)?;
                    (r, self.printable(e.pos, &ty)?)
                }
            };
            enums.push(enum_id);
            b.emit(Instr::Move { dst: slot, src });
        }
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::Concat {
            dst,
            start,
            count: count(parts.len()),
            enums,
        });
        Ok(dst)
    }

    fn call(
        &mut self,
        b: &mut Body,
        pos: Pos,
        callee: &'a Expr,
        args: &'a [Arg],
    ) -> Res<(Reg, Ty, Pending)> {
        if let ExprKind::Member(target, method) = &callee.kind
            && method == "len"
        {
            let (dst, ty) = self.len(b, pos, target, args)?;
            return Ok((dst, ty, None));
        }
        // `Shape.circle(2.0)`
        if let ExprKind::Member(base, case) = &callee.kind
            && let ExprKind::Name(n) = &base.kind
            && b.lookup(n).is_none()
            && let Some(id) = self.enum_ids.get(n.as_str()).copied()
        {
            let Some(c) = self.enums[id].cases.iter().position(|c| c == case) else {
                return error(pos, "E0213", format!("`{n}` has no case `{case}`"), None);
            };
            return Ok((self.choice(b, pos, id, c, args)?, Ty::Enum(id), None));
        }
        let ExprKind::Name(name) = &callee.kind else {
            return match &callee.kind {
                ExprKind::Member(_, m) if m == "push" => {
                    error(pos, "E0208", "`push` gives no value", None)
                }
                _ => unsupported(pos, "calling a method"),
            };
        };
        if name == "print" {
            return error(pos, "E0208", "`print` gives no value", None);
        }
        if self.constant_context {
            return error(
                pos,
                "E0205",
                "this value must be known before the program runs",
                Some("use literals and constants only"),
            );
        }
        if let Some(id) = self.record_ids.get(name.as_str()).copied() {
            // A type with a single field may be built without naming it (record 0013).
            let lone = self.records[id].fields.len() == 1 && args.len() == 1;
            if !lone && args.iter().any(|a| a.name.is_none()) {
                return error(
                    pos,
                    "E0216",
                    format!("name the fields when creating `{name}`"),
                    Some("write `field = value`"),
                );
            }
            let wanted: Vec<(&str, Ty, Option<&'a Expr>, bool)> = self.records[id]
                .fields
                .iter()
                .map(|f| (f.name, f.ty.clone(), f.default, f.public))
                .collect();
            let start = self.arguments(b, pos, name, args, &wanted)?;
            let dst = Self::register(b, pos, 1)?;
            b.emit(Instr::Pack {
                dst,
                start,
                count: count(wanted.len()),
                record: true,
            });
            return Ok((dst, Ty::Record(id), None));
        }
        let Some(index) = self.function_ids.get(name.as_str()).copied() else {
            return error(pos, "E0221", format!("unknown function `{name}`"), None);
        };
        let signature = &self.signatures[index - 1];
        let ret = signature.ret.clone();
        let fails = signature.fails.clone();
        let wanted: Vec<(&str, Ty, Option<&'a Expr>, bool)> = signature
            .params
            .iter()
            .map(|p| (p.name, p.ty.clone(), p.default, true))
            .collect();
        let start = self.arguments(b, pos, name, args, &wanted)?;
        let dst = Self::register(b, pos, 1)?;
        b.line = pos.line;
        let error_reg = if fails.is_some() {
            Some(Self::register(b, pos, 1)?)
        } else {
            None
        };
        let at = b.emit(Instr::Call {
            func: count(index),
            dst,
            args: start,
            argc: count(wanted.len()),
            on_error: error_reg.map(|reg| OnError { to: 0, reg }),
        });
        Ok((dst, ret, fails.map(|ty| (at, ty))))
    }

    /// Builds a `choice` value: its case followed by its data.
    fn choice(
        &mut self,
        b: &mut Body,
        pos: Pos,
        id: usize,
        case: usize,
        args: &'a [Arg],
    ) -> Res<Reg> {
        let data = self.enums[id].data[case].clone();
        let name = self.enums[id].cases[case];
        if args.len() != data.len() || args.iter().any(|a| a.name.is_some()) {
            return error(
                pos,
                "E0216",
                format!("`{name}` takes {} value(s), without names", data.len()),
                None,
            );
        }
        let total = count(data.len() + 1);
        let start = Self::register(b, pos, total)?;
        let tag = self.constant(b, pos, Value::Case(count(case)))?;
        b.emit(Instr::Move {
            dst: start,
            src: tag,
        });
        for (slot, (arg, ty)) in (start + 1..).zip(args.iter().zip(&data)) {
            let (r, found) = self.expr(b, &arg.value, Some(ty))?;
            self.require(arg.value.pos, ty, &found)?;
            b.emit(Instr::Move { dst: slot, src: r });
        }
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::Pack {
            dst,
            start,
            count: total,
            record: true,
        });
        Ok(dst)
    }

    /// Sends the failure of the call at `at` to the enclosing `try:` block.
    fn route_to_catch(b: &mut Body, pos: Pos, at: usize, error_type: &Ty) -> Res<()> {
        let Some(block) = b.tries.last_mut() else {
            return error(
                pos,
                "E0226",
                "this call can fail and nothing handles it",
                Some("write `try` before it, add `or value`, or put it in a `try:` block"),
            );
        };
        if block.ty.get_or_insert_with(|| error_type.clone()) != error_type {
            return error(
                pos,
                "E0227",
                "one `try:` block cannot catch two error types",
                Some("use two blocks"),
            );
        }
        block.patches.push(at);
        let reg = block.reg;
        if let Some(Instr::Call {
            on_error: Some(on_error),
            ..
        }) = b.code.get_mut(at)
        {
            on_error.reg = reg;
        }
        Ok(())
    }

    /// Register that receives the error of the call at `at`.
    fn error_register(b: &Body, at: usize) -> Reg {
        match b.code.get(at) {
            Some(Instr::Call {
                on_error: Some(on_error),
                ..
            }) => on_error.reg,
            _ => 0,
        }
    }

    /// `try call(...)`
    fn try_expr(&mut self, b: &mut Body, pos: Pos, inner: &'a Expr) -> Res<(Reg, Ty)> {
        let ExprKind::Call(callee, args) = &inner.kind else {
            return error(pos, "E0228", "`try` goes before a call that can fail", None);
        };
        let (dst, ty, pending) = self.call(b, inner.pos, callee, args)?;
        let Some((at, error_type)) = pending else {
            return error(pos, "E0228", "this call cannot fail", Some("remove `try`"));
        };
        if !b.tries.is_empty() {
            Self::route_to_catch(b, pos, at, &error_type)?;
            return Ok((dst, ty));
        }
        let skip = b.emit(Instr::Jump { to: 0 });
        let handler = b.here();
        b.patch(at, handler);
        let reg = Self::error_register(b, at);
        if b.top_level {
            let message = self.message_of(b, pos, reg, &error_type)?;
            b.emit(Instr::Abort { message });
        } else if b.fails.as_ref() == Some(&error_type) {
            b.emit(Instr::Fail { src: reg });
        } else {
            return error(
                pos,
                "E0229",
                format!(
                    "this function must declare `fails {}`",
                    self.name_of(&error_type)
                ),
                Some("add it, or handle the error here"),
            );
        }
        let end = b.here();
        b.patch(skip, end);
        Ok((dst, ty))
    }

    /// Reads the public `message` of an error, if it has one, to report it.
    fn message_of(&self, b: &mut Body, pos: Pos, reg: Reg, ty: &Ty) -> Res<Option<Reg>> {
        if *ty == Ty::Text {
            return Ok(Some(reg));
        }
        let Ty::Record(id) = ty else {
            return Ok(None);
        };
        let found = self.records[*id]
            .fields
            .iter()
            .position(|f| f.name == "message" && f.public && f.ty == Ty::Text);
        let Some(i) = found else {
            return Ok(None);
        };
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::Get {
            dst,
            obj: reg,
            step: Step::Field(count(i)),
        });
        Ok(Some(dst))
    }

    /// `left or right`: boolean, or a default for `T?` and for a call that can fail.
    fn or(&mut self, b: &mut Body, pos: Pos, left: &'a Expr, right: &'a Expr) -> Res<(Reg, Ty)> {
        let dst = Self::register(b, pos, 1)?;
        let (src, ty, pending) = if let ExprKind::Call(callee, args) = &left.kind {
            self.call(b, left.pos, callee, args)?
        } else {
            let (r, ty) = self.expr(b, left, None)?;
            (r, ty, None)
        };
        let (result, skip) = if let Some((at, _)) = pending {
            if ty == Ty::Unit {
                return error(pos, "E0208", "this gives no value", None);
            }
            b.emit(Instr::Move { dst, src });
            let skip = b.emit(Instr::Jump { to: 0 });
            let handler = b.here();
            b.patch(at, handler);
            (ty, skip)
        } else {
            b.emit(Instr::Move { dst, src });
            match ty {
                Ty::Bool => (Ty::Bool, b.emit(Instr::JumpIfTrue { cond: dst, to: 0 })),
                Ty::Optional(inner) => {
                    let test = b.emit(Instr::JumpIfNone { cond: dst, to: 0 });
                    let skip = b.emit(Instr::Jump { to: 0 });
                    let fallback = b.here();
                    b.patch(test, fallback);
                    (*inner, skip)
                }
                _ => {
                    return error(
                        pos,
                        "E0203",
                        "`or` needs a `Bool`, an optional value or a call that can fail",
                        None,
                    );
                }
            }
        };
        let (r, found) = self.expr(b, right, Some(&result))?;
        // `a or b` with an optional `b` stays optional.
        let result = match &found {
            Ty::Optional(inner) if **inner == result => found.clone(),
            _ => {
                self.require(right.pos, &result, &found)?;
                result
            }
        };
        b.emit(Instr::Move { dst, src: r });
        let end = b.here();
        b.patch(skip, end);
        Ok((dst, result))
    }

    fn fail(&mut self, b: &mut Body, pos: Pos, value: &'a Expr) -> Res<()> {
        let wanted = match b.tries.last() {
            Some(block) => block.ty.clone(),
            None => b.fails.clone(),
        };
        if b.tries.is_empty() && wanted.is_none() {
            return error(
                pos,
                "E0229",
                "`fail` needs a function with `fails Type`, or a `try:` block",
                None,
            );
        }
        let (src, found) = self.expr(b, value, wanted.as_ref())?;
        if let Some(wanted) = &wanted {
            self.require(value.pos, wanted, &found)?;
        }
        if let Some(block) = b.tries.last_mut() {
            block.ty.get_or_insert(found);
            let dst = block.reg;
            b.emit(Instr::Move { dst, src });
            let jump = b.emit(Instr::Jump { to: 0 });
            if let Some(block) = b.tries.last_mut() {
                block.patches.push(jump);
            }
        } else {
            b.emit(Instr::Fail { src });
        }
        Ok(())
    }

    fn try_stmt(
        &mut self,
        b: &mut Body,
        pos: Pos,
        body: &'a Block,
        name: &str,
        handler: &'a Block,
    ) -> Res<()> {
        let mark = b.next;
        let reg = Self::register(b, pos, 1)?;
        b.tries.push(TryBlock {
            reg,
            ty: None,
            patches: Vec::new(),
        });
        self.scoped(b, body)?;
        let Some(TryBlock {
            ty: Some(ty),
            patches,
            ..
        }) = b.tries.pop()
        else {
            return error(pos, "E0228", "nothing in this `try:` block can fail", None);
        };
        let skip = b.emit(Instr::Jump { to: 0 });
        let start = b.here();
        for at in patches {
            b.patch(at, start);
        }
        b.scopes.push(HashMap::new());
        let local = Local {
            reg,
            ty,
            mutable: false,
        };
        Self::declare(b, pos, name, local)?;
        self.scoped(b, handler)?;
        b.scopes.pop();
        let end = b.here();
        b.patch(skip, end);
        b.next = mark;
        Ok(())
    }

    /// `list.len()`
    fn len(&mut self, b: &mut Body, pos: Pos, target: &'a Expr, args: &[Arg]) -> Res<(Reg, Ty)> {
        let (list, ty) = self.expr(b, target, None)?;
        if !matches!(ty, Ty::List(_)) {
            return error(target.pos, "E0203", "only a list has `len`", None);
        }
        if !args.is_empty() {
            return error(pos, "E0216", "`len` takes no values", None);
        }
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::Len { dst, list });
        Ok((dst, Ty::Int))
    }

    /// Places the arguments of a call or constructor in consecutive registers, in order.
    fn arguments(
        &mut self,
        b: &mut Body,
        pos: Pos,
        callee: &str,
        args: &'a [Arg],
        wanted: &[(&str, Ty, Option<&'a Expr>, bool)],
    ) -> Res<Reg> {
        let mut given: Vec<Option<&'a Expr>> = vec![None; wanted.len()];
        for (i, a) in args.iter().enumerate() {
            let at = match &a.name {
                None if i < wanted.len() => i,
                None => {
                    return error(
                        pos,
                        "E0216",
                        format!("too many values for `{callee}`"),
                        None,
                    );
                }
                Some(n) => {
                    let Some(at) = wanted.iter().position(|w| w.0 == n) else {
                        return error(pos, "E0216", format!("`{callee}` has no `{n}`"), None);
                    };
                    at
                }
            };
            let (name, _, _, public) = &wanted[at];
            if !public {
                return error(
                    a.value.pos,
                    "E0219",
                    format!("field `{name}` of `{callee}` is private"),
                    Some("declare it with `pub` to set it from outside"),
                );
            }
            if given[at].replace(&a.value).is_some() {
                return error(
                    pos,
                    "E0216",
                    format!("`{}` is given twice", wanted[at].0),
                    None,
                );
            }
        }
        let start = Self::register(b, pos, count(wanted.len()))?;
        for (slot, ((name, ty, default, _), value)) in (start..).zip(wanted.iter().zip(given)) {
            let (r, found, at) = if let Some(value) = value {
                let (r, found) = self.expr(b, value, Some(ty))?;
                (r, found, value.pos)
            } else if let Some(default) = default {
                let (r, found) = self.constant_expr(b, default, Some(ty))?;
                (r, found, default.pos)
            } else {
                return error(pos, "E0216", format!("`{callee}` needs `{name}`"), None);
            };
            self.require(at, ty, &found)?;
            b.emit(Instr::Move { dst: slot, src: r });
        }
        Ok(start)
    }
}
