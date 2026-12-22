// SPDX-License-Identifier: Zlib

//! The interpreter loop.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::io::Write;
use std::rc::{Rc, Weak};

use crate::value::Dead;
use crate::verify::verify;
use crate::{
    BinOp, Function, Instr, Items, Native, Object, OnError, Program, Reg, Shape, Step, Value,
};
use crate::{Dict, Key, Property, Trigger, Widget};

/// Deepest chain of calls before the program stops.
pub const MAX_CALL_DEPTH: usize = 10_000;

/// Deepest nesting of widgets. Layout and drawing are recursive: it must fit in 8 MB of stack.
const MAX_WIDGET_DEPTH: usize = 128;

/// Why a program stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    /// Stable code such as `R0001`.
    pub code: &'static str,
    /// Source file, as an index into `Program::files`.
    pub file: u32,
    /// Source line.
    pub line: u32,
    /// What happened.
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // An exported app does not carry the lines.
        match self.line {
            0 => write!(f, "error[{}]: {}", self.code, self.message),
            line => write!(f, "error[{}] line {line}: {}", self.code, self.message),
        }
    }
}

impl std::error::Error for RuntimeError {}

/// Objects of one `ref type` that were never freed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leak {
    /// Name of the type.
    pub class: String,
    /// How many objects.
    pub count: usize,
    /// File that created the first of them, as an index into `Program::files`.
    pub file: u32,
    /// Line that created it.
    pub line: u32,
}

/// What a program that finished left behind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Objects still alive at the end: they hold each other. One entry per type.
    pub leaks: Vec<Leak>,
}

/// Every object created, without keeping it alive, so the survivors can be found.
#[derive(Default)]
struct Objects {
    created: Vec<(Weak<Object>, (u32, u32))>,
    /// Size at which dead entries are thrown away.
    limit: usize,
}

impl Objects {
    fn add(&mut self, object: &Rc<Object>, at: (u32, u32)) {
        if self.created.len() >= self.limit {
            self.created.retain(|(o, _)| o.strong_count() > 0);
            self.limit = (self.created.len() * 2).max(64);
        }
        self.created.push((Rc::downgrade(object), at));
    }

    /// Reports the survivors and breaks their cycles, so the host gets the memory back.
    fn collect(&mut self, program: &Program, dead: &Dead) -> Report {
        let alive: Vec<(Rc<Object>, (u32, u32))> = self
            .created
            .drain(..)
            .filter_map(|(o, at)| Some((o.upgrade()?, at)))
            .collect();
        let mut report = Report::default();
        for (class, info) in program.classes.iter().enumerate() {
            let mut of_class = alive.iter().filter(|(o, _)| o.class as usize == class);
            if let Some(&(_, (file, line))) = of_class.next() {
                report.leaks.push(Leak {
                    class: info.name.clone(),
                    count: 1 + of_class.count(),
                    file,
                    line,
                });
            }
        }
        for (object, _) in &alive {
            if let Ok(mut fields) = object.fields.try_borrow_mut() {
                let taken = std::mem::take(&mut *fields);
                drop(fields);
                drop(taken);
            }
        }
        drop(alive);
        // Breaking the cycles queues `drop` blocks, which must not run now.
        loop {
            let queued = std::mem::take(&mut *dead.borrow_mut());
            if queued.is_empty() {
                return report;
            }
        }
    }
}

type Failure = (&'static str, String);

const BAD: &str = "R0100";

fn bad() -> Failure {
    (BAD, "invalid bytecode".to_owned())
}

struct Frame {
    func: usize,
    pc: usize,
    regs: Vec<Value>,
    /// Register of the caller that receives the result.
    dst: Reg,
    /// Where the caller continues if this function fails.
    on_error: Option<OnError>,
    /// Caller register that receives `self` back.
    keep_self: Option<Reg>,
    /// Set for `drop` and views, whose result nobody waits for.
    discard: bool,
    /// Set while a component inside another is created.
    mount: Option<Mount>,
}

/// A component being created inside a view.
struct Mount {
    place: Place,
    view: u32,
    listeners: Vec<(u32, Handler)>,
}

impl Frame {
    fn get(&self, r: Reg) -> Result<&Value, Failure> {
        self.regs.get(r as usize).ok_or_else(bad)
    }

    fn set(&mut self, r: Reg, v: Value) -> Result<(), Failure> {
        *self.regs.get_mut(r as usize).ok_or_else(bad)? = v;
        Ok(())
    }

    fn take(&mut self, r: Reg) -> Result<Value, Failure> {
        self.regs
            .get_mut(r as usize)
            .map(std::mem::take)
            .ok_or_else(bad)
    }

    fn range(&self, start: Reg, count: u32) -> Result<&[Value], Failure> {
        let start = start as usize;
        self.regs.get(start..start + count as usize).ok_or_else(bad)
    }
}

/// What happens when a widget gets an event: a function and the values it was given when the
/// view was built.
#[derive(Debug, Clone)]
pub struct Handler {
    func: u32,
    args: Vec<Value>,
}

/// A widget described by a view.
#[derive(Debug, Clone)]
pub struct Node {
    /// Which widget.
    pub widget: Widget,
    /// Its properties, in the order they were written.
    pub properties: Vec<(Property, Value)>,
    /// What it does on each event.
    pub handlers: Vec<(Trigger, Handler)>,
    /// Widgets inside.
    pub children: Vec<Node>,
}

/// The widgets described so far.
#[derive(Default)]
struct Tree {
    open: Vec<Node>,
    done: Vec<Node>,
    /// How many times each instruction has placed a component.
    placed: HashMap<(usize, usize, usize), usize>,
    /// The components of this view.
    children: HashMap<Place, Rc<Object>>,
    listeners: Listeners,
}

/// What to do on the events of each component of a view, by its address. The components are
/// alive while this is in use.
type Listeners = HashMap<usize, Vec<(u32, Handler)>>;

/// Which component inside a view: the address of its parent, which is alive while the place is
/// in use, the function and instruction that place it, and how many came before from there.
type Place = (usize, usize, usize, usize);

/// Something a task needs from the host, which answers with [`Session::resume`].
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// The task that waits.
    pub task: u64,
    /// What to do.
    pub call: Native,
    /// With what.
    pub args: Vec<Value>,
}

/// What a task waits for.
struct Wait {
    call: Native,
    args: Vec<Value>,
    dst: Reg,
    on_error: Option<OnError>,
}

/// A task that waits for the host.
struct Waiting {
    id: u64,
    task: Task,
    dst: Reg,
    on_error: Option<OnError>,
}

/// Code started with `spawn`.
struct Task {
    frames: Vec<Frame>,
    /// The first value it was given, which is the component it belongs to, if it does.
    owner: Option<Weak<Object>>,
}

/// What a call leaves for the host.
#[derive(Default)]
struct Host {
    constants: Vec<Value>,
    /// Set while a view is being built.
    tree: Option<Tree>,
    /// The components inside others, as of the last view.
    children: HashMap<Place, Rc<Object>>,
    /// What they answer to.
    listeners: Listeners,
    /// What the outermost function returned.
    result: Value,
    /// Tasks that have not run yet.
    started: VecDeque<Task>,
    /// Set when the code that is running must stop and wait.
    wait: Option<Wait>,
}

impl Tree {
    fn place(&mut self, place: Place, child: &Rc<Object>, listeners: Vec<(u32, Handler)>) {
        if !listeners.is_empty() {
            self.listeners.insert(Rc::as_ptr(child).addr(), listeners);
        }
        self.children.insert(place, Rc::clone(child));
    }
}

impl Host {
    /// The widget being described.
    fn node(&mut self) -> Result<&mut Node, Failure> {
        let tree = self.tree.as_mut().ok_or_else(bad)?;
        tree.open.last_mut().ok_or_else(bad)
    }
}

/// A program that stays loaded, so the host can ask for its widgets and send it events.
///
/// After an error the state may be half changed: the host should stop the program.
pub struct Session<'o> {
    program: Program,
    dead: Dead,
    objects: Objects,
    host: Host,
    out: Box<dyn Write + 'o>,
    app: Value,
    waiting: Vec<Waiting>,
    requests: Vec<Request>,
    next_task: u64,
}

impl<'o> Session<'o> {
    /// Checks the program, runs its top-level statements and creates its component, if it has
    /// one.
    ///
    /// # Errors
    ///
    /// See [`run`].
    pub fn start(program: Program, out: Box<dyn Write + 'o>) -> Result<Self, RuntimeError> {
        verify(&program).map_err(|e| RuntimeError {
            code: BAD,
            file: 0,
            line: 0,
            message: format!("invalid bytecode: {e}"),
        })?;
        let host = Host {
            constants: program.constants.iter().map(Value::from).collect(),
            ..Host::default()
        };
        let component = program.app();
        let mut session = Self {
            program,
            dead: Rc::default(),
            objects: Objects::default(),
            host,
            out,
            app: Value::Unit,
            waiting: Vec::new(),
            requests: Vec::new(),
            next_task: 0,
        };
        session.call(0, Vec::new())?;
        if let Some(component) = component {
            session.app = session.call(component.create, Vec::new())?;
        }
        session.run_started()?;
        Ok(session)
    }

    fn call(&mut self, func: u32, args: Vec<Value>) -> Result<Value, RuntimeError> {
        let index = func as usize;
        let function = self.program.functions.get(index).ok_or_else(invalid)?;
        let mut frame = new_frame(function, index, 0);
        for (slot, value) in frame.regs.iter_mut().zip(args) {
            *slot = value;
        }
        match self.run(&mut vec![frame])? {
            None => Ok(std::mem::take(&mut self.host.result)),
            // The verifier only lets tasks wait.
            Some(_) => Err(invalid()),
        }
    }

    /// Runs until the frames end or have to wait.
    fn run(&mut self, frames: &mut Vec<Frame>) -> Result<Option<Wait>, RuntimeError> {
        let result = execute(
            &self.program,
            frames,
            &self.dead,
            &mut self.objects,
            &mut self.host,
            &mut *self.out,
        );
        if result.is_err() {
            // A program stopped by an error runs no more `drop` blocks.
            frames.clear();
            self.forget_tasks();
            self.host.tree = None;
            self.dead.borrow_mut().clear();
        }
        result
    }

    fn forget_tasks(&mut self) {
        self.waiting.clear();
        self.requests.clear();
        self.host.started.clear();
    }

    /// Runs the tasks that were started, oldest first, until each one ends or waits.
    fn run_started(&mut self) -> Result<(), RuntimeError> {
        while let Some(task) = self.host.started.pop_front() {
            self.advance(task)?;
        }
        Ok(())
    }

    fn advance(&mut self, mut task: Task) -> Result<(), RuntimeError> {
        if let Some(wait) = self.run(&mut task.frames)? {
            let id = self.next_task;
            self.next_task += 1;
            self.requests.push(Request {
                task: id,
                call: wait.call,
                args: wait.args,
            });
            self.waiting.push(Waiting {
                id,
                task,
                dst: wait.dst,
                on_error: wait.on_error,
            });
        }
        Ok(())
    }

    /// Whether [`Session::take_requests`] has something to give.
    #[must_use]
    pub fn has_requests(&self) -> bool {
        !self.requests.is_empty()
    }

    /// What the tasks need from the host since the last time it was asked. The host answers
    /// each one with [`Session::resume`].
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// Gives a task what it waits for, or why it failed, and lets it run. A task that was
    /// cancelled is ignored.
    ///
    /// # Errors
    ///
    /// See [`run`].
    pub fn resume(&mut self, task: u64, answer: Result<Value, String>) -> Result<(), RuntimeError> {
        let Some(at) = self.waiting.iter().position(|w| w.id == task) else {
            return Ok(());
        };
        let mut waiting = self.waiting.remove(at);
        let frame = waiting.task.frames.last_mut().ok_or_else(invalid)?;
        let (reg, value) = match (answer, waiting.on_error) {
            (Ok(value), _) => (waiting.dst, value),
            (Err(why), Some(handler)) => {
                frame.pc = handler.to;
                (handler.reg, Value::Text(why.as_str().into()))
            }
            (Err(_), None) => return Err(invalid()),
        };
        frame.set(reg, value).map_err(|_| invalid())?;
        self.advance(waiting.task)?;
        self.run_started()
    }

    /// Runs the `drop` blocks of what the host has released, such as old widgets, and writes
    /// out what the program printed.
    ///
    /// # Errors
    ///
    /// See [`run`].
    pub fn settle(&mut self) -> Result<(), RuntimeError> {
        execute(
            &self.program,
            &mut Vec::new(),
            &self.dead,
            &mut self.objects,
            &mut self.host,
            &mut *self.out,
        )?;
        self.out.flush().map_err(|e| RuntimeError {
            code: "R0005",
            file: 0,
            line: 0,
            message: format!("cannot write the output: {e}"),
        })
    }

    /// Describes the widgets for the current state. A program without a component has none.
    ///
    /// # Errors
    ///
    /// See [`run`].
    pub fn view(&mut self) -> Result<Vec<Node>, RuntimeError> {
        let Some(component) = self.program.app() else {
            return Ok(Vec::new());
        };
        self.host.tree = Some(Tree::default());
        self.call(component.view, vec![self.app.clone()])?;
        let tree = self.host.tree.take().unwrap_or_default();
        // Those that are no longer shown are released here.
        let old = std::mem::replace(&mut self.host.children, tree.children);
        self.host.listeners = tree.listeners;
        self.cancel(&old);
        Ok(tree.done)
    }

    /// Cancels the tasks of the components that are no longer in the view.
    fn cancel(&mut self, old: &HashMap<Place, Rc<Object>>) {
        if self.waiting.is_empty() {
            return;
        }
        let shown: HashSet<_> = self.host.children.values().map(Rc::as_ptr).collect();
        let gone: HashSet<_> = old
            .values()
            .map(Rc::as_ptr)
            .filter(|c| !shown.contains(c))
            .collect();
        self.waiting.retain(|w| {
            let owner = w.task.owner.as_ref();
            !owner.is_some_and(|o| gone.contains(&o.as_ptr()))
        });
        let alive: HashSet<u64> = self.waiting.iter().map(|w| w.id).collect();
        self.requests.retain(|r| alive.contains(&r.task));
    }

    /// Runs what a widget does on an event. `value` is what the event gives, if it gives
    /// something.
    ///
    /// # Errors
    ///
    /// See [`run`].
    pub fn fire(&mut self, handler: &Handler, value: Option<Value>) -> Result<(), RuntimeError> {
        let args = handler.args.iter().cloned().chain(value).collect();
        self.call(handler.func, args)?;
        self.run_started()
    }

    /// Releases the component and reports the objects that were never freed. Widgets and
    /// handlers must be dropped before.
    ///
    /// # Errors
    ///
    /// See [`run`].
    pub fn finish(mut self) -> Result<Report, RuntimeError> {
        self.forget_tasks();
        self.app = Value::Unit;
        self.host.children.clear();
        self.host.listeners.clear();
        self.settle()?;
        Ok(self.objects.collect(&self.program, &self.dead))
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.forget_tasks();
        // Objects that hold each other would never be freed otherwise.
        self.app = Value::Unit;
        self.host.children.clear();
        self.host.listeners.clear();
        self.objects.collect(&self.program, &self.dead);
    }
}

/// Runs the top-level function of `program`, writing `print` lines to `out`. The report lists
/// objects that were never freed.
///
/// # Errors
///
/// Returns a [`RuntimeError`] for an arithmetic failure, an index out of range, too deep
/// recursion, a failed write, a task that waits for a window or malformed bytecode.
pub fn run(program: &Program, out: &mut dyn Write) -> Result<Report, RuntimeError> {
    let session = Session::start(program.clone(), Box::new(out))?;
    if let Some(waiting) = session.waiting.first() {
        // The last frame is the function that stands for the host: its caller says more.
        let frames = &waiting.task.frames;
        let frame = frames.iter().rev().nth(1).or(frames.last());
        let (file, line) = frame.map_or((0, 0), |f| {
            location(program, f.func, f.pc.saturating_sub(1))
        });
        return Err(RuntimeError {
            code: "R0008",
            file,
            line,
            message: "only an app with a window can wait for this".to_owned(),
        });
    }
    session.finish()
}

fn execute(
    program: &Program,
    frames: &mut Vec<Frame>,
    dead: &Dead,
    objects: &mut Objects,
    host: &mut Host,
    out: &mut dyn Write,
) -> Result<Option<Wait>, RuntimeError> {
    loop {
        // Run `drop` for what the last instruction released, first released first.
        let released = std::mem::take(&mut *dead.borrow_mut());
        for (class, fields) in released.into_iter().rev() {
            push_drop(program, frames, class, fields).map_err(|(code, message)| RuntimeError {
                code,
                file: 0,
                line: 0,
                message,
            })?;
        }
        let Some(frame) = frames.last() else {
            return Ok(None);
        };
        let (file, line) = location(program, frame.func, frame.pc);
        step(program, frames, dead, objects, host, out).map_err(|(code, message)| {
            RuntimeError {
                code,
                file,
                line,
                message,
            }
        })?;
        if host.wait.is_some() {
            return Ok(host.wait.take());
        }
    }
}

fn invalid() -> RuntimeError {
    RuntimeError {
        code: BAD,
        file: 0,
        line: 0,
        message: "invalid bytecode".to_owned(),
    }
}

/// File and line of an instruction.
fn location(program: &Program, func: usize, pc: usize) -> (u32, u32) {
    program
        .functions
        .get(func)
        .map_or((0, 0), |f| (f.file, f.lines.get(pc).copied().unwrap_or(0)))
}

fn push_drop(
    program: &Program,
    frames: &mut Vec<Frame>,
    class: u32,
    fields: Vec<Value>,
) -> Result<(), Failure> {
    let index = program
        .classes
        .get(class as usize)
        .and_then(|c| c.drop)
        .ok_or_else(bad)? as usize;
    let function = program.functions.get(index).ok_or_else(bad)?;
    let mut frame = new_frame(function, index, 0);
    frame.discard = true;
    let object = Object {
        class,
        fields: RefCell::new(fields),
        dead: None,
    };
    frame.set(0, Value::Object(Rc::new(object)))?;
    frames.push(frame);
    Ok(())
}

/// Describes a component inside the view being built.
fn push_view(
    program: &Program,
    frames: &mut Vec<Frame>,
    view: u32,
    component: Rc<Object>,
) -> Result<(), Failure> {
    let index = view as usize;
    let function = program.functions.get(index).ok_or_else(bad)?;
    let mut frame = new_frame(function, index, 0);
    frame.discard = true;
    frame.set(0, Value::Object(component))?;
    frames.push(frame);
    Ok(())
}

fn new_frame(f: &Function, index: usize, dst: Reg) -> Frame {
    Frame {
        func: index,
        pc: 0,
        regs: vec![Value::Unit; f.registers as usize],
        dst,
        on_error: None,
        keep_self: None,
        discard: false,
        mount: None,
    }
}

// One `match` arm per construct reads better than many small functions.
#[allow(clippy::too_many_lines)]
fn step(
    program: &Program,
    frames: &mut Vec<Frame>,
    dead: &Dead,
    objects: &mut Objects,
    host: &mut Host,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let depth = frames.len();
    let frame = frames.last_mut().ok_or_else(bad)?;
    let function = program.functions.get(frame.func).ok_or_else(bad)?;
    let instr = function.code.get(frame.pc).ok_or_else(bad)?;
    frame.pc += 1;
    match instr {
        Instr::Const { dst, k } => {
            let v = host.constants.get(*k as usize).ok_or_else(bad)?.clone();
            frame.set(*dst, v)?;
        }
        Instr::Move { dst, src } => {
            let v = frame.get(*src)?.clone();
            frame.set(*dst, v)?;
        }
        Instr::Clear { start, count } => {
            for r in *start..start.saturating_add(*count) {
                frame.set(r, Value::Unit)?;
            }
        }
        Instr::Bin { op, dst, a, b } => {
            let v = binary(*op, frame.get(*a)?, frame.get(*b)?)?;
            frame.set(*dst, v)?;
        }
        Instr::Neg { dst, src } => {
            let v = match frame.get(*src)? {
                Value::Int(i) => Value::Int(i.checked_neg().ok_or_else(overflow)?),
                Value::Float(f) => Value::Float(-f),
                _ => return Err(bad()),
            };
            frame.set(*dst, v)?;
        }
        Instr::Not { dst, src } => {
            let Value::Bool(b) = frame.get(*src)? else {
                return Err(bad());
            };
            let v = Value::Bool(!b);
            frame.set(*dst, v)?;
        }
        Instr::Jump { to } => frame.pc = *to,
        Instr::JumpIfFalse { cond, to } => {
            if *frame.get(*cond)? == Value::Bool(false) {
                frame.pc = *to;
            }
        }
        Instr::JumpIfTrue { cond, to } => {
            if *frame.get(*cond)? == Value::Bool(true) {
                frame.pc = *to;
            }
        }
        Instr::Call {
            func,
            dst,
            args,
            argc,
            on_error,
            keep_self,
        } => {
            if depth >= MAX_CALL_DEPTH {
                return Err(("R0004", "too many nested calls".to_owned()));
            }
            let index = *func as usize;
            let callee = program.functions.get(index).ok_or_else(bad)?;
            let mut next = new_frame(callee, index, *dst);
            for i in 0..*argc {
                let v = frame.take(args.saturating_add(i))?;
                next.set(i, v)?;
            }
            next.on_error = *on_error;
            next.keep_self = keep_self.then_some(*args);
            frames.push(next);
        }
        Instr::Return { src } => {
            let keep_self = frame.keep_self;
            let value = match src {
                // `self` may be the result and also has to go back to the caller.
                Some(r) if keep_self.is_some() => frame.get(*r)?.clone(),
                Some(r) => frame.take(*r)?,
                None => Value::Unit,
            };
            let this = match keep_self {
                Some(_) => Some(frame.take(0)?),
                None => None,
            };
            let (dst, discard) = (frame.dst, frame.discard);
            let mount = frame.mount.take();
            frames.pop();
            if let Some(mount) = mount {
                let Value::Object(child) = value else {
                    return Err(bad());
                };
                let tree = host.tree.as_mut().ok_or_else(bad)?;
                tree.place(mount.place, &child, mount.listeners);
                return push_view(program, frames, mount.view, child);
            }
            match frames.last_mut() {
                _ if discard => {}
                Some(caller) => {
                    if let (Some(r), Some(this)) = (keep_self, this) {
                        caller.set(r, this)?;
                    }
                    caller.set(dst, value)?;
                }
                None => host.result = value,
            }
        }
        Instr::New {
            dst,
            start,
            count,
            class,
        } => {
            let has_drop = program
                .classes
                .get(*class as usize)
                .ok_or_else(bad)?
                .drop
                .is_some();
            let object = Object {
                class: *class,
                fields: RefCell::new(frame.range(*start, *count)?.to_vec()),
                dead: has_drop.then(|| dead.clone()),
            };
            let object = Rc::new(object);
            objects.add(&object, location(program, frame.func, frame.pc - 1));
            frame.set(*dst, Value::Object(object))?;
        }
        Instr::Downgrade { dst, src } => {
            let v = match frame.get(*src)? {
                Value::Object(rc) => Value::Weak(Rc::downgrade(rc)),
                Value::Unit => Value::Unit,
                _ => return Err(bad()),
            };
            frame.set(*dst, v)?;
        }
        Instr::Fail { src } => {
            let value = frame.take(*src)?;
            let handler = frame.on_error.ok_or_else(bad)?;
            frames.pop();
            let caller = frames.last_mut().ok_or_else(bad)?;
            caller.set(handler.reg, value)?;
            caller.pc = handler.to;
        }
        Instr::Abort { message } => {
            let text = match message.map(|r| frame.get(r)).transpose()? {
                Some(Value::Text(t)) => format!("unhandled error: {t}"),
                _ => "unhandled error".to_owned(),
            };
            return Err(("R0006", text));
        }
        Instr::JumpIfNone { cond, to } => {
            if *frame.get(*cond)? == Value::Unit {
                frame.pc = *to;
            }
        }
        Instr::Pack {
            dst,
            start,
            count,
            shape,
        } => {
            let items = Rc::new(Items(frame.range(*start, *count)?.to_vec()));
            let v = match shape {
                Shape::List => Value::List(items),
                Shape::Choice => Value::Record(None, items),
                Shape::Type(class) => Value::Record(Some(*class), items),
            };
            frame.set(*dst, v)?;
        }
        Instr::Concat {
            dst,
            start,
            count,
            enums,
        } => {
            let mut text = String::new();
            for (i, v) in frame.range(*start, *count)?.iter().enumerate() {
                show(program, v, enums.get(i).copied().flatten(), &mut text)?;
            }
            frame.set(*dst, Value::Text(text.into()))?;
        }
        Instr::Get { dst, obj, step } => {
            let at = locate(frame, frame.get(*obj)?, *step)?;
            let v = child(frame.get(*obj)?, &at)?;
            frame.set(*dst, v)?;
        }
        Instr::Len { dst, list } => {
            let len = match frame.get(*list)? {
                Value::List(items) => items.0.len(),
                Value::Map(map) => map.len(),
                _ => return Err(bad()),
            };
            let len = i64::try_from(len).map_err(|_| overflow())?;
            frame.set(*dst, Value::Int(len))?;
        }
        Instr::NewMap { dst, start, count } => {
            let mut map = Dict::default();
            for [key, value] in frame.range(*start, count.saturating_mul(2))?.as_chunks().0 {
                let key = Key::of(key).ok_or_else(bad)?;
                *map.slot(&key) = value.clone();
            }
            frame.set(*dst, Value::Map(Rc::new(map)))?;
        }
        Instr::Keys { dst, map } => {
            let Value::Map(map) = frame.get(*map)? else {
                return Err(bad());
            };
            let keys = Value::List(Rc::new(Items(map.keys().collect())));
            frame.set(*dst, keys)?;
        }
        Instr::Remove { root, path, key } => {
            let key = Key::of(frame.get(*key)?).ok_or_else(bad)?;
            drop(modify(frame, *root, path, |slot| {
                let Value::Map(rc) = slot else {
                    return Err(bad());
                };
                Ok(Rc::make_mut(rc).remove(&key).unwrap_or_default())
            })?);
        }
        Instr::AtEnd { dst, list, index } => {
            let (Value::List(items), Value::Int(i)) = (frame.get(*list)?, frame.get(*index)?)
            else {
                return Err(bad());
            };
            let done = usize::try_from(*i).map_or(true, |i| i >= items.0.len());
            frame.set(*dst, Value::Bool(done))?;
        }
        Instr::Set { root, path, src } => {
            let new = frame.get(*src)?.clone();
            // The old value is released here, once nothing is borrowed.
            drop(modify(frame, *root, path, |slot| {
                Ok(std::mem::replace(slot, new))
            })?);
        }
        Instr::Push { root, path, src } => {
            let new = frame.get(*src)?.clone();
            modify(frame, *root, path, |slot| {
                let Value::List(rc) = slot else {
                    return Err(bad());
                };
                Rc::make_mut(rc).0.push(new);
                Ok(Value::Unit)
            })?;
        }
        Instr::Open { widget } => {
            let tree = host.tree.as_mut().ok_or_else(bad)?;
            if tree.open.len() >= MAX_WIDGET_DEPTH {
                return Err(("R0007", "too many widgets inside each other".to_owned()));
            }
            tree.open.push(Node {
                widget: *widget,
                properties: Vec::new(),
                handlers: Vec::new(),
                children: Vec::new(),
            });
        }
        Instr::Property { property, src } => {
            let value = frame.get(*src)?.clone();
            host.node()?.properties.push((*property, value));
        }
        Instr::Handler {
            event,
            func,
            args,
            argc,
        } => {
            let handler = Handler {
                func: *func,
                args: frame.range(*args, *argc)?.to_vec(),
            };
            host.node()?.handlers.push((*event, handler));
        }
        Instr::Close => {
            let tree = host.tree.as_mut().ok_or_else(bad)?;
            let node = tree.open.pop().ok_or_else(bad)?;
            match tree.open.last_mut() {
                Some(parent) => parent.children.push(node),
                None => tree.done.push(node),
            }
        }
        Instr::Child {
            component,
            args,
            count,
            listeners,
        } => {
            // A component that always shows itself would never end.
            if depth >= MAX_WIDGET_DEPTH {
                return Err(("R0007", "too many components inside each other".to_owned()));
            }
            let component = program
                .components
                .get(*component as usize)
                .ok_or_else(bad)?;
            let Value::Object(parent) = frame.get(0)? else {
                return Err(bad());
            };
            let tree = host.tree.as_mut().ok_or_else(bad)?;
            let site = (Rc::as_ptr(parent).addr(), frame.func, frame.pc);
            let times = tree.placed.entry(site).or_default();
            let place = (site.0, site.1, site.2, *times);
            *times += 1;
            let mut props = frame.range(*args, *count)?.to_vec();
            let mut answers = Vec::with_capacity(listeners.len());
            for l in listeners {
                let args = frame.range(l.args, l.argc)?.to_vec();
                answers.push((l.event, Handler { func: l.func, args }));
            }
            if let Some(child) = host.children.get(&place) {
                let child = Rc::clone(child);
                {
                    let mut fields = child.fields.try_borrow_mut().map_err(|_| bad())?;
                    let slots = fields.get_mut(..props.len()).ok_or_else(bad)?;
                    slots.swap_with_slice(&mut props);
                }
                // The old props are released once nothing is borrowed.
                drop(props);
                tree.place(place, &child, answers);
                push_view(program, frames, component.view, child)?;
            } else {
                let index = component.create as usize;
                let create = program.functions.get(index).ok_or_else(bad)?;
                let mut next = new_frame(create, index, 0);
                for (slot, value) in next.regs.iter_mut().zip(props) {
                    *slot = value;
                }
                next.mount = Some(Mount {
                    place,
                    view: component.view,
                    listeners: answers,
                });
                frames.push(next);
            }
        }
        Instr::Emit { event } => {
            let Value::Object(this) = frame.get(0)? else {
                return Err(bad());
            };
            // A view only describes: it cannot send events.
            if host.tree.is_some() {
                return Err(bad());
            }
            let answers = host.listeners.get(&Rc::as_ptr(this).addr());
            let answer = answers.and_then(|all| all.iter().find(|(e, _)| e == event));
            if let Some((_, handler)) = answer {
                if depth >= MAX_CALL_DEPTH {
                    return Err(("R0004", "too many nested calls".to_owned()));
                }
                let index = handler.func as usize;
                let function = program.functions.get(index).ok_or_else(bad)?;
                let mut next = new_frame(function, index, 0);
                for (slot, value) in next.regs.iter_mut().zip(&handler.args) {
                    slot.clone_from(value);
                }
                next.discard = true;
                frames.push(next);
            }
        }
        Instr::Spawn { func, args, argc } => {
            // A view only describes: it cannot start anything.
            if host.tree.is_some() {
                return Err(bad());
            }
            let index = *func as usize;
            let function = program.functions.get(index).ok_or_else(bad)?;
            let mut next = new_frame(function, index, 0);
            next.discard = true;
            let args = frame.range(*args, *argc)?;
            for (slot, value) in next.regs.iter_mut().zip(args) {
                slot.clone_from(value);
            }
            let owner = match args.first() {
                Some(Value::Object(owner)) => Some(Rc::downgrade(owner)),
                _ => None,
            };
            host.started.push_back(Task {
                frames: vec![next],
                owner,
            });
        }
        Instr::Native {
            call,
            dst,
            args,
            on_error,
        } => {
            host.wait = Some(Wait {
                call: *call,
                args: frame.range(*args, call.params())?.to_vec(),
                dst: *dst,
                on_error: *on_error,
            });
        }
        Instr::Print { src, enum_id } => {
            let mut text = String::new();
            show(program, frame.get(*src)?, *enum_id, &mut text)?;
            writeln!(out, "{text}")
                .map_err(|e| ("R0005", format!("cannot write the output: {e}")))?;
        }
    }
    Ok(())
}

fn position(frame: &Frame, index: Reg, len: usize) -> Result<usize, Failure> {
    let Value::Int(i) = frame.get(index)? else {
        return Err(bad());
    };
    usize::try_from(*i)
        .ok()
        .filter(|i| *i < len)
        .ok_or_else(|| {
            (
                "R0003",
                format!("index {i} is out of range for a list of {len}"),
            )
        })
}

/// Where a step leads inside a value.
enum At {
    Position(usize),
    Key(Key),
}

/// What `step` means inside `value`.
fn locate(frame: &Frame, value: &Value, step: Step) -> Result<At, Failure> {
    match (value, step) {
        (Value::List(items), Step::Index(r)) => position(frame, r, items.0.len()).map(At::Position),
        (Value::Map(_), Step::Index(r)) => Key::of(frame.get(r)?).map(At::Key).ok_or_else(bad),
        (Value::Record(None, _), Step::Data(i)) => Ok(At::Position(i as usize)),
        // The verifier decided with the type that the step names, so it has to be this one.
        (Value::Record(Some(of), _), Step::Field { class, index }) if *of == class => {
            Ok(At::Position(index as usize))
        }
        (Value::Object(object), Step::Field { class, index }) if object.class == class => {
            Ok(At::Position(index as usize))
        }
        _ => Err(bad()),
    }
}

/// A copy of what is at `at`; `none` for a missing key. A `weak` reference reads as the
/// object, or `none`.
fn child(value: &Value, at: &At) -> Result<Value, Failure> {
    let found = match (value, at) {
        (Value::List(items) | Value::Record(_, items), At::Position(at)) => {
            items.0.get(*at).cloned()
        }
        (Value::Object(object), At::Position(at)) => object
            .fields
            .try_borrow()
            .map_err(|_| bad())?
            .get(*at)
            .cloned(),
        (Value::Map(map), At::Key(key)) => Some(map.get(key).cloned().unwrap_or_default()),
        _ => None,
    };
    Ok(match found.ok_or_else(bad)? {
        Value::Weak(weak) => weak.upgrade().map_or(Value::Unit, Value::Object),
        other => other,
    })
}

/// The slot at the end of `path`, copying shared data on the way. A missing key is added.
fn descend<'v>(mut slot: &'v mut Value, path: &[At]) -> Result<&'v mut Value, Failure> {
    for at in path {
        slot = match (slot, at) {
            (Value::List(rc) | Value::Record(_, rc), At::Position(at)) => {
                Rc::make_mut(rc).0.get_mut(*at).ok_or_else(bad)?
            }
            (Value::Map(rc), At::Key(key)) => Rc::make_mut(rc).slot(key),
            _ => return Err(bad()),
        };
    }
    Ok(slot)
}

/// Walks `path` from a register and applies `change` at the end. Lists and records on the way
/// are copied if shared; an object is changed in place, for everyone who holds it.
fn modify(
    frame: &mut Frame,
    root: Reg,
    path: &[Step],
    change: impl FnOnce(&mut Value) -> Result<Value, Failure>,
) -> Result<Value, Failure> {
    // Look first: indexes live in registers, and the last object on the way owns the change.
    let mut positions = Vec::with_capacity(path.len());
    let mut object = None;
    let mut cursor = frame.get(root)?.clone();
    for (i, step) in path.iter().enumerate() {
        if let Value::Object(o) = &cursor {
            object = Some((Rc::clone(o), i));
        }
        let at = locate(frame, &cursor, *step)?;
        if i + 1 < path.len() {
            cursor = child(&cursor, &at)?;
        }
        positions.push(at);
    }
    drop(cursor);
    if let Some((object, i)) = object {
        let mut fields = object.fields.try_borrow_mut().map_err(|_| bad())?;
        let At::Position(field) = positions[i] else {
            return Err(bad());
        };
        let first = fields.get_mut(field).ok_or_else(bad)?;
        change(descend(first, &positions[i + 1..])?)
    } else {
        let first = frame.regs.get_mut(root as usize).ok_or_else(bad)?;
        change(descend(first, &positions)?)
    }
}

fn show(
    program: &Program,
    value: &Value,
    enum_id: Option<u32>,
    out: &mut String,
) -> Result<(), Failure> {
    use std::fmt::Write as _;
    match value {
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => write!(out, "{f:?}").map_err(|_| bad())?,
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Text(t) => out.push_str(t),
        Value::Case(c) => {
            let names = enum_id.and_then(|e| program.enums.get(e as usize));
            out.push_str(names.and_then(|n| n.get(*c as usize)).ok_or_else(bad)?);
        }
        Value::Unit
        | Value::List(_)
        | Value::Record(..)
        | Value::Map(_)
        | Value::Object(_)
        | Value::Weak(_) => {
            return Err(bad());
        }
    }
    Ok(())
}

fn overflow() -> Failure {
    ("R0001", "the number does not fit in `Int`".to_owned())
}

fn binary(op: BinOp, a: &Value, b: &Value) -> Result<Value, Failure> {
    use BinOp as O;
    use Value as V;
    Ok(match (op, a, b) {
        (O::Eq, a, b) => V::Bool(a == b),
        (O::Ne, a, b) => V::Bool(a != b),
        (O::Add, V::Int(a), V::Int(b)) => V::Int(a.checked_add(*b).ok_or_else(overflow)?),
        (O::Sub, V::Int(a), V::Int(b)) => V::Int(a.checked_sub(*b).ok_or_else(overflow)?),
        (O::Mul, V::Int(a), V::Int(b)) => V::Int(a.checked_mul(*b).ok_or_else(overflow)?),
        (O::Div | O::Rem, V::Int(_), V::Int(0)) => {
            return Err(("R0002", "division by zero".to_owned()));
        }
        (O::Div, V::Int(a), V::Int(b)) => V::Int(a.checked_div(*b).ok_or_else(overflow)?),
        (O::Rem, V::Int(a), V::Int(b)) => V::Int(a.checked_rem(*b).ok_or_else(overflow)?),
        (O::Add, V::Float(a), V::Float(b)) => V::Float(a + b),
        (O::Sub, V::Float(a), V::Float(b)) => V::Float(a - b),
        (O::Mul, V::Float(a), V::Float(b)) => V::Float(a * b),
        (O::Div, V::Float(a), V::Float(b)) => V::Float(a / b),
        (O::Rem, V::Float(a), V::Float(b)) => V::Float(a % b),
        (O::Lt, V::Int(a), V::Int(b)) => V::Bool(a < b),
        (O::Le, V::Int(a), V::Int(b)) => V::Bool(a <= b),
        (O::Gt, V::Int(a), V::Int(b)) => V::Bool(a > b),
        (O::Ge, V::Int(a), V::Int(b)) => V::Bool(a >= b),
        (O::Lt, V::Float(a), V::Float(b)) => V::Bool(a < b),
        (O::Le, V::Float(a), V::Float(b)) => V::Bool(a <= b),
        (O::Gt, V::Float(a), V::Float(b)) => V::Bool(a > b),
        (O::Ge, V::Float(a), V::Float(b)) => V::Bool(a >= b),
        (O::Lt, V::Text(a), V::Text(b)) => V::Bool(a < b),
        (O::Le, V::Text(a), V::Text(b)) => V::Bool(a <= b),
        (O::Gt, V::Text(a), V::Text(b)) => V::Bool(a > b),
        (O::Ge, V::Text(a), V::Text(b)) => V::Bool(a >= b),
        _ => return Err(bad()),
    })
}
