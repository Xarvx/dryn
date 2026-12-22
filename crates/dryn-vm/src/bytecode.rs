// SPDX-License-Identifier: Zlib

//! Instructions and programs.

use serde::{Deserialize, Serialize};

use crate::Value;

/// A register of the current frame.
pub type Reg = u32;

/// Binary operators. Operand types are checked by the compiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    /// Data of a `choice`, by position. The first one is its case.
    Data(u32),
    /// A field of a type.
    Field {
        /// Index into [`Program::classes`]. The value must be of this type.
        class: u32,
        /// Position of the field.
        index: u32,
    },
    /// An element of a list or an entry of a map; the register holds the index or key.
    Index(Reg),
}

/// What [`Instr::Pack`] builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    /// A list.
    List,
    /// A case of a `choice` with its data.
    Choice,
    /// A value of a `type`, as an index into [`Program::classes`].
    Type(u32),
}

/// Where a failed call continues in the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnError {
    /// Instruction index.
    pub to: usize,
    /// Register that receives the error.
    pub reg: Reg,
}

/// One instruction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        /// What it is.
        shape: Shape,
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
    /// Starts a widget. What follows describes it until the matching [`Instr::Close`]. Like
    /// the other three widget instructions, it only works while a view is being built.
    Open {
        /// Which widget.
        widget: Widget,
    },
    /// Sets a property of the widget being described.
    Property {
        /// Which property.
        property: Property,
        /// Value.
        src: Reg,
    },
    /// Says what the widget being described does on an event.
    Handler {
        /// Event.
        event: Trigger,
        /// Function that runs. Its last parameters are the values of the event.
        func: u32,
        /// First register of its arguments, kept until it runs: the component first.
        args: Reg,
        /// Number of arguments.
        argc: u32,
    },
    /// Ends the widget being described.
    Close,
    /// Describes a component inside the view being built. The one that was here the last time
    /// is kept, with its state, and gets the new props.
    Child {
        /// Index into [`Program::components`].
        component: u32,
        /// First register of its props.
        args: Reg,
        /// Number of props.
        count: u32,
        /// What to do on its events. An event without an entry is ignored.
        listeners: Vec<Listener>,
    },
    /// Sends an event of the component in register 0 to whoever placed it. The answer runs
    /// before the next instruction.
    Emit {
        /// Position among the events of the component.
        event: u32,
    },
    /// Starts a task: a function that runs on its own once what is running ends.
    Spawn {
        /// Function index.
        func: u32,
        /// First register of its arguments, which are copied.
        args: Reg,
        /// Number of arguments.
        argc: u32,
    },
    /// Stops the task until the host has done something.
    Native {
        /// What to do.
        call: Native,
        /// Where the result goes.
        dst: Reg,
        /// First register of its arguments. [`Native::params`] says how many.
        args: Reg,
        /// Where to go if it fails. The register gets a text that says why.
        on_error: Option<OnError>,
    },
    /// Writes one line to the output.
    Print {
        /// Value.
        src: Reg,
        /// Enum names used to print it, if it is an enum.
        enum_id: Option<u32>,
    },
}

/// What a view does on an event of a component it places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listener {
    /// Position among the events of the component.
    pub event: u32,
    /// Function that runs.
    pub func: u32,
    /// First register of its arguments, kept until it runs: the component of the view first.
    pub args: Reg,
    /// Number of arguments.
    pub argc: u32,
}

/// What a program can ask the host to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Native {
    /// Asks the user for a file to open. Gives its path, or `none`.
    PickOpen,
    /// Asks the user where to save a file. Gives its path, or `none`.
    PickSave,
    /// Reads the text file at a path.
    ReadText,
    /// Writes a text file: its path and its text.
    WriteText,
}

impl Native {
    /// The one that a function of the module `files` stands for.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "pick_open" => Some(Self::PickOpen),
            "pick_save" => Some(Self::PickSave),
            "read_text" => Some(Self::ReadText),
            "write_text" => Some(Self::WriteText),
            _ => None,
        }
    }

    /// How many arguments it takes.
    #[must_use]
    pub fn params(self) -> u32 {
        match self {
            Self::PickOpen | Self::PickSave => 0,
            Self::ReadText => 1,
            Self::WriteText => 2,
        }
    }

    /// Whether it can fail.
    #[must_use]
    pub fn fails(self) -> bool {
        matches!(self, Self::ReadText | Self::WriteText)
    }
}

/// The engine widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Widget {
    /// A piece of text.
    Text,
    /// Something to press.
    Button,
    /// A line of text to edit.
    TextField,
    /// Several lines of text to edit.
    TextArea,
    /// Children side by side.
    Row,
    /// Children top to bottom.
    Column,
    /// Children one over another.
    Stack,
    /// Children top to bottom over a color.
    Box,
    /// Children top to bottom that move when there is no room.
    Scroll,
}

/// Properties of widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Property {
    /// The text a widget shows, or that a field edits.
    Value,
    /// Its name for screen readers.
    Label,
    /// What an empty field shows.
    Placeholder,
    /// Its language, as a BCP 47 tag.
    Lang,
    /// Space between children.
    Gap,
    /// Space around the content.
    Padding,
    /// Width in logical pixels.
    Width,
    /// Height in logical pixels.
    Height,
    /// Share of the free space.
    Grow,
    /// Whether it takes all the space that is left.
    Fill,
    /// Placement of the children across the axis, by name.
    Align,
    /// Placement of the children along the axis, by name.
    Justify,
    /// Color behind the content, as the number `0xRRGGBB`.
    Color,
    /// Radius of the corners.
    Radius,
}

/// Events a widget can answer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trigger {
    /// `on click`
    Click,
    /// `on change`. Its function receives the new value after its arguments.
    Change,
}

impl Trigger {
    /// How many values the event itself gives to its function.
    #[must_use]
    pub fn values(self) -> u32 {
        match self {
            Self::Click => 0,
            Self::Change => 1,
        }
    }
}

/// A compiled function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)] // They are independent facts, not a state machine.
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
    /// Whether it can wait. Only a task can call it.
    pub is_async: bool,
    /// Index into [`Program::files`].
    pub file: u32,
    /// Registers a frame needs; parameters come first.
    pub registers: u32,
    /// Instructions.
    pub code: Vec<Instr>,
    /// Source line of each instruction.
    pub lines: Vec<u32>,
}

/// A `type`, a `ref type` or a component.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Class {
    /// Name, for reports.
    pub name: String,
    /// File that declares it, as an index into [`Program::files`].
    pub file: u32,
    /// Only its own file may create objects of a type with private fields.
    pub private_fields: bool,
    /// Which fields are `pub`, in order. Only the methods of the type may use the others.
    pub fields: Vec<bool>,
    /// Function that runs when an object is released; it receives `self` in register 0.
    pub drop: Option<u32>,
}

/// A component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    /// Takes the props and returns the component with its first state.
    pub create: u32,
    /// Takes the component and describes its widgets.
    pub view: u32,
    /// Number of props, which are the first fields of the object.
    pub props: u32,
    /// Number of events.
    pub events: u32,
    /// File that declares it, as an index into [`Program::files`].
    pub file: u32,
    /// Declared with `pub`.
    pub public: bool,
}

/// A value known before the program runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Constant {
    /// `none`
    Unit,
    /// `Int`
    Int(i64),
    /// `Float`
    Float(f64),
    /// `Bool`
    Bool(bool),
    /// `Text`
    Text(String),
    /// An `enum` case.
    Case(u32),
}

impl From<&Constant> for Value {
    fn from(constant: &Constant) -> Self {
        match constant {
            Constant::Unit => Self::Unit,
            Constant::Int(i) => Self::Int(*i),
            Constant::Float(f) => Self::Float(*f),
            Constant::Bool(b) => Self::Bool(*b),
            Constant::Text(t) => Self::Text(t.as_str().into()),
            Constant::Case(c) => Self::Case(*c),
        }
    }
}

/// A compiled program.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Program {
    /// Functions; index 0 holds the top-level statements.
    pub functions: Vec<Function>,
    /// Constants.
    pub constants: Vec<Constant>,
    /// Source files, the entry one first.
    pub files: Vec<String>,
    /// Every `type`, `ref type` and component.
    pub classes: Vec<Class>,
    /// Case names of each enum.
    pub enums: Vec<Vec<String>>,
    /// Every component.
    pub components: Vec<Component>,
    /// The component that is the app, if there is one. It has no props.
    pub app: Option<u32>,
}

impl Program {
    /// The component that is the app.
    #[must_use]
    pub fn app(&self) -> Option<Component> {
        self.components.get(self.app? as usize).copied()
    }
}
