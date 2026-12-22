// SPDX-License-Identifier: Zlib

//! Syntax tree shared by DScript and (later) the blocks view.
//!
//! Statements keep their comments so a formatter can write the file back without loss.

/// A position in the source file, 1-based; the column is counted in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    /// Line number.
    pub line: u32,
    /// Column number.
    pub col: u32,
}

/// Who can see a declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Visibility {
    /// Only the file or type that declares it (the default).
    #[default]
    Private,
    /// The whole package: `pub(pkg)`.
    Package,
    /// Everyone: `pub`.
    Public,
}

/// A whole source file.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    /// Top-level statements in order.
    pub body: Vec<Stmt>,
    /// Comments after the last statement.
    pub trailing_comments: Vec<String>,
}

/// A statement with its position and comments.
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    /// Where it starts.
    pub pos: Pos,
    /// Comment lines right before it, including `##` documentation.
    pub comments: Vec<String>,
    /// Comment at the end of its first line.
    pub comment_after: Option<String>,
    /// What it does.
    pub kind: StmtKind,
}

/// The body of a block.
pub type Block = Vec<Stmt>;

/// A written type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// A named type with optional arguments, such as `Int` or `Map[Text, Int]`.
    Named {
        /// Dotted name, for example `ui.Color`.
        name: String,
        /// Type arguments.
        args: Vec<Type>,
    },
    /// `T?`
    Optional(Box<Type>),
    /// `weak T`
    Weak(Box<Type>),
}

/// A function parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// Name.
    pub name: String,
    /// Written type, if any.
    pub ty: Option<Type>,
    /// Default value, which makes the parameter optional.
    pub default: Option<Expr>,
    /// Where it is.
    pub pos: Pos,
}

/// The receiver of a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Receiver {
    /// `self`: read only.
    Read,
    /// `mut self`: may modify.
    Mutate,
}

/// A function or method declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    /// Visibility.
    pub vis: Visibility,
    /// Name.
    pub name: String,
    /// `self` or `mut self`, for methods.
    pub receiver: Option<Receiver>,
    /// Parameters, without the receiver.
    pub params: Vec<Param>,
    /// Written return type.
    pub ret: Option<Type>,
    /// Error type after `fails`.
    pub fails: Option<Type>,
    /// Declared with `async fn`.
    pub is_async: bool,
    /// Body.
    pub body: Block,
}

/// A field of a `type` or `ref type`.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Visibility.
    pub vis: Visibility,
    /// Name.
    pub name: String,
    /// Written type, if any.
    pub ty: Option<Type>,
    /// Initial value.
    pub default: Option<Expr>,
}

/// One case of an `enum` or `choice`.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    /// Name.
    pub name: String,
    /// Data types carried by a `choice` case; empty for `enum`.
    pub data: Vec<Type>,
    /// Comment lines before the case.
    pub comments: Vec<String>,
    /// Comment on the same line.
    pub comment_after: Option<String>,
}

/// A member of a type body, with its comments.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// Comment lines before the member.
    pub comments: Vec<String>,
    /// Comment on its first line.
    pub comment_after: Option<String>,
    /// What it is.
    pub kind: MemberKind,
}

/// Kinds of type member.
#[derive(Debug, Clone, PartialEq)]
pub enum MemberKind {
    /// A field.
    Field(Field),
    /// A method.
    Method(Function),
    /// `drop:` destructor of a `ref type`.
    Drop(Block),
    /// `prop name: Type` of a component, given by whoever uses it.
    Prop(Field),
    /// `event name` of a component, sent with `emit` to whoever uses it.
    Event {
        /// Visibility.
        vis: Visibility,
        /// Name.
        name: String,
    },
    /// `state name = value` of a component.
    State(Field),
    /// `view:` of a component.
    View(Block),
}

/// A property of a widget: `name = value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    /// Name.
    pub name: String,
    /// Value.
    pub value: Expr,
    /// Where it is.
    pub pos: Pos,
}

/// One `match` arm.
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    /// Comment lines before the arm.
    pub comments: Vec<String>,
    /// Comment on the pattern line.
    pub comment_after: Option<String>,
    /// Pattern.
    pub pattern: Pattern,
    /// Body.
    pub body: Block,
}

/// What a `match` arm accepts.
#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    /// `_`
    Wildcard,
    /// A literal value or a dotted name (`0`, `"a"`, `loading`).
    Value(Expr),
    /// `a..b`
    Range(Expr, Expr),
    /// `name(x, y)`: a `choice` case with data. Provisional, see the M2 report.
    Case {
        /// Case name.
        name: String,
        /// Names bound to the data.
        bindings: Vec<String>,
    },
}

/// A branch of `if`.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    /// Condition.
    pub cond: Condition,
    /// Comment on the header line.
    pub comment_after: Option<String>,
    /// Body.
    pub body: Block,
}

/// The condition of an `if` or `elif`.
#[derive(Debug, Clone, PartialEq)]
pub enum Condition {
    /// A boolean expression.
    Expr(Expr),
    /// `if let name = expr:` unwraps an optional.
    Let {
        /// Bound name.
        name: String,
        /// Optional value.
        value: Expr,
    },
}

/// What a statement does.
#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    /// `let`, `var` or `const`.
    Declare {
        /// Visibility (only meaningful at the top level).
        vis: Visibility,
        /// Which keyword.
        kind: DeclKind,
        /// Names bound; more than one for `let (a, b) = ...`.
        names: Vec<String>,
        /// Written type.
        ty: Option<Type>,
        /// Value.
        value: Expr,
    },
    /// `target = value`, `target += value`, ...
    Assign {
        /// What changes.
        target: Expr,
        /// `None` for plain `=`, otherwise the operator of `+=` and friends.
        op: Option<BinOp>,
        /// New value.
        value: Expr,
    },
    /// An expression used for its effect.
    Expr(Expr),
    /// `if` with any number of `elif`, and an optional `else`.
    If {
        /// `if` and `elif` branches.
        branches: Vec<Branch>,
        /// `else` body.
        otherwise: Option<Block>,
        /// Comment on the `else` line.
        otherwise_comment: Option<String>,
    },
    /// `for name in iter:`
    For {
        /// Loop variable.
        name: String,
        /// What is iterated.
        iter: Expr,
        /// Body.
        body: Block,
    },
    /// `while cond:`
    While {
        /// Condition.
        cond: Expr,
        /// Body.
        body: Block,
    },
    /// `match value:`
    Match {
        /// Value being matched.
        value: Expr,
        /// Arms.
        arms: Vec<Arm>,
    },
    /// `return`
    Return(Option<Expr>),
    /// `break`
    Break,
    /// `continue`
    Continue,
    /// `emit event`: tells whoever uses the component.
    Emit(String),
    /// `spawn call()`
    Spawn(Expr),
    /// `spawn:`
    SpawnBlock(Block),
    /// `fail error`
    Fail(Expr),
    /// `try:` with `catch name:`
    Try {
        /// Guarded body.
        body: Block,
        /// Name of the caught error.
        name: String,
        /// Comment on the `catch` line.
        handler_comment: Option<String>,
        /// Handler body.
        handler: Block,
    },
    /// A function declaration.
    Function(Function),
    /// `type` or `ref type`.
    Type {
        /// Visibility.
        vis: Visibility,
        /// `true` for `ref type`.
        by_ref: bool,
        /// Name.
        name: String,
        /// Members.
        members: Vec<Member>,
    },
    /// `component`.
    Component {
        /// Visibility.
        vis: Visibility,
        /// Name.
        name: String,
        /// States, functions and the view.
        members: Vec<Member>,
    },
    /// A widget in a view: `Button "Add" padding = 8:`.
    Widget {
        /// Which widget.
        name: String,
        /// The value right after the name.
        value: Option<Expr>,
        /// Properties in order.
        properties: Vec<Property>,
        /// Widgets and handlers inside; `None` without `:`.
        body: Option<Block>,
    },
    /// `on event:` or `on event name:` inside a widget.
    On {
        /// Event.
        event: String,
        /// Name that receives the new value.
        binding: Option<String>,
        /// What it does.
        body: Block,
    },
    /// `enum` or `choice`.
    Enum {
        /// Visibility.
        vis: Visibility,
        /// `true` for `choice`.
        with_data: bool,
        /// Name.
        name: String,
        /// Cases.
        variants: Vec<Variant>,
    },
    /// `import a.b as c`
    Import {
        /// Dotted module path.
        path: String,
        /// Local name after `as`.
        alias: Option<String>,
    },
    /// `from a.b import x, y`
    FromImport {
        /// Dotted module path.
        path: String,
        /// Imported names.
        names: Vec<String>,
    },
}

/// Which keyword declared a binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclKind {
    /// `let`: immutable.
    Let,
    /// `var`: mutable.
    Var,
    /// `const`: known at compile time.
    Const,
}

/// Binary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Rem,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `and`
    And,
    /// `or`: boolean or, or a default for `T?` and failing calls; the type checker decides.
    Or,
}

/// A piece of an interpolated text.
#[derive(Debug, Clone, PartialEq)]
pub enum TextPart {
    /// Literal characters, with escapes already resolved.
    Literal(String),
    /// `{expr}`
    Expr(Box<Expr>),
}

/// An argument of a call.
#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    /// Name of a named argument (`loud = true`).
    pub name: Option<String>,
    /// Value.
    pub value: Expr,
}

/// An expression with its position.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    /// Where it starts.
    pub pos: Pos,
    /// What it is.
    pub kind: ExprKind,
}

/// Kinds of expression.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// Integer literal. `9223372036854775808` is kept so that unary minus can reach `Int` minimum.
    Int(u64),
    /// Float literal.
    Float(f64),
    /// `true` or `false`.
    Bool(bool),
    /// `none`
    None,
    /// `self`
    SelfValue,
    /// A name.
    Name(String),
    /// Text, possibly interpolated.
    Text(Vec<TextPart>),
    /// Translatable literal `t"..."`.
    Translatable(Vec<TextPart>),
    /// `b"..."`
    Bytes(Vec<u8>),
    /// `[a, b]`
    List(Vec<Expr>),
    /// `{k: v}`
    Map(Vec<(Expr, Expr)>),
    /// `a, b` in parentheses.
    Tuple(Vec<Expr>),
    /// `-x`
    Negate(Box<Expr>),
    /// `not x`
    Not(Box<Expr>),
    /// `try expr`
    Try(Box<Expr>),
    /// `await call()`
    Await(Box<Expr>),
    /// `a op b`
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// `a..b`
    Range(Box<Expr>, Box<Expr>),
    /// `f(args)`
    Call(Box<Expr>, Vec<Arg>),
    /// `value.name`
    Member(Box<Expr>, String),
    /// `value[index]`
    Index(Box<Expr>, Box<Expr>),
    /// `fn(x): body`
    Lambda(Vec<Param>, Box<Expr>),
}
