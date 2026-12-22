// SPDX-License-Identifier: Zlib

//! Type checker and bytecode compiler, in one pass over the tree.
//!
//! Types are inferred from left to right; an expected type flows downwards so that `[]` and
//! enum cases can be understood. Parts of the language that are not implemented yet are
//! reported with `E0200` instead of being accepted silently.

use std::collections::{HashMap, HashSet};

use dryn_vm::{
    BinOp as Op, Class, Component, Constant, Function as Code, Instr, Native, OnError, Program,
    Reg, Shape, Step,
};

use crate::ast::{
    Arg, BinOp, Block, Branch, Condition, DeclKind, Expr, ExprKind, Function, Member, MemberKind,
    Module, Pattern, Pos, Receiver, Stmt, StmtKind, TextPart, Type, Visibility,
};
use crate::error::Diagnostic;

mod view;

use view::Task;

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
    /// A number at run time: `0xRRGGBB`.
    Color,
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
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
    /// Stored as a `weak` reference; `ty` is then optional.
    weak: bool,
    /// A `prop`, which only the user of the component gives.
    prop: bool,
}

/// A top-level name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Item<'a> {
    Record(usize),
    Enum(usize),
    Function(usize),
    /// A component, whose state is a record.
    Component(usize),
    Const(&'a Expr),
}

#[derive(Clone, Copy)]
struct Decl<'a> {
    item: Item<'a>,
    public: bool,
}

/// The names one file can see.
#[derive(Default)]
struct Scope<'a> {
    /// What the file declares.
    items: HashMap<&'a str, Decl<'a>>,
    /// `import path as alias`
    aliases: HashMap<&'a str, usize>,
    /// `from path import name`
    from: HashMap<&'a str, (usize, &'a str)>,
}

/// One source file to compile.
pub(crate) struct Unit<'a> {
    /// Dotted module name.
    pub(crate) name: &'a str,
    pub(crate) module: &'a Module,
    /// It comes with the language, and the host does what its functions say.
    pub(crate) native: bool,
}

struct RecordInfo<'a> {
    /// Qualified with the module outside the entry file.
    name: String,
    module: usize,
    public: bool,
    fields: Vec<FieldInfo<'a>>,
    /// Events of a component, and whether other components may listen to them.
    events: Vec<(&'a str, bool)>,
    /// Whether it is an object with identity: a `ref type` or a component.
    by_ref: bool,
    /// Index of a component.
    component: Option<u32>,
}

#[derive(Clone, Copy)]
struct MethodInfo {
    /// Function index.
    index: usize,
    mutates: bool,
    public: bool,
}

/// A function body waiting to be compiled.
struct Source<'a> {
    module: usize,
    pos: Pos,
    name: String,
    body: &'a Block,
    public: bool,
    drops: bool,
    /// The type of `self` and whether it may be modified.
    this: Option<(usize, bool)>,
    role: Role,
}

/// What a function is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Written by the user as a function, a method or `drop`.
    Plain,
    /// Builds a component with its first state; it has no body.
    Create(usize),
    /// A function of a component.
    Component,
    /// The `view:` of a component.
    View,
    /// Done by the host.
    Native(Native),
}

/// What a function of a component does, to keep views from having effects.
struct Effects {
    module: usize,
    view: bool,
    /// It changes the state or emits an event.
    writes: bool,
    /// Functions of the same component it calls.
    calls: Vec<(usize, Pos)>,
}

/// Somewhere a value lives: a register and the steps from it.
struct Place {
    root: Reg,
    path: Vec<Step>,
    ty: Ty,
    mutable: bool,
    weak: bool,
    /// The last step is a `Map` key, which may not exist.
    entry: bool,
}

struct EnumInfo<'a> {
    name: String,
    public: bool,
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
    module: usize,
    params: Vec<ParamInfo<'a>>,
    ret: Ty,
    fails: Option<Ty>,
    is_async: bool,
}

#[derive(Default)]
struct Tables<'a> {
    records: Vec<RecordInfo<'a>>,
    enums: Vec<EnumInfo<'a>>,
    scopes: Vec<Scope<'a>>,
    signatures: Vec<Signature<'a>>,
    /// The file being compiled.
    current: usize,
    /// Constants being expanded, to catch one that refers to itself.
    expanding: Vec<&'a Expr>,
    constants: Vec<Constant>,
    /// Set while compiling a `const` or a default, where nothing may be called or created.
    constant_context: bool,
    methods: HashMap<(usize, &'a str), MethodInfo>,
    classes: Vec<Class>,
    components: Vec<Component>,
    /// Whether each file comes with the language.
    native: Vec<bool>,
    /// By function index.
    effects: HashMap<usize, Effects>,
    /// Event handlers, which come after every other function.
    handlers: Vec<Code>,
    /// Index of the first handler.
    first_handler: usize,
    warnings: Vec<Placed>,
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
    /// First register that belongs to the body.
    mark: Reg,
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

/// What the verifier needs to know about a function besides its code.
#[derive(Default, Clone, Copy)]
struct Header {
    params: u32,
    public: bool,
    method_of: Option<u32>,
    drops: bool,
    is_async: bool,
}

/// State of the function being compiled.
#[allow(clippy::struct_excessive_bools)] // They are independent facts, not a state machine.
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
    self_type: Option<usize>,
    self_mutable: bool,
    /// Inside a component, where its functions are called by name.
    component: bool,
    /// Inside an `async fn` or a `spawn:`, where `await` works.
    is_async: bool,
    /// What an event or a `spawn:` does, which cannot declare `fails`.
    inline: bool,
    /// The next call has `await` before it.
    awaited: bool,
    /// The last call was to an `async fn`.
    waits: bool,
    writes: bool,
    calls: Vec<(usize, Pos)>,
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
            self_type: None,
            self_mutable: false,
            component: false,
            is_async: false,
            inline: false,
            awaited: false,
            waits: false,
            writes: false,
            calls: Vec::new(),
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
            }
            | Instr::Native {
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

    fn finish(self, name: &str, file: usize, header: Header) -> Code {
        Code {
            params: header.params,
            fails: self.fails.is_some(),
            public: header.public,
            method_of: header.method_of,
            drops: header.drops,
            is_async: header.is_async,
            file: count(file),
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

/// Checks a parsed module and compiles it to bytecode, without its warnings:
/// [`compile_program`](crate::compile_program) gives them.
///
/// # Errors
///
/// Returns the first [`Diagnostic`] found: an unknown name, a type that does not match, or a
/// part of the language that is not implemented yet.
pub fn compile(module: &Module) -> Res<Program> {
    compile_units(
        &[Unit {
            name: "main",
            module,
            native: false,
        }],
        None,
    )
    .map(|(program, _)| program)
    .map_err(|(_, diagnostic)| diagnostic)
}

/// A diagnostic and the index of the file it is in.
type Placed = (usize, Diagnostic);

/// Compiles the entry file (first) and everything it imports.
pub(crate) fn compile_units(
    units: &[Unit<'_>],
    entry: Option<&str>,
) -> Result<(Program, Vec<Placed>), Placed> {
    let mut t = Tables::default();
    match link(&mut t, units, entry) {
        Ok(program) => Ok((program, t.warnings)),
        Err(e) => Err((t.current, e)),
    }
}

fn link<'a>(t: &mut Tables<'a>, units: &[Unit<'a>], entry: Option<&str>) -> Res<Program> {
    t.scopes = units.iter().map(|_| Scope::default()).collect();
    t.native = units.iter().map(|u| u.native).collect();
    for (i, unit) in units.iter().enumerate() {
        t.current = i;
        declare_names(t, unit)?;
    }
    for (i, unit) in units.iter().enumerate() {
        t.current = i;
        bind_imports(t, units, unit.module)?;
    }
    for (i, unit) in units.iter().enumerate() {
        t.current = i;
        declare_variants(t, unit.module)?;
    }
    for (i, unit) in units.iter().enumerate() {
        t.current = i;
        declare_fields(t, unit.module)?;
    }
    let mut functions = Vec::new();
    for (i, unit) in units.iter().enumerate() {
        t.current = i;
        declare_functions(t, unit.module, &mut functions)?;
    }
    for (i, unit) in units.iter().enumerate() {
        t.current = i;
        t.check_exposed(unit.module)?;
    }

    let mut compiled = Vec::with_capacity(functions.len() + 1);
    t.first_handler = functions.len() + 1;
    let mut main = Body::new(Ty::Unit);
    main.top_level = true;
    t.current = 0;
    for stmt in units.first().map_or(&[][..], |u| &u.module.body) {
        match &stmt.kind {
            StmtKind::Function(_)
            | StmtKind::Type { .. }
            | StmtKind::Enum { .. }
            | StmtKind::Component { .. }
            | StmtKind::Import { .. }
            | StmtKind::FromImport { .. } => {}
            _ => t.statement(&mut main, stmt)?,
        }
    }
    main.emit(Instr::Return { src: None });
    compiled.push(main.finish("main", 0, Header::default()));

    for (index, source) in (1..).zip(&functions) {
        t.current = source.module;
        compiled.push(t.function(index, source)?);
    }
    compiled.append(&mut t.handlers);
    t.check_views()?;
    for (class, record) in t.classes.iter_mut().zip(&t.records) {
        class.fields = record.fields.iter().map(|f| f.public).collect();
    }
    let app = units
        .first()
        .map(|unit| entry_component(t, unit.module, entry))
        .transpose()?
        .flatten();
    Ok(Program {
        functions: compiled,
        files: units.iter().map(|u| u.name.to_owned()).collect(),
        constants: std::mem::take(&mut t.constants),
        classes: std::mem::take(&mut t.classes),
        enums: t
            .enums
            .iter()
            .map(|e| e.cases.iter().map(|c| (*c).to_owned()).collect())
            .collect(),
        components: std::mem::take(&mut t.components),
        app,
    })
}

/// The step to a field of a type.
fn field_of(record: usize, index: usize) -> Step {
    Step::Field {
        class: count(record),
        index: count(index),
    }
}

/// The app: the component `wanted`, or else the only `pub component` of the entry file.
fn entry_component(t: &mut Tables<'_>, module: &Module, wanted: Option<&str>) -> Res<Option<u32>> {
    t.current = 0;
    let mut found = None;
    for stmt in &module.body {
        let StmtKind::Component { vis, name, .. } = &stmt.kind else {
            continue;
        };
        if *vis == Visibility::Private || wanted.is_some_and(|w| w != name) {
            continue;
        }
        if found.is_some() {
            return error(
                stmt.pos,
                "E0405",
                "it is not clear which `pub component` is the app",
                Some("name it in `dryn.toml`: `entry = \"main.Name\"`"),
            );
        }
        if let Some(Item::Component(id)) = t.own(name) {
            found = t.records[id].component.map(|index| (index, stmt.pos));
        }
    }
    match (found, wanted) {
        (None, Some(wanted)) => error(
            Pos { line: 1, col: 1 },
            "E0408",
            format!("this file has no `pub component {wanted}`"),
            Some("`entry` in `dryn.toml` names it as the app"),
        ),
        (Some((index, pos)), _) if t.components[index as usize].props > 0 => error(
            pos,
            "E0409",
            "the app cannot have a `prop`: nobody gives it a value",
            Some("use a `state`"),
        ),
        _ => Ok(found.map(|(index, _)| index)),
    }
}

fn declare_item<'a>(
    t: &mut Tables<'a>,
    pos: Pos,
    name: &'a str,
    item: Item<'a>,
    vis: Visibility,
) -> Res<()> {
    let decl = Decl {
        item,
        public: vis != Visibility::Private,
    };
    if t.scopes[t.current].items.insert(name, decl).is_some() {
        return error(pos, "E0201", format!("`{name}` is declared twice"), None);
    }
    Ok(())
}

/// First pass: every top-level name, so files and declarations can refer to each other.
// One `match` arm per declaration reads better than many small functions.
#[allow(clippy::too_many_lines)]
fn declare_names<'a>(t: &mut Tables<'a>, unit: &Unit<'a>) -> Res<()> {
    let qualify = |name: &str, current: usize| {
        if current == 0 {
            name.to_owned()
        } else {
            format!("{}.{name}", unit.name)
        }
    };
    for stmt in &unit.module.body {
        match &stmt.kind {
            StmtKind::Type {
                vis, name, by_ref, ..
            } => {
                let qualified = qualify(name, t.current);
                t.classes.push(Class {
                    name: qualified.clone(),
                    file: count(t.current),
                    ..Class::default()
                });
                declare_item(t, stmt.pos, name, Item::Record(t.records.len()), *vis)?;
                t.records.push(RecordInfo {
                    name: qualified,
                    module: t.current,
                    public: *vis != Visibility::Private,
                    fields: Vec::new(),
                    events: Vec::new(),
                    by_ref: *by_ref,
                    component: None,
                });
            }
            StmtKind::Component { vis, name, .. } => {
                let qualified = qualify(name, t.current);
                t.classes.push(Class {
                    name: qualified.clone(),
                    file: count(t.current),
                    private_fields: true,
                    ..Class::default()
                });
                declare_item(t, stmt.pos, name, Item::Component(t.records.len()), *vis)?;
                t.records.push(RecordInfo {
                    name: qualified,
                    module: t.current,
                    public: *vis != Visibility::Private,
                    fields: Vec::new(),
                    events: Vec::new(),
                    by_ref: true,
                    component: Some(count(t.components.len())),
                });
                // The rest is filled in once its functions have a number.
                t.components.push(Component {
                    create: 0,
                    view: 0,
                    props: 0,
                    events: 0,
                    file: count(t.current),
                    public: *vis != Visibility::Private,
                });
            }
            StmtKind::Enum {
                vis,
                name,
                variants,
                with_data,
            } => {
                let mut cases: Vec<&str> = Vec::new();
                for v in variants {
                    if cases.contains(&v.name.as_str()) {
                        return error(stmt.pos, "E0201", format!("`{}` repeats", v.name), None);
                    }
                    cases.push(&v.name);
                }
                declare_item(t, stmt.pos, name, Item::Enum(t.enums.len()), *vis)?;
                t.enums.push(EnumInfo {
                    name: qualify(name, t.current),
                    public: *vis != Visibility::Private,
                    cases,
                    data: Vec::new(),
                    with_data: *with_data,
                });
            }
            StmtKind::Function(f) => {
                // The index is filled in once signatures are known.
                declare_item(t, stmt.pos, &f.name, Item::Function(0), f.vis)?;
            }
            StmtKind::Declare {
                vis,
                kind: DeclKind::Const,
                names,
                value,
                ..
            } => {
                if let [name] = names.as_slice() {
                    declare_item(t, stmt.pos, name, Item::Const(value), *vis)?;
                }
            }
            StmtKind::Import { .. } | StmtKind::FromImport { .. } => {}
            // Importing a file must not run anything.
            _ if t.current != 0 => {
                return error(
                    stmt.pos,
                    "E0301",
                    "an imported file can only declare things",
                    Some("move this into a function"),
                );
            }
            _ => {}
        }
    }
    Ok(())
}

fn bind_imports<'a>(t: &mut Tables<'a>, units: &[Unit<'a>], module: &'a Module) -> Res<()> {
    let find = |pos: Pos, path: &str| {
        units.iter().position(|u| u.name == path).map_or_else(
            || error(pos, "E0300", format!("module `{path}` was not found"), None),
            Ok,
        )
    };
    for stmt in &module.body {
        match &stmt.kind {
            StmtKind::Import { path, alias } => {
                let target = find(stmt.pos, path)?;
                let alias = alias.as_deref().unwrap_or(path);
                let scope = &mut t.scopes[t.current];
                if scope.items.contains_key(alias) || scope.aliases.insert(alias, target).is_some()
                {
                    return error(
                        stmt.pos,
                        "E0201",
                        format!("`{alias}` is declared twice"),
                        None,
                    );
                }
            }
            StmtKind::FromImport { path, names } => {
                let target = find(stmt.pos, path)?;
                for name in names {
                    match t.scopes[target].items.get(name.as_str()) {
                        Some(d) if d.public => {}
                        Some(_) => return private(stmt.pos, name, path),
                        None => {
                            return error(
                                stmt.pos,
                                "E0305",
                                format!("`{path}` has no `{name}`"),
                                None,
                            );
                        }
                    }
                    let scope = &mut t.scopes[t.current];
                    if scope.items.contains_key(name.as_str())
                        || scope.from.insert(name, (target, name)).is_some()
                    {
                        return error(
                            stmt.pos,
                            "E0201",
                            format!("`{name}` is declared twice"),
                            None,
                        );
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn private<T>(pos: Pos, name: &str, module: &str) -> Res<T> {
    error(
        pos,
        "E0302",
        format!("`{name}` is private to `{module}`"),
        Some("declare it with `pub` to use it from other files"),
    )
}

fn declare_variants<'a>(t: &mut Tables<'a>, module: &'a Module) -> Res<()> {
    for stmt in &module.body {
        let StmtKind::Enum { name, variants, .. } = &stmt.kind else {
            continue;
        };
        let mut data = Vec::with_capacity(variants.len());
        for v in variants {
            let types: Res<Vec<Ty>> = v.data.iter().map(|ty| t.resolve(ty, stmt.pos)).collect();
            data.push(types?);
        }
        if let Some(Item::Enum(id)) = t.own(name) {
            t.enums[id].data = data;
        }
    }
    Ok(())
}

fn declare_fields<'a>(t: &mut Tables<'a>, module: &'a Module) -> Res<()> {
    for stmt in &module.body {
        let (StmtKind::Type { name, members, .. } | StmtKind::Component { name, members, .. }) =
            &stmt.kind
        else {
            continue;
        };
        let mut fields: Vec<FieldInfo<'a>> = Vec::new();
        for member in members {
            let (MemberKind::Field(field) | MemberKind::State(field) | MemberKind::Prop(field)) =
                &member.kind
            else {
                continue;
            };
            let weak = matches!(field.ty, Some(Type::Weak(_)));
            let written = match &field.ty {
                Some(Type::Weak(target)) => Some(t.weak_type(target, stmt.pos)?),
                Some(ty) => Some(t.resolve(ty, stmt.pos)?),
                None => None,
            };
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
                weak,
                prop: matches!(member.kind, MemberKind::Prop(_)),
            });
        }
        if let Some(Item::Record(id)) = t.own(name) {
            t.classes[id].private_fields = fields.iter().any(|f| !f.public);
            t.records[id].fields = fields;
        } else if let Some(Item::Component(id)) = t.own(name) {
            // Props go first: they are the parameters of the function that creates it.
            fields.sort_by_key(|f| !f.prop);
            let lost = |f: &&FieldInfo<'_>| f.prop && !f.public && f.default.is_none();
            if let Some(f) = fields.iter().find(lost) {
                return error(
                    stmt.pos,
                    "E0407",
                    format!("nobody can give a value to `{}`", f.name),
                    Some("declare it as `pub prop`, or give it a value"),
                );
            }
            if let Some(i) = t.records[id].component {
                t.components[i as usize].props = count(fields.iter().filter(|f| f.prop).count());
            }
            t.records[id].fields = fields;
        }
    }
    Ok(())
}

/// Second pass: constants, then the signatures of functions, methods and `drop` blocks.
fn declare_functions<'a>(
    t: &mut Tables<'a>,
    module: &'a Module,
    sources: &mut Vec<Source<'a>>,
) -> Res<()> {
    for stmt in &module.body {
        match &stmt.kind {
            StmtKind::Declare {
                kind: DeclKind::Const,
                value,
                ..
            } => {
                t.constant_type(value, None)?;
            }
            StmtKind::Function(f) => {
                if f.receiver.is_some() {
                    return error(stmt.pos, "E0230", "`self` belongs to methods", None);
                }
                let signature = t.signature(f, stmt.pos)?;
                t.signatures.push(signature);
                sources.push(Source {
                    module: t.current,
                    pos: stmt.pos,
                    name: f.name.clone(),
                    body: &f.body,
                    public: f.vis != Visibility::Private,
                    drops: false,
                    this: None,
                    role: match Native::named(&f.name) {
                        Some(native) if t.native[t.current] => Role::Native(native),
                        _ => Role::Plain,
                    },
                });
                // Function 0 is the top level.
                if let Some(decl) = t.scopes[t.current].items.get_mut(f.name.as_str()) {
                    decl.item = Item::Function(sources.len());
                }
            }
            StmtKind::Type { name, members, .. } => {
                let Some(Item::Record(id)) = t.own(name) else {
                    continue;
                };
                for member in members {
                    match &member.kind {
                        MemberKind::Field(_)
                        | MemberKind::Prop(_)
                        | MemberKind::Event { .. }
                        | MemberKind::State(_)
                        | MemberKind::View(_) => {}
                        MemberKind::Method(f) => {
                            t.method(id, f, stmt.pos, sources)?;
                        }
                        MemberKind::Drop(body) => {
                            if !t.records[id].by_ref {
                                return error(
                                    stmt.pos,
                                    "E0108",
                                    "only a `ref type` has `drop`",
                                    None,
                                );
                            }
                            let index = count(sources.len() + 1);
                            let slot = &mut t.classes[id].drop;
                            if slot.replace(index).is_some() {
                                return error(stmt.pos, "E0201", "`drop` repeats", None);
                            }
                            t.signatures.push(Signature {
                                module: t.current,
                                params: Vec::new(),
                                ret: Ty::Unit,
                                fails: None,
                                is_async: false,
                            });
                            sources.push(Source {
                                module: t.current,
                                pos: stmt.pos,
                                name: format!("{name}.drop"),
                                body,
                                public: false,
                                drops: true,
                                this: Some((id, true)),
                                role: Role::Plain,
                            });
                        }
                    }
                }
            }
            StmtKind::Component { name, members, .. } => {
                declare_component(t, stmt.pos, name, members, sources)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// The functions of a component: one that creates it, those it declares and its view.
fn declare_component<'a>(
    t: &mut Tables<'a>,
    pos: Pos,
    name: &'a str,
    members: &'a [Member],
    sources: &mut Vec<Source<'a>>,
) -> Res<()> {
    let Some(Item::Component(id)) = t.own(name) else {
        return Ok(());
    };
    let mut views = members.iter().filter_map(|m| match &m.kind {
        MemberKind::View(body) => Some(body),
        _ => None,
    });
    let Some(view) = views.next() else {
        return error(
            pos,
            "E0403",
            format!("component `{name}` has no `view:`"),
            None,
        );
    };
    if views.next().is_some() {
        return error(pos, "E0201", "`view` repeats", None);
    }
    one_root(pos, view)?;
    for member in members {
        if let MemberKind::Method(f) = &member.kind {
            t.component_function(id, f, pos, sources)?;
        }
    }
    t.component_events(id, members, pos)?;
    for (role, this, part) in [
        (Role::Create(id), None, "create"),
        (Role::View, Some((id, false)), "view"),
    ] {
        let function = count(sources.len() + 1);
        if let Some(i) = t.records[id].component {
            let component = &mut t.components[i as usize];
            match role {
                Role::View => component.view = function,
                _ => component.create = function,
            }
        }
        t.signatures.push(Signature {
            module: t.current,
            params: Vec::new(),
            ret: Ty::Unit,
            fails: None,
            is_async: false,
        });
        sources.push(Source {
            module: t.current,
            pos,
            name: format!("{name}.{part}"),
            body: view,
            public: false,
            drops: false,
            this,
            role,
        });
    }
    Ok(())
}

/// Checks that a view is a single widget, whatever branch is taken.
fn one_root(pos: Pos, view: &Block) -> Res<()> {
    let wrong = |pos| {
        error(
            pos,
            "E0404",
            "a view has one widget at the top",
            Some("put them inside a `Column` or a `Row`"),
        )
    };
    match view.as_slice() {
        [stmt] => match &stmt.kind {
            StmtKind::If {
                branches,
                otherwise,
                ..
            } => branches
                .iter()
                .map(|b| &b.body)
                .chain(otherwise)
                .try_for_each(|block| one_root(stmt.pos, block)),
            StmtKind::For { .. } => wrong(stmt.pos),
            _ => Ok(()),
        },
        [_, second, ..] => wrong(second.pos),
        [] => wrong(pos),
    }
}

/// The values of a call, with their names.
fn given(args: &[Arg]) -> Vec<(Option<&str>, &Expr)> {
    args.iter().map(|a| (a.name.as_deref(), &a.value)).collect()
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
    /// What the current file declares under `name`.
    fn own(&self, name: &str) -> Option<Item<'a>> {
        self.scopes[self.current].items.get(name).map(|d| d.item)
    }

    /// What `name` (possibly `alias.item`) means here, and the file it comes from.
    fn lookup(&self, pos: Pos, name: &str) -> Res<Option<(Item<'a>, usize)>> {
        let scope = &self.scopes[self.current];
        if let Some((alias, item)) = name.rsplit_once('.') {
            let Some(&module) = scope.aliases.get(alias) else {
                return Ok(None);
            };
            return match self.scopes[module].items.get(item) {
                Some(d) if d.public || module == self.current => Ok(Some((d.item, module))),
                Some(_) => private(pos, item, alias),
                None => Ok(None),
            };
        }
        if let Some(d) = scope.items.get(name) {
            return Ok(Some((d.item, self.current)));
        }
        Ok(scope.from.get(name).and_then(|&(module, item)| {
            let d = self.scopes[module].items.get(item)?;
            Some((d.item, module))
        }))
    }

    fn is_alias(&self, name: &str) -> bool {
        self.scopes[self.current].aliases.contains_key(name)
    }

    /// The dotted name an expression spells, if it cannot be a variable or a field.
    fn path_name(&self, b: &Body, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Name(n) if b.lookup(n).is_none() && !self.own_field(b, n) => Some(n.clone()),
            ExprKind::Member(base, n) => Some(format!("{}.{n}", self.path_name(b, base)?)),
            _ => None,
        }
    }

    /// The top-level item an expression names, if any.
    fn item_at(&self, b: &Body, e: &Expr) -> Res<Option<(Item<'a>, usize)>> {
        match self.path_name(b, e) {
            Some(path) => self.lookup(e.pos, &path),
            None => Ok(None),
        }
    }

    /// Whether an expression names a module or an `enum`, rather than a value.
    fn names_a_container(&self, b: &Body, e: &Expr) -> bool {
        self.path_name(b, e).is_some_and(|path| {
            self.is_alias(&path)
                || !matches!(self.lookup(e.pos, &path), Ok(None))
                    && !matches!(self.lookup(e.pos, &path), Ok(Some((Item::Const(_), _))))
        })
    }

    /// A public declaration must not mention types that other files cannot see.
    fn check_exposed(&self, module: &'a Module) -> Res<()> {
        for stmt in &module.body {
            match &stmt.kind {
                StmtKind::Function(f) if f.vis != Visibility::Private => {
                    if let Some(Item::Function(index)) = self.own(&f.name) {
                        self.exposed_signature(stmt.pos, index)?;
                    }
                }
                StmtKind::Type { vis, name, .. } | StmtKind::Component { vis, name, .. }
                    if *vis != Visibility::Private =>
                {
                    let Some(Item::Record(id) | Item::Component(id)) = self.own(name) else {
                        continue;
                    };
                    for field in self.records[id].fields.iter().filter(|f| f.public) {
                        self.exposed(stmt.pos, &field.ty)?;
                    }
                    for (_, method) in self.methods.iter().filter(|(k, m)| k.0 == id && m.public) {
                        self.exposed_signature(stmt.pos, method.index)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn exposed_signature(&self, pos: Pos, index: usize) -> Res<()> {
        let signature = &self.signatures[index - 1];
        let types = signature.params.iter().map(|p| &p.ty);
        for ty in types.chain([&signature.ret]).chain(&signature.fails) {
            self.exposed(pos, ty)?;
        }
        Ok(())
    }

    fn exposed(&self, pos: Pos, ty: &Ty) -> Res<()> {
        let hidden = match ty {
            Ty::List(inner) | Ty::Optional(inner) => return self.exposed(pos, inner),
            Ty::Map(key, value) => {
                self.exposed(pos, key)?;
                return self.exposed(pos, value);
            }
            Ty::Record(i) => (!self.records[*i].public).then(|| &self.records[*i].name),
            Ty::Enum(i) => (!self.enums[*i].public).then(|| &self.enums[*i].name),
            _ => None,
        };
        match hidden {
            Some(name) => error(
                pos,
                "E0304",
                format!("a `pub` declaration cannot expose the private type `{name}`"),
                Some("declare the type with `pub` too"),
            ),
            None => Ok(()),
        }
    }

    /// Expands a constant in the file that declares it.
    fn const_value(
        &mut self,
        b: &mut Body,
        value: &'a Expr,
        home: usize,
        expected: Option<&Ty>,
    ) -> Res<(Reg, Ty)> {
        if self.expanding.iter().any(|v| std::ptr::eq(*v, value)) {
            return error(value.pos, "E0205", "a constant refers to itself", None);
        }
        self.expanding.push(value);
        let outer = std::mem::replace(&mut self.current, home);
        // On error `current` stays, so the error is reported in the right file.
        let result = self.constant_expr(b, value, expected)?;
        self.current = outer;
        self.expanding.pop();
        Ok(result)
    }

    fn name_of(&self, ty: &Ty) -> String {
        match ty {
            Ty::Unit => "nothing".to_owned(),
            Ty::Int => "Int".to_owned(),
            Ty::Float => "Float".to_owned(),
            Ty::Bool => "Bool".to_owned(),
            Ty::Text => "Text".to_owned(),
            Ty::Color => "Color".to_owned(),
            Ty::List(inner) => format!("List[{}]", self.name_of(inner)),
            Ty::Map(key, value) => {
                format!("Map[{}, {}]", self.name_of(key), self.name_of(value))
            }
            Ty::Record(i) => self.records[*i].name.clone(),
            Ty::Enum(i) => self.enums[*i].name.clone(),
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

    /// `Map[key, value]`, if those types are allowed.
    fn map_type(&self, pos: Pos, key: Ty, value: Ty) -> Res<Ty> {
        let simple = match &key {
            Ty::Int | Ty::Text | Ty::Bool => true,
            Ty::Enum(i) => !self.enums[*i].with_data,
            _ => false,
        };
        if !simple {
            return error(
                pos,
                "E0204",
                format!("{} cannot be a `Map` key", self.name_of(&key)),
                Some("use `Int`, `Text`, `Bool` or an `enum`"),
            );
        }
        if matches!(value, Ty::Optional(_)) {
            return error(
                pos,
                "E0204",
                "a `Map` value cannot be optional",
                Some("a missing key already reads as `none`"),
            );
        }
        Ok(Ty::Map(Box::new(key), Box::new(value)))
    }

    /// `{key: value, ...}`
    fn map_literal(
        &mut self,
        b: &mut Body,
        pos: Pos,
        entries: &'a [(Expr, Expr)],
        expected: Option<&Ty>,
    ) -> Res<(Reg, Ty)> {
        let (mut key, mut value) = match expected {
            Some(Ty::Map(k, v)) => (Some((**k).clone()), Some((**v).clone())),
            _ => (None, None),
        };
        let start = Self::register(b, pos, count(entries.len()).saturating_mul(2))?;
        let mut slot = start;
        for (k, v) in entries {
            for (item, wanted) in [(k, &mut key), (v, &mut value)] {
                let (r, ty) = self.expr(b, item, wanted.as_ref())?;
                match wanted {
                    Some(wanted) => self.require(item.pos, wanted, &ty)?,
                    None => *wanted = Some(ty),
                }
                b.emit(Instr::Move { dst: slot, src: r });
                slot += 1;
            }
        }
        let (Some(key), Some(value)) = (key, value) else {
            return error(
                pos,
                "E0224",
                "the type of this empty map is unknown",
                Some("write it: `var ages: Map[Text, Int] = {}`"),
            );
        };
        let ty = self.map_type(pos, key, value)?;
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::NewMap {
            dst,
            start,
            count: count(entries.len()),
        });
        Ok((dst, ty))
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
            "Map" => {
                let [key, value] = args.as_slice() else {
                    return error(
                        pos,
                        "E0204",
                        "`Map` takes two types: `Map[Text, Int]`",
                        None,
                    );
                };
                let key = self.resolve(key, pos)?;
                let value = self.resolve(value, pos)?;
                return self.map_type(pos, key, value);
            }
            "Bytes" | "Time" | "Duration" => {
                return unsupported(pos, &format!("`{name}`"));
            }
            _ => None,
        };
        let found = match simple {
            Some(t) => Some(t),
            None => match self.lookup(pos, name)? {
                Some((Item::Record(i), _)) => Some(Ty::Record(i)),
                Some((Item::Enum(i), _)) => Some(Ty::Enum(i)),
                // A type of the program may have this name.
                None if name == "Color" => Some(Ty::Color),
                _ => None,
            },
        };
        match found {
            Some(t) if args.is_empty() => Ok(t),
            _ => error(pos, "E0204", format!("unknown type `{name}`"), None),
        }
    }

    /// The type after `weak`: a `ref type`, read back as an optional.
    fn weak_type(&self, target: &Type, pos: Pos) -> Res<Ty> {
        let ty = match self.resolve(target, pos)? {
            Ty::Optional(inner) => *inner,
            other => other,
        };
        match ty {
            Ty::Record(id) if self.records[id].by_ref => Ok(Ty::Optional(Box::new(ty))),
            _ => error(pos, "E0231", "`weak` needs a `ref type`", None),
        }
    }

    fn signature(&mut self, f: &'a Function, pos: Pos) -> Res<Signature<'a>> {
        let fails = f
            .fails
            .as_ref()
            .map(|ty| self.resolve(ty, pos))
            .transpose()?;
        let mut params: Vec<ParamInfo<'a>> = Vec::new();
        for p in &f.params {
            let written =
                p.ty.as_ref()
                    .map(|ty| self.resolve(ty, p.pos))
                    .transpose()?;
            let ty = match (written, &p.default) {
                (written, Some(value)) => self.constant_type(value, written.as_ref())?,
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
            Some(ty) => self.resolve(ty, pos)?,
            None => Ty::Unit,
        };
        Ok(Signature {
            module: self.current,
            params,
            ret,
            fails,
            is_async: f.is_async,
        })
    }

    fn method(
        &mut self,
        id: usize,
        f: &'a Function,
        pos: Pos,
        sources: &mut Vec<Source<'a>>,
    ) -> Res<()> {
        let record = &self.records[id];
        let Some(receiver) = f.receiver else {
            return unsupported(pos, "a method without `self`");
        };
        let mutates = receiver == Receiver::Mutate;
        if mutates && !record.by_ref && f.fails.is_some() {
            return unsupported(pos, "`mut self` that `fails` on a value `type`");
        }
        if record.fields.iter().any(|x| x.name == f.name) {
            return error(
                pos,
                "E0201",
                format!("`{}` is already a field", f.name),
                None,
            );
        }
        let name = format!("{}.{}", record.name, f.name);
        let signature = self.signature(f, pos)?;
        let info = MethodInfo {
            index: sources.len() + 1,
            mutates,
            public: f.vis != Visibility::Private,
        };
        if self.methods.insert((id, &f.name), info).is_some() {
            return error(pos, "E0201", format!("`{}` repeats", f.name), None);
        }
        self.signatures.push(signature);
        sources.push(Source {
            module: self.current,
            pos,
            name,
            body: &f.body,
            public: f.vis != Visibility::Private,
            drops: false,
            this: Some((id, mutates)),
            role: Role::Plain,
        });
        Ok(())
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

    fn constant(&mut self, b: &mut Body, pos: Pos, value: Constant) -> Res<Reg> {
        let k = count(self.constants.len());
        self.constants.push(value);
        let dst = Self::register(b, pos, 1)?;
        b.emit(Instr::Const { dst, k });
        Ok(dst)
    }

    fn function(&mut self, index: usize, source: &Source<'a>) -> Res<Code> {
        let (id, pos) = (index - 1, source.pos);
        let ret = self.signatures[id].ret.clone();
        let mut b = Body::new(ret.clone());
        b.fails.clone_from(&self.signatures[id].fails);
        b.line = pos.line;
        if let Role::Create(record) = source.role {
            return self.create_component(b, source, record);
        }
        if let Role::Native(native) = source.role {
            let class = match self.signatures[id].fails {
                Some(Ty::Record(id)) => count(id),
                _ => 0,
            };
            return Self::native(b, source, native, class);
        }
        b.component = source.role != Role::Plain;
        b.is_async = self.signatures[id].is_async;
        if let Some((record, mutable)) = source.this {
            // `self` is always register 0.
            Self::register(&mut b, pos, 1)?;
            b.self_type = Some(record);
            b.self_mutable = mutable;
        }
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
        for stmt in source.body {
            self.statement(&mut b, stmt)?;
        }
        if ret != Ty::Unit && !always_returns(source.body) {
            return error(
                pos,
                "E0207",
                format!("`{}` does not return a value on every path", source.name),
                Some("end every branch with `return`"),
            );
        }
        b.emit(Instr::Return { src: None });
        if b.component {
            let effects = Effects {
                module: source.module,
                view: source.role == Role::View,
                writes: b.writes,
                calls: std::mem::take(&mut b.calls),
            };
            self.effects.insert(index, effects);
        }
        let header = Header {
            params: count(self.signatures[id].params.len() + usize::from(source.this.is_some())),
            public: source.public,
            method_of: source.this.map(|(record, _)| count(record)),
            drops: source.drops,
            is_async: b.is_async,
        };
        Ok(b.finish(&source.name, source.module, header))
    }

    /// A function that waits for the host. Its error, of type `class`, only
    /// has a message.
    fn native(mut b: Body, source: &Source<'a>, call: Native, class: u32) -> Res<Code> {
        let params = call.params();
        let args = Self::register(&mut b, source.pos, params)?;
        let dst = Self::register(&mut b, source.pos, 1)?;
        let handler = OnError { to: 0, reg: dst };
        let at = b.emit(Instr::Native {
            call,
            dst,
            args,
            on_error: call.fails().then_some(handler),
        });
        b.emit(Instr::Return { src: Some(dst) });
        if call.fails() {
            let failed = b.here();
            b.patch(at, failed);
            b.emit(Instr::Pack {
                dst,
                start: dst,
                count: 1,
                shape: Shape::Type(class),
            });
            b.emit(Instr::Fail { src: dst });
        }
        let header = Header {
            params,
            public: source.public,
            is_async: true,
            ..Header::default()
        };
        Ok(b.finish(&source.name, source.module, header))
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
            .any(|l| !matches!(l.ty, Ty::Int | Ty::Float | Ty::Bool | Ty::Color | Ty::Unit));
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
    /// Releases registers from `start` up, so objects die where the program says.
    fn release(&self, b: &mut Body, start: Reg) {
        // Only programs with `ref type` can tell when a value is released.
        if !self.classes.is_empty() && b.high > start {
            b.emit(Instr::Clear {
                start,
                count: b.high - start,
            });
        }
    }

    fn statement(&mut self, b: &mut Body, stmt: &'a Stmt) -> Res<()> {
        self.statement_kind(b, stmt)?;
        self.release(b, b.next);
        Ok(())
    }

    // One `match` arm per construct reads better than many small functions.
    #[allow(clippy::too_many_lines)]
    fn statement_kind(&mut self, b: &mut Body, stmt: &'a Stmt) -> Res<()> {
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
                    mark: b.next,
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
                if let Some(mark) = b.loops.last().map(|l| l.mark) {
                    self.release(b, mark);
                }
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
            StmtKind::Widget {
                name,
                value,
                properties,
                body,
            } => self.widget(b, pos, name, value.as_ref(), properties, body.as_ref())?,
            StmtKind::Emit(event) => self.emit_event(b, pos, event)?,
            StmtKind::Spawn(call) => self.spawn(b, pos, Task::Call(call))?,
            StmtKind::SpawnBlock(body) => self.spawn(b, pos, Task::Block(body))?,
            StmtKind::On { .. } => {
                return error(
                    pos,
                    "E0402",
                    "`on` goes directly inside a widget",
                    Some("put the `if` or the `for` inside the handler"),
                );
            }
            StmtKind::Function(_)
            | StmtKind::Type { .. }
            | StmtKind::Enum { .. }
            | StmtKind::Component { .. } => {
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
        let one = self.constant(b, pos, Constant::Int(1))?;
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
            // Looping over a map visits its keys.
            let (r, inner) = match ty {
                Ty::List(inner) => (r, *inner),
                Ty::Map(key, _) => {
                    let keys = Self::register(b, pos, 1)?;
                    b.emit(Instr::Keys { dst: keys, map: r });
                    (keys, *key)
                }
                _ => {
                    let message = "`for` needs a list, a map or a range";
                    return error(iter.pos, "E0203", message, None);
                }
            };
            // A copy, so changing the variable inside the loop does not change the loop.
            let list = Self::register(b, pos, 1)?;
            b.emit(Instr::Move { dst: list, src: r });
            let zero = self.constant(b, pos, Constant::Int(0))?;
            b.emit(Instr::Move {
                dst: index,
                src: zero,
            });
            (Some(list), inner, b.here())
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
            mark: b.next,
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
                step: Step::Data(0),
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
                        (Ty::Enum(id), ExprKind::Member(base, n)) if matches!(self.item_at(b, base)?, Some((Item::Enum(e), _)) if e == *id) => {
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
                            self.constant(b, e.pos, Constant::Case(count(c)))?
                        }
                        _ => {
                            if let ExprKind::Name(n) = &e.kind
                                && !matches!(self.lookup(e.pos, n)?, Some((Item::Const(_), _)))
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
                    let wanted = self.constant(b, pos, Constant::Case(count(c)))?;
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
                            step: Step::Data(at),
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
        let Some((callee, args)) = Self::as_call(b, e) else {
            return error(e.pos, "E0215", "this value is not used", None);
        };
        match &callee.kind {
            ExprKind::Name(n) if n == "print" => {
                let [Arg { name: None, value }] = args else {
                    return error(e.pos, "E0216", "`print` takes one value", None);
                };
                let (src, ty) = self.expr(b, value, None)?;
                let enum_id = self.printable(value.pos, &ty)?;
                b.emit(Instr::Print { src, enum_id });
            }
            _ => {
                let (_, _, pending) = self.call(b, e.pos, callee, args, true)?;
                if let Some((at, error_type)) = pending {
                    Self::route_to_catch(b, e.pos, at, &error_type)?;
                }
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

    /// Finds a field that the code at hand may use: `inside` is the type of `self`.
    fn field(&self, pos: Pos, ty: &Ty, name: &str, inside: Option<usize>) -> Res<(Step, Ty, bool)> {
        let Ty::Record(id) = ty else {
            return error(
                pos,
                "E0218",
                format!("{} has no member `{name}`", self.name_of(ty)),
                matches!(ty, Ty::Optional(_)).then_some("unwrap it with `if let` first"),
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
        let field = &record.fields[i];
        if !field.public && inside != Some(*id) {
            return error(
                pos,
                "E0219",
                format!("field `{name}` of `{}` is private", record.name),
                Some("declare it with `pub` to use it outside the type"),
            );
        }
        Ok((field_of(*id, i), field.ty.clone(), field.weak))
    }

    /// Whether `name` is a field of the type whose method is being compiled.
    fn own_field(&self, b: &Body, name: &str) -> bool {
        b.self_type
            .is_some_and(|id| self.records[id].fields.iter().any(|f| f.name == name))
    }

    fn is_prop(&self, b: &Body, name: &str) -> bool {
        b.component
            && b.self_type.is_some_and(|id| {
                self.records[id]
                    .fields
                    .iter()
                    .any(|f| f.prop && f.name == name)
            })
    }

    fn is_ref(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Record(id) if self.records[*id].by_ref)
    }

    /// Resolves where an expression lives, and whether it can be modified there.
    fn place(&mut self, b: &mut Body, e: &'a Expr) -> Res<Place> {
        let fixed = |root, ty| Place {
            root,
            path: Vec::new(),
            ty,
            entry: false,
            mutable: false,
            weak: false,
        };
        Ok(match &e.kind {
            ExprKind::Name(name) if b.lookup(name).is_some() => {
                let Some(l) = b.lookup(name) else {
                    return error(e.pos, "E0221", format!("unknown name `{name}`"), None);
                };
                Place {
                    mutable: l.mutable,
                    ..fixed(l.reg, l.ty.clone())
                }
            }
            ExprKind::Name(name) if self.own_field(b, name) => {
                let ty = Ty::Record(b.self_type.unwrap_or_default());
                let (i, ty, weak) = self.field(e.pos, &ty, name, b.self_type)?;
                Place {
                    root: 0,
                    path: vec![i],
                    ty,
                    entry: false,
                    mutable: b.self_mutable && !self.is_prop(b, name),
                    weak,
                }
            }
            ExprKind::SelfValue if b.self_type.is_some() && !b.component => Place {
                mutable: b.self_mutable,
                ..fixed(0, Ty::Record(b.self_type.unwrap_or_default()))
            },
            // `State.loading` is a value, not a place.
            ExprKind::Member(base, name) if !self.names_a_container(b, base) => {
                let mut place = self.place(b, base)?;
                let (i, ty, weak) = self.field(e.pos, &place.ty, name, b.self_type)?;
                // An object can be changed by whoever holds it, except `self` in a read method.
                if self.is_ref(&place.ty) && base.kind != ExprKind::SelfValue {
                    place.mutable = true;
                }
                place.path.push(i);
                Place { ty, weak, ..place }
            }
            ExprKind::Index(base, index) => {
                let mut place = self.place(b, base)?;
                let (key, ty, entry) = self.indexed(e.pos, &place.ty)?;
                let (r, found) = self.expr(b, index, Some(&key))?;
                self.require(index.pos, &key, &found)?;
                // A private copy, so the index cannot change before it is used.
                let at = Self::register(b, e.pos, 1)?;
                b.emit(Instr::Move { dst: at, src: r });
                place.path.push(Step::Index(at));
                Place {
                    ty,
                    entry,
                    weak: false,
                    ..place
                }
            }
            _ => {
                let (r, ty) = self.expr(b, e, None)?;
                fixed(r, ty)
            }
        })
    }

    /// For `value[index]`: the type of the index, the type read, and whether it may be missing.
    fn indexed(&self, pos: Pos, ty: &Ty) -> Res<(Ty, Ty, bool)> {
        match ty {
            Ty::List(inner) => Ok((Ty::Int, (**inner).clone(), false)),
            Ty::Map(key, value) => Ok(((**key).clone(), Ty::Optional(value.clone()), true)),
            _ => error(
                pos,
                "E0203",
                format!("{} cannot be indexed", self.name_of(ty)),
                matches!(ty, Ty::Optional(_)).then_some("unwrap it with `if let` first"),
            ),
        }
    }

    /// Loads the value of a place into a register.
    fn read(b: &mut Body, pos: Pos, place: &Place) -> Res<Reg> {
        let mut current = place.root;
        for step in &place.path {
            let dst = Self::register(b, pos, 1)?;
            b.emit(Instr::Get {
                dst,
                obj: current,
                step: *step,
            });
            current = dst;
        }
        Ok(current)
    }

    fn require_mutable(b: &mut Body, pos: Pos, place: &Place) -> Res<()> {
        if place.mutable {
            b.writes |= b.component && place.root == 0;
            return Ok(());
        }
        let help = if b.component && place.root == 0 {
            "a `prop` comes from outside; keep what changes in a `state`"
        } else if b.self_type.is_some() && !b.self_mutable {
            "declare the method with `mut self`"
        } else {
            "declare it with `var`"
        };
        error(pos, "E0220", "this cannot change", Some(help))
    }

    fn assign(
        &mut self,
        b: &mut Body,
        target: &'a Expr,
        op: Option<BinOp>,
        value: &'a Expr,
    ) -> Res<()> {
        let place = self.place(b, target)?;
        Self::require_mutable(b, target.pos, &place)?;
        // Assigning to a key takes a value, even though reading it may give `none`.
        let wanted = match &place.ty {
            Ty::Optional(inner) if place.entry && op.is_none() => (**inner).clone(),
            ty => ty.clone(),
        };
        let (mut src, found) = self.expr(b, value, Some(&wanted))?;
        self.require(value.pos, &wanted, &found)?;
        if let Some(op) = op {
            let current = Self::read(b, target.pos, &place)?;
            let dst = Self::register(b, target.pos, 1)?;
            let (op, _) = self.operator(target.pos, op, &place.ty)?;
            b.emit(Instr::Bin {
                op,
                dst,
                a: current,
                b: src,
            });
            src = dst;
        }
        if place.weak {
            let dst = Self::register(b, target.pos, 1)?;
            b.emit(Instr::Downgrade { dst, src });
            src = dst;
        }
        b.emit(Instr::Set {
            root: place.root,
            path: place.path,
            src,
        });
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
                (self.constant(b, pos, Constant::Int(v))?, Ty::Int)
            }
            ExprKind::Float(v) => (self.constant(b, pos, Constant::Float(*v))?, Ty::Float),
            ExprKind::Bool(v) => (self.constant(b, pos, Constant::Bool(*v))?, Ty::Bool),
            ExprKind::Text(parts) => (self.text(b, pos, parts)?, Ty::Text),
            ExprKind::Name(name) => {
                if let Some(l) = b.lookup(name) {
                    (l.reg, l.ty.clone())
                } else if self.own_field(b, name) {
                    let place = self.place(b, e)?;
                    (Self::read(b, pos, &place)?, place.ty)
                } else if let Some((Item::Const(value), home)) = self.lookup(pos, name)? {
                    self.const_value(b, value, home, expected)?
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
                    return Ok((self.constant(b, pos, Constant::Int(i64::MIN))?, Ty::Int));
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
                    shape: Shape::List,
                });
                (dst, Ty::List(Box::new(inner)))
            }
            ExprKind::Index(base, index) => {
                let (obj, ty) = self.expr(b, base, None)?;
                let (key, ty, _) = self.indexed(pos, &ty)?;
                let (i, found) = self.expr(b, index, Some(&key))?;
                self.require(index.pos, &key, &found)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Get {
                    dst,
                    obj,
                    step: Step::Index(i),
                });
                (dst, ty)
            }
            ExprKind::Member(base, name) => {
                // `State.loading` or `shapes.Color.red`
                if let Some((Item::Enum(id), _)) = self.item_at(b, base)? {
                    let Some(c) = self.enums[id].cases.iter().position(|c| c == name) else {
                        let message = format!("`{}` has no case `{name}`", self.enums[id].name);
                        return error(pos, "E0213", message, None);
                    };
                    if self.enums[id].with_data {
                        return Ok((self.choice(b, pos, id, c, &[])?, Ty::Enum(id)));
                    }
                    return Ok((
                        self.constant(b, pos, Constant::Case(count(c)))?,
                        Ty::Enum(id),
                    ));
                }
                // `module.CONSTANT`
                if let Some(alias) = self.path_name(b, base)
                    && self.is_alias(&alias)
                {
                    return match self.item_at(b, e)? {
                        Some((Item::Const(value), home)) => {
                            self.const_value(b, value, home, expected)
                        }
                        _ => error(
                            pos,
                            "E0305",
                            format!("`{alias}` has no value `{name}`"),
                            None,
                        ),
                    };
                }
                let (obj, ty) = self.expr(b, base, None)?;
                let (i, ty, _) = self.field(pos, &ty, name, b.self_type)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Get { dst, obj, step: i });
                (dst, ty)
            }
            ExprKind::Await(_) | ExprKind::Call(..) => {
                let Some((callee, args)) = Self::as_call(b, e) else {
                    return error(pos, "E0501", "`await` goes before a call", None);
                };
                let (dst, ty, pending) = self.call(b, pos, callee, args, false)?;
                if let Some((at, error_type)) = pending {
                    Self::route_to_catch(b, pos, at, &error_type)?;
                }
                (dst, ty)
            }
            ExprKind::None => match expected {
                Some(ty @ Ty::Optional(_)) => (self.constant(b, pos, Constant::Unit)?, ty.clone()),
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
            ExprKind::SelfValue if b.component => {
                return error(
                    pos,
                    "E0230",
                    "a component does not use `self`",
                    Some("write the name of the state or the function alone"),
                );
            }
            ExprKind::SelfValue => match b.self_type {
                Some(id) => (0, Ty::Record(id)),
                None => return error(pos, "E0230", "`self` belongs to methods", None),
            },
            ExprKind::Translatable(_) => return unsupported(pos, "translatable text `t\"...\"`"),
            ExprKind::Bytes(_) => return unsupported(pos, "`b\"...\"`"),
            ExprKind::Map(entries) => self.map_literal(b, pos, entries, expected)?,
            ExprKind::Tuple(_) => return unsupported(pos, "a tuple"),
            ExprKind::Try(inner) => self.try_expr(b, pos, inner)?,
            ExprKind::Range(..) => return unsupported(pos, "a range outside `for` and `match`"),
            ExprKind::Lambda(..) => return unsupported(pos, "an anonymous function"),
        })
    }

    fn text(&mut self, b: &mut Body, pos: Pos, parts: &'a [TextPart]) -> Res<Reg> {
        match parts {
            [] => return self.constant(b, pos, Constant::Text(String::new())),
            [TextPart::Literal(s)] => {
                return self.constant(b, pos, Constant::Text(s.as_str().into()));
            }
            _ => {}
        }
        let start = Self::register(b, pos, count(parts.len()))?;
        let mut enums = Vec::with_capacity(parts.len());
        for (slot, part) in (start..).zip(parts) {
            let (src, enum_id) = match part {
                TextPart::Literal(s) => (
                    self.constant(b, pos, Constant::Text(s.as_str().into()))?,
                    None,
                ),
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

    /// A call, checking that it has `await` if it waits, and only then. As a `statement` its
    /// value is not used.
    fn call(
        &mut self,
        b: &mut Body,
        pos: Pos,
        callee: &'a Expr,
        args: &'a [Arg],
        statement: bool,
    ) -> Res<(Reg, Ty, Pending)> {
        // The calls inside the arguments have their own.
        let awaited = std::mem::take(&mut b.awaited);
        b.waits = false;
        let result = self.dispatch(b, pos, callee, args, statement)?;
        match (awaited, std::mem::take(&mut b.waits)) {
            (false, true) => error(
                pos,
                "E0502",
                "the result of an `async fn` has to be waited for",
                Some("write `await` before the call, or start it with `spawn`"),
            ),
            (true, false) => error(
                pos,
                "E0501",
                "this is not an `async fn`: there is nothing to wait for",
                Some("call it without `await` or `spawn`"),
            ),
            (true, true) if !b.is_async => error(
                pos,
                "E0503",
                "`await` only works in an `async fn` or in a `spawn:` block",
                Some("start it with `spawn`, so the window does not freeze"),
            ),
            _ => Ok(result),
        }
    }

    /// The call an expression is, taking note of the `await` before it.
    fn as_call<'e>(b: &mut Body, e: &'e Expr) -> Option<(&'e Expr, &'e [Arg])> {
        let (call, awaited) = match &e.kind {
            ExprKind::Await(inner) => (&**inner, true),
            _ => (e, false),
        };
        let ExprKind::Call(callee, args) = &call.kind else {
            return None;
        };
        b.awaited = awaited;
        Some((callee, args))
    }

    fn dispatch(
        &mut self,
        b: &mut Body,
        pos: Pos,
        callee: &'a Expr,
        args: &'a [Arg],
        statement: bool,
    ) -> Res<(Reg, Ty, Pending)> {
        if matches!(&callee.kind, ExprKind::Name(n) if n == "print") {
            return error(pos, "E0208", "`print` gives no value", None);
        }
        match self.item_at(b, callee)? {
            Some((Item::Record(id), _)) => self.construct(b, pos, id, args),
            Some((Item::Function(index), _)) => self.call_function(b, pos, index, args),
            None if matches!(&callee.kind, ExprKind::Name(n) if n == "Color") => {
                self.color(b, pos, args)
            }
            _ => match &callee.kind {
                ExprKind::Member(target, method) => {
                    self.member_call(b, pos, target, method, args, statement)
                }
                ExprKind::Name(name)
                    if b.component
                        && b.self_type
                            .is_some_and(|id| self.methods.contains_key(&(id, name.as_str()))) =>
                {
                    let id = b.self_type.unwrap_or_default();
                    if let Some(method) = self.methods.get(&(id, name.as_str())) {
                        b.calls.push((method.index, pos));
                    }
                    let this = Place {
                        root: 0,
                        path: Vec::new(),
                        ty: Ty::Record(id),
                        mutable: false,
                        weak: false,
                        entry: false,
                    };
                    self.require_runtime(pos)?;
                    self.method_call(b, pos, id, callee, &this, name, args)
                }
                ExprKind::Name(name) => {
                    let method = b
                        .self_type
                        .is_some_and(|id| self.methods.contains_key(&(id, name.as_str())));
                    error(
                        pos,
                        "E0221",
                        format!("unknown function `{name}`"),
                        method.then_some("call a method with `self.` in front"),
                    )
                }
                _ => unsupported(pos, "calling this"),
            },
        }
    }

    /// `Color("#2563EB")`: the text is part of the program, so mistakes show before it runs.
    fn color(&mut self, b: &mut Body, pos: Pos, args: &'a [Arg]) -> Res<(Reg, Ty, Pending)> {
        let written = match args {
            [Arg { name: None, value }] => match &value.kind {
                ExprKind::Text(parts) => match parts.as_slice() {
                    [TextPart::Literal(text)] => text.strip_prefix('#'),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let number = written
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|c| c.is_ascii_hexdigit()))
            .and_then(|digits| i64::from_str_radix(digits, 16).ok());
        let Some(number) = number else {
            return error(
                pos,
                "E0232",
                "`Color` takes a text with `#` and six digits from 0 to F",
                Some("write it as `Color(\"#2563EB\")`: red, green and blue"),
            );
        };
        let reg = self.constant(b, pos, Constant::Int(number))?;
        Ok((reg, Ty::Color, None))
    }

    fn require_runtime(&self, pos: Pos) -> Res<()> {
        if self.constant_context {
            return error(
                pos,
                "E0205",
                "this value must be known before the program runs",
                Some("use literals and constants only"),
            );
        }
        Ok(())
    }

    /// `Type(field = value)`
    fn construct(
        &mut self,
        b: &mut Body,
        pos: Pos,
        id: usize,
        args: &'a [Arg],
    ) -> Res<(Reg, Ty, Pending)> {
        self.require_runtime(pos)?;
        let record = &self.records[id];
        let (name, home) = (record.name.clone(), record.module);
        // "A type with private fields can only be built through a public function."
        if home != self.current && record.fields.iter().any(|f| !f.public) {
            return error(
                pos,
                "E0306",
                format!("`{name}` has private fields"),
                Some("call a `pub` function of its file that builds it"),
            );
        }
        // A type with a single field may be built without naming it (record 0013).
        let lone = record.fields.len() == 1 && args.len() == 1;
        if !lone && args.iter().any(|a| a.name.is_none()) {
            return error(
                pos,
                "E0216",
                format!("name the fields when creating `{name}`"),
                Some("write `field = value`"),
            );
        }
        let inside = b.self_type == Some(id);
        let wanted: Vec<(&str, Ty, Option<&'a Expr>, bool)> = record
            .fields
            .iter()
            .map(|f| (f.name, f.ty.clone(), f.default, f.public || inside))
            .collect();
        let weak: Vec<bool> = record.fields.iter().map(|f| f.weak).collect();
        let (class, by_ref) = (count(id), record.by_ref);
        let start = self.arguments(b, pos, &name, home, &given(args), &wanted)?;
        for (slot, _) in (start..).zip(&weak).filter(|(_, weak)| **weak) {
            b.emit(Instr::Downgrade {
                dst: slot,
                src: slot,
            });
        }
        let dst = Self::register(b, pos, 1)?;
        let fields = count(wanted.len());
        b.emit(if by_ref {
            Instr::New {
                dst,
                start,
                count: fields,
                class,
            }
        } else {
            Instr::Pack {
                dst,
                start,
                count: fields,
                shape: Shape::Type(class),
            }
        });
        Ok((dst, Ty::Record(id), None))
    }

    fn call_function(
        &mut self,
        b: &mut Body,
        pos: Pos,
        index: usize,
        args: &'a [Arg],
    ) -> Res<(Reg, Ty, Pending)> {
        self.require_runtime(pos)?;
        let signature = &self.signatures[index - 1];
        let ret = signature.ret.clone();
        let fails = signature.fails.clone();
        let home = signature.module;
        let is_async = signature.is_async;
        let wanted: Vec<(&str, Ty, Option<&'a Expr>, bool)> = signature
            .params
            .iter()
            .map(|p| (p.name, p.ty.clone(), p.default, true))
            .collect();
        let start = self.arguments(b, pos, "this function", home, &given(args), &wanted)?;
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
            keep_self: false,
        });
        b.waits = is_async;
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
        let tag = self.constant(b, pos, Constant::Case(count(case)))?;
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
            shape: Shape::Choice,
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
        let Some((callee, args)) = Self::as_call(b, inner) else {
            return error(pos, "E0228", "`try` goes before a call that can fail", None);
        };
        let (dst, ty, pending) = self.call(b, inner.pos, callee, args, false)?;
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
        } else if b.inline {
            return error(
                pos,
                "E0229",
                "`try` needs somebody to give the error to",
                Some("handle it here: put the call in a `try:` block with `catch`"),
            );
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
            step: field_of(*id, i),
        });
        Ok(Some(dst))
    }

    /// `left or right`: boolean, or a default for `T?` and for a call that can fail.
    fn or(&mut self, b: &mut Body, pos: Pos, left: &'a Expr, right: &'a Expr) -> Res<(Reg, Ty)> {
        let dst = Self::register(b, pos, 1)?;
        let (src, ty, pending) = if let Some((callee, args)) = Self::as_call(b, left) {
            self.call(b, left.pos, callee, args, false)?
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

    /// `value.name(args)`: a `choice` case, a method, `len` or, as a statement, `push`.
    fn member_call(
        &mut self,
        b: &mut Body,
        pos: Pos,
        base: &'a Expr,
        name: &str,
        args: &'a [Arg],
        statement: bool,
    ) -> Res<(Reg, Ty, Pending)> {
        // `Shape.circle(2.0)`
        if let Some((Item::Enum(id), _)) = self.item_at(b, base)? {
            let Some(c) = self.enums[id].cases.iter().position(|c| *c == name) else {
                let message = format!("`{}` has no case `{name}`", self.enums[id].name);
                return error(pos, "E0213", message, None);
            };
            return Ok((self.choice(b, pos, id, c, args)?, Ty::Enum(id), None));
        }
        if let Some(alias) = self.path_name(b, base)
            && self.is_alias(&alias)
        {
            let message = format!("`{alias}` has no function or type `{name}`");
            return error(pos, "E0305", message, None);
        }
        let place = self.place(b, base)?;
        match &place.ty {
            Ty::List(inner) if name == "push" => {
                if !statement {
                    return error(pos, "E0208", "`push` gives no value", None);
                }
                Self::require_mutable(b, base.pos, &place)?;
                let [Arg { name: None, value }] = args else {
                    return error(pos, "E0216", "`push` takes one value", None);
                };
                let (src, found) = self.expr(b, value, Some(inner))?;
                self.require(value.pos, inner, &found)?;
                b.emit(Instr::Push {
                    root: place.root,
                    path: place.path,
                    src,
                });
                Ok((0, Ty::Unit, None))
            }
            Ty::Map(key, _) if name == "remove" => {
                if !statement {
                    return error(pos, "E0208", "`remove` gives no value", None);
                }
                Self::require_mutable(b, base.pos, &place)?;
                let [Arg { name: None, value }] = args else {
                    return error(pos, "E0216", "`remove` takes one key", None);
                };
                let (r, found) = self.expr(b, value, Some(key))?;
                self.require(value.pos, key, &found)?;
                b.emit(Instr::Remove {
                    root: place.root,
                    path: place.path,
                    key: r,
                });
                Ok((0, Ty::Unit, None))
            }
            Ty::List(_) | Ty::Map(..) if name == "len" => {
                if !args.is_empty() {
                    return error(pos, "E0216", "`len` takes no values", None);
                }
                let list = Self::read(b, pos, &place)?;
                let dst = Self::register(b, pos, 1)?;
                b.emit(Instr::Len { dst, list });
                Ok((dst, Ty::Int, None))
            }
            Ty::Record(id) => self.method_call(b, pos, *id, base, &place, name, args),
            ty => error(
                pos,
                "E0218",
                format!("{} has no method `{name}`", self.name_of(ty)),
                matches!(ty, Ty::Optional(_)).then_some("unwrap it with `if let` first"),
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn method_call(
        &mut self,
        b: &mut Body,
        pos: Pos,
        id: usize,
        base: &'a Expr,
        place: &Place,
        name: &str,
        args: &'a [Arg],
    ) -> Res<(Reg, Ty, Pending)> {
        let type_name = &self.records[id].name;
        let Some(method) = self.methods.get(&(id, name)).copied() else {
            return error(
                pos,
                "E0218",
                format!("`{type_name}` has no method `{name}`"),
                None,
            );
        };
        if !method.public && b.self_type != Some(id) {
            return error(
                pos,
                "E0219",
                format!("method `{name}` of `{type_name}` is private"),
                Some("declare it with `pub` to use it outside the type"),
            );
        }
        let by_value = !self.records[id].by_ref;
        if method.mutates {
            if by_value {
                Self::require_mutable(b, base.pos, place)?;
            } else if base.kind == ExprKind::SelfValue {
                let own = Place {
                    root: 0,
                    path: Vec::new(),
                    ty: place.ty.clone(),
                    mutable: b.self_mutable,
                    weak: false,
                    entry: false,
                };
                Self::require_mutable(b, base.pos, &own)?;
            }
        }
        let signature = &self.signatures[method.index - 1];
        let home = signature.module;
        let is_async = signature.is_async;
        let ret = signature.ret.clone();
        let fails = signature.fails.clone();
        let wanted: Vec<(&str, Ty, Option<&'a Expr>, bool)> = signature
            .params
            .iter()
            .map(|p| (p.name, p.ty.clone(), p.default, true))
            .collect();
        let params = self.arguments(b, pos, name, home, &given(args), &wanted)?;
        // `self` is read after the arguments, so changes they make are not lost.
        let this = Self::read(b, pos, place)?;
        let total = count(wanted.len() + 1);
        let block = Self::register(b, pos, total)?;
        b.emit(Instr::Move {
            dst: block,
            src: this,
        });
        for (dst, src) in (block + 1..).zip(params..params + total - 1) {
            b.emit(Instr::Move { dst, src });
        }
        let dst = Self::register(b, pos, 1)?;
        let error_reg = if fails.is_some() {
            Some(Self::register(b, pos, 1)?)
        } else {
            None
        };
        let keep_self = method.mutates && by_value;
        b.line = pos.line;
        let at = b.emit(Instr::Call {
            func: count(method.index),
            dst,
            args: block,
            argc: total,
            on_error: error_reg.map(|reg| OnError { to: 0, reg }),
            keep_self,
        });
        b.waits = is_async;
        if keep_self {
            b.emit(Instr::Set {
                root: place.root,
                path: place.path.clone(),
                src: block,
            });
        }
        Ok((dst, ret, fails.map(|ty| (at, ty))))
    }

    /// Places the arguments of a call or constructor in consecutive registers, in order.
    fn arguments(
        &mut self,
        b: &mut Body,
        pos: Pos,
        callee: &str,
        home: usize,
        args: &[(Option<&str>, &'a Expr)],
        wanted: &[(&str, Ty, Option<&'a Expr>, bool)],
    ) -> Res<Reg> {
        let mut given: Vec<Option<&'a Expr>> = vec![None; wanted.len()];
        for (i, (name, value)) in args.iter().enumerate() {
            let at = match name {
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
                    let Some(at) = wanted.iter().position(|w| w.0 == *n) else {
                        return error(pos, "E0216", format!("`{callee}` has no `{n}`"), None);
                    };
                    at
                }
            };
            let (name, _, _, public) = &wanted[at];
            if !public {
                return error(
                    value.pos,
                    "E0219",
                    format!("field `{name}` of `{callee}` is private"),
                    Some("declare it with `pub` to set it from outside"),
                );
            }
            if given[at].replace(value).is_some() {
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
                let outer = std::mem::replace(&mut self.current, home);
                let (r, found) = self.constant_expr(b, default, Some(ty))?;
                self.current = outer;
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
