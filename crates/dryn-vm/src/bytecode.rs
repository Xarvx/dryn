// SPDX-License-Identifier: Zlib

//! Instructions and programs.

use crate::Value;

/// A register of the current frame.
pub type Reg = u32;

/// Binary operators. Operand types are checked by the compiler.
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
}

/// One step from a value to something inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// A field of a record, by position.
    Field(u32),
    /// An element of a list or an entry of a map; the register holds the index or key.
    Index(Reg),
}

/// Where a failed call continues in the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnError {
    /// Instruction index.
    pub to: usize,
    /// Register that receives the error.
    pub reg: Reg,
}

/// One instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Instr {
    /// `dst = constants[k]`
    Const {
        /// Destination.
        dst: Reg,
        /// Constant index.
        k: u32,
    },
    /// `dst = src`
    Move {
        /// Destination.
        dst: Reg,
        /// Source.
        src: Reg,
    },
    /// Releases the values of `count` registers starting at `start`.
    Clear {
        /// First register.
        start: Reg,
        /// How many.
        count: u32,
    },
    /// `dst = a op b`
    Bin {
        /// Operator.
        op: BinOp,
        /// Destination.
        dst: Reg,
        /// Left.
        a: Reg,
        /// Right.
        b: Reg,
    },
    /// `dst = -src`
    Neg {
        /// Destination.
        dst: Reg,
        /// Source.
        src: Reg,
    },
    /// `dst = not src`
    Not {
        /// Destination.
        dst: Reg,
        /// Source.
        src: Reg,
    },
    /// Continues at `to`.
    Jump {
        /// Instruction index.
        to: usize,
    },
    /// Continues at `to` when `cond` is `false`.
    JumpIfFalse {
        /// Condition register.
        cond: Reg,
        /// Instruction index.
        to: usize,
    },
    /// Continues at `to` when `cond` is `true`.
    JumpIfTrue {
        /// Condition register.
        cond: Reg,
        /// Instruction index.
        to: usize,
    },
    /// Calls a function; the arguments are moved out of consecutive registers.
    Call {
        /// Function index.
        func: u32,
        /// Where the result goes.
        dst: Reg,
        /// First argument register.
        args: Reg,
        /// Argument count.
        argc: u32,
        /// Where to go if the function fails.
        on_error: Option<OnError>,
        /// Copy the callee's `self` back into `args` when it returns.
        keep_self: bool,
    },
    /// Creates an object of a `ref type` from consecutive registers.
    New {
        /// Destination.
        dst: Reg,
        /// First field.
        start: Reg,
        /// How many.
        count: u32,
        /// Class index.
        class: u32,
    },
    /// `dst = weak src`; `none` stays `none`.
    Downgrade {
        /// Destination.
        dst: Reg,
        /// Object.
        src: Reg,
    },
    /// Leaves the function with an error.
    Fail {
        /// Error value.
        src: Reg,
    },
    /// Stops the program because nothing handled an error.
    Abort {
        /// Register with the error message, if it has one.
        message: Option<Reg>,
    },
    /// Continues at `to` when `cond` is `none`.
    JumpIfNone {
        /// Tested register.
        cond: Reg,
        /// Instruction index.
        to: usize,
    },
    /// Leaves the function. `None` returns nothing.
    Return {
        /// Result register.
        src: Option<Reg>,
    },
    /// Builds a list or a record from consecutive registers.
    Pack {
        /// Destination.
        dst: Reg,
        /// First element.
        start: Reg,
        /// How many.
        count: u32,
        /// `true` for a record.
        record: bool,
    },
    /// Joins the text form of consecutive registers.
    Concat {
        /// Destination.
        dst: Reg,
        /// First part.
        start: Reg,
        /// How many.
        count: u32,
        /// Enum names used to print each part, `None` for other types.
        enums: Vec<Option<u32>>,
    },
    /// `dst = obj.field` or `dst = list[index]`
    Get {
        /// Destination.
        dst: Reg,
        /// Record or list.
        obj: Reg,
        /// What to read.
        step: Step,
    },
    /// Builds a map from `count` pairs in consecutive registers: key, value, key, value.
    NewMap {
        /// Destination.
        dst: Reg,
        /// First key.
        start: Reg,
        /// Number of pairs.
        count: u32,
    },
    /// `dst` = the list of keys of `map`, oldest first.
    Keys {
        /// Destination.
        dst: Reg,
        /// Map.
        map: Reg,
    },
    /// Removes a key from a map inside a variable.
    Remove {
        /// Variable.
        root: Reg,
        /// Path to the map.
        path: Vec<Step>,
        /// Key.
        key: Reg,
    },
    /// `dst` = number of elements of `list`, which may also be a map.
    Len {
        /// Destination.
        dst: Reg,
        /// List.
        list: Reg,
    },
    /// `dst` = whether `index` has reached the length of `list`.
    AtEnd {
        /// Destination.
        dst: Reg,
        /// List.
        list: Reg,
        /// Position.
        index: Reg,
    },
    /// Writes into a variable, copying shared data on the way (copy-on-write).
    Set {
        /// Variable.
        root: Reg,
        /// Path inside it.
        path: Vec<Step>,
        /// New value.
        src: Reg,
    },
    /// Appends to a list inside a variable.
    Push {
        /// Variable.
        root: Reg,
        /// Path to the list.
        path: Vec<Step>,
        /// Value.
        src: Reg,
    },
    /// Writes one line to the output.
    Print {
        /// Value.
        src: Reg,
        /// Enum names used to print it, if it is an enum.
        enum_id: Option<u32>,
    },
}

/// A compiled function.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    /// Name, for error messages.
    pub name: String,
    /// How many of the first registers receive arguments, `self` included.
    pub params: u32,
    /// Whether it can end with [`Instr::Fail`].
    pub fails: bool,
    /// Declared with `pub`.
    pub public: bool,
    /// The type it is a method of.
    pub method_of: Option<u32>,
    /// Whether it is a `drop` block, which no instruction may call.
    pub drops: bool,
    /// Index into [`Program::files`].
    pub file: u32,
    /// Registers a frame needs; parameters come first.
    pub registers: u32,
    /// Instructions.
    pub code: Vec<Instr>,
    /// Source line of each instruction.
    pub lines: Vec<u32>,
}

/// A `ref type`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Class {
    /// Name, for reports.
    pub name: String,
    /// File that declares it, as an index into [`Program::files`].
    pub file: u32,
    /// Only its own file may create objects of a type with private fields.
    pub private_fields: bool,
    /// Function that runs when an object is released; it receives `self` in register 0.
    pub drop: Option<u32>,
}

/// A compiled program.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// Functions; index 0 holds the top-level statements.
    pub functions: Vec<Function>,
    /// Constants.
    pub constants: Vec<Value>,
    /// Source files, the entry one first.
    pub files: Vec<String>,
    /// Every `ref type`.
    pub classes: Vec<Class>,
    /// Case names of each enum.
    pub enums: Vec<Vec<String>>,
}
