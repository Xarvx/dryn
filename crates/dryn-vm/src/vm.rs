// SPDX-License-Identifier: Zlib

//! The interpreter loop.

use std::fmt;
use std::io::Write;
use std::rc::Rc;

use crate::{BinOp, Function, Instr, Items, OnError, Program, Reg, Step, Value};

/// Deepest chain of calls before the program stops.
pub const MAX_CALL_DEPTH: usize = 10_000;

/// Why a program stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    /// Stable code such as `R0001`.
    pub code: &'static str,
    /// Source line.
    pub line: u32,
    /// What happened.
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error[{}] line {}: {}",
            self.code, self.line, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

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

/// Runs the top-level function of `program`, writing `print` lines to `out`.
///
/// # Errors
///
/// Returns a [`RuntimeError`] for an arithmetic failure, an index out of range, too deep
/// recursion, a failed write or malformed bytecode.
pub fn run(program: &Program, out: &mut dyn Write) -> Result<(), RuntimeError> {
    let main = program.functions.first().ok_or_else(|| RuntimeError {
        code: BAD,
        line: 0,
        message: "invalid bytecode".to_owned(),
    })?;
    let mut frames = vec![new_frame(main, 0, 0)];
    while let Some(frame) = frames.last() {
        let line = program
            .functions
            .get(frame.func)
            .and_then(|f| f.lines.get(frame.pc))
            .copied()
            .unwrap_or(0);
        step(program, &mut frames, out).map_err(|(code, message)| RuntimeError {
            code,
            line,
            message,
        })?;
    }
    Ok(())
}

fn new_frame(f: &Function, index: usize, dst: Reg) -> Frame {
    Frame {
        func: index,
        pc: 0,
        regs: vec![Value::Unit; f.registers as usize],
        dst,
        on_error: None,
    }
}

// One `match` arm per construct reads better than many small functions.
#[allow(clippy::too_many_lines)]
fn step(program: &Program, frames: &mut Vec<Frame>, out: &mut dyn Write) -> Result<(), Failure> {
    let depth = frames.len();
    let frame = frames.last_mut().ok_or_else(bad)?;
    let function = program.functions.get(frame.func).ok_or_else(bad)?;
    let instr = function.code.get(frame.pc).ok_or_else(bad)?;
    frame.pc += 1;
    match instr {
        Instr::Const { dst, k } => {
            let v = program.constants.get(*k as usize).ok_or_else(bad)?.clone();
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
            frames.push(next);
        }
        Instr::Return { src } => {
            let value = match src {
                Some(r) => frame.take(*r)?,
                None => Value::Unit,
            };
            let dst = frame.dst;
            frames.pop();
            if let Some(caller) = frames.last_mut() {
                caller.set(dst, value)?;
            }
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
            record,
        } => {
            let items = Rc::new(Items(frame.range(*start, *count)?.to_vec()));
            let v = if *record {
                Value::Record(items)
            } else {
                Value::List(items)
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
            let v = child(frame, frame.get(*obj)?, *step)?.clone();
            frame.set(*dst, v)?;
        }
        Instr::Len { dst, list } => {
            let Value::List(items) = frame.get(*list)? else {
                return Err(bad());
            };
            let len = i64::try_from(items.0.len()).map_err(|_| overflow())?;
            frame.set(*dst, Value::Int(len))?;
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
            modify(frame, *root, path, |slot| {
                *slot = new;
                Ok(())
            })?;
        }
        Instr::Push { root, path, src } => {
            let new = frame.get(*src)?.clone();
            modify(frame, *root, path, |slot| {
                let Value::List(rc) = slot else {
                    return Err(bad());
                };
                Rc::make_mut(rc).0.push(new);
                Ok(())
            })?;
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

fn child<'v>(frame: &Frame, value: &'v Value, step: Step) -> Result<&'v Value, Failure> {
    match (value, step) {
        (Value::Record(items), Step::Field(i)) => items.0.get(i as usize).ok_or_else(bad),
        (Value::List(items), Step::Index(r)) => {
            let at = position(frame, r, items.0.len())?;
            items.0.get(at).ok_or_else(bad)
        }
        _ => Err(bad()),
    }
}

/// Walks `path` from a register, cloning shared data, and applies `change` at the end.
fn modify(
    frame: &mut Frame,
    root: Reg,
    path: &[Step],
    change: impl FnOnce(&mut Value) -> Result<(), Failure>,
) -> Result<(), Failure> {
    // Indexes live in registers, so resolve them before borrowing the root mutably.
    let mut positions = Vec::with_capacity(path.len());
    let mut cursor = frame.get(root)?;
    for step in path {
        let at = match (cursor, *step) {
            (Value::List(items), Step::Index(r)) => position(frame, r, items.0.len())?,
            (_, Step::Field(i)) => i as usize,
            _ => return Err(bad()),
        };
        positions.push(at);
        cursor = child(frame, cursor, *step)?;
    }
    let mut slot = frame.regs.get_mut(root as usize).ok_or_else(bad)?;
    for at in positions {
        slot = match slot {
            Value::List(rc) | Value::Record(rc) => {
                Rc::make_mut(rc).0.get_mut(at).ok_or_else(bad)?
            }
            _ => return Err(bad()),
        };
    }
    change(slot)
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
        Value::Unit | Value::List(_) | Value::Record(_) => return Err(bad()),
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
