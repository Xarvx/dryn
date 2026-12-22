// SPDX-License-Identifier: Zlib

//! Checks a program before it runs.
//!
//! It rejects bytecode that points outside its tables, and calls that skip the visibility rules
//! of the language (section 8 of `docs/dscript-spec.md`). It does **not** yet check the types of
//! registers, so access to private *fields* is not verified: that needs type information in the
//! bytecode.

use std::fmt;

use crate::{Function, Instr, Program, Reg, Shape, Step};

/// Most registers one function may ask for.
const MAX_REGISTERS: u32 = 4096;

/// Why a program was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyError {
    /// Function index.
    pub function: usize,
    /// Instruction index.
    pub instruction: usize,
    /// What is wrong.
    pub reason: &'static str,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "function {}, instruction {}: {}",
            self.function, self.instruction, self.reason
        )
    }
}

impl std::error::Error for VerifyError {}

type Check = Result<(), &'static str>;

fn ensure(ok: bool, reason: &'static str) -> Check {
    if ok { Ok(()) } else { Err(reason) }
}

/// Verifies a whole program.
///
/// # Errors
///
/// Returns the first [`VerifyError`] found.
pub fn verify(program: &Program) -> Result<(), VerifyError> {
    let at = |function, instruction, reason| VerifyError {
        function,
        instruction,
        reason,
    };
    tables(program).map_err(|reason| at(0, 0, reason))?;
    for (index, function) in program.functions.iter().enumerate() {
        shape(program, function).map_err(|reason| at(index, 0, reason))?;
        for (i, instr) in function.code.iter().enumerate() {
            instruction(program, function, instr).map_err(|reason| at(index, i, reason))?;
        }
    }
    Ok(())
}

fn tables(program: &Program) -> Check {
    let main = program.functions.first().ok_or("no functions")?;
    ensure(
        main.params == 0 && !main.fails && !main.is_async,
        "bad entry function",
    )?;
    let fits = |index: u32, params, method: bool| {
        index != 0
            && program.functions.get(index as usize).is_some_and(|f| {
                f.params == params
                    && !f.fails
                    && !f.drops
                    && !f.is_async
                    && f.method_of.is_some() == method
            })
    };
    for c in &program.components {
        ensure(
            fits(c.create, c.props, false) && fits(c.view, 1, true),
            "bad component",
        )?;
    }
    if let Some(app) = program.app {
        let app = program.components.get(app as usize);
        ensure(app.is_some_and(|c| c.props == 0), "bad app")?;
    }
    for class in &program.classes {
        if let Some(drop) = class.drop {
            let f = program
                .functions
                .get(drop as usize)
                .ok_or("`drop` points nowhere")?;
            ensure(
                drop != 0 && f.drops && f.params == 1 && !f.fails && !f.is_async,
                "bad `drop` function",
            )?;
        }
    }
    Ok(())
}

fn shape(program: &Program, f: &Function) -> Check {
    ensure(f.registers <= MAX_REGISTERS, "too many registers")?;
    ensure(f.params <= f.registers, "parameters do not fit")?;
    ensure((f.file as usize) < program.files.len(), "unknown file")?;
    if let Some(class) = f.method_of {
        let class = program.classes.get(class as usize);
        ensure(
            class.is_some_and(|c| c.file == f.file),
            "a method of a type of another file",
        )?;
    }
    ensure(f.lines.len() == f.code.len(), "lines do not match code")?;
    // Execution must not run past the last instruction.
    ensure(
        matches!(
            f.code.last(),
            Some(
                Instr::Return { .. }
                    | Instr::Jump { .. }
                    | Instr::Fail { .. }
                    | Instr::Abort { .. }
            )
        ),
        "code does not end",
    )
}

/// Whether `from` may call `callee`.
fn may_call(from: &Function, callee: &Function) -> bool {
    !callee.drops
        && (callee.public
            || match callee.method_of {
                Some(_) => from.method_of == callee.method_of,
                None => from.file == callee.file,
            })
}

// One `match` arm per instruction reads better than many small functions.
#[allow(clippy::too_many_lines)]
fn instruction(program: &Program, f: &Function, instr: &Instr) -> Check {
    let reg = |r: Reg| ensure(r < f.registers, "register out of range");
    let span = |start: Reg, count: u32| {
        ensure(
            start
                .checked_add(count)
                .is_some_and(|end| end <= f.registers),
            "registers out of range",
        )
    };
    let jump = |to: usize| ensure(to < f.code.len(), "jump out of range");
    let step = |s: &Step| match s {
        Step::Data(_) => Ok(()),
        Step::Field { class, index } => {
            let info = program
                .classes
                .get(*class as usize)
                .ok_or("unknown class")?;
            let public = info.fields.get(*index as usize).ok_or("unknown field")?;
            ensure(
                *public || f.method_of == Some(*class),
                "use of a private field",
            )
        }
        Step::Index(r) => reg(*r),
    };
    let enum_id = |id: Option<u32>| {
        ensure(
            id.is_none_or(|i| (i as usize) < program.enums.len()),
            "unknown enum",
        )
    };
    let handler = |func: u32, args: Reg, argc: u32, values: u32| {
        span(args, argc)?;
        let handler = program
            .functions
            .get(func as usize)
            .filter(|_| func != 0)
            .ok_or("unknown function")?;
        let expected = argc.checked_add(values);
        ensure(
            Some(handler.params) == expected,
            "wrong number of arguments",
        )?;
        ensure(
            !handler.fails
                && !handler.drops
                && !handler.is_async
                && f.method_of.is_some()
                && handler.method_of == f.method_of,
            "bad event handler",
        )
    };
    let create = |class: u32, count: u32| {
        let class = program.classes.get(class as usize).ok_or("unknown class")?;
        ensure(
            class.fields.len() == count as usize,
            "wrong number of fields",
        )?;
        ensure(
            !class.private_fields || class.file == f.file,
            "creating a type with private fields from another file",
        )
    };
    // Every instruction is listed, so a new one cannot be added without deciding its checks.
    match instr {
        Instr::Const { dst, k } => {
            reg(*dst)?;
            ensure((*k as usize) < program.constants.len(), "unknown constant")
        }
        Instr::Move { dst, src }
        | Instr::Neg { dst, src }
        | Instr::Not { dst, src }
        | Instr::Downgrade { dst, src } => {
            reg(*dst)?;
            reg(*src)
        }
        Instr::Clear { start, count } => span(*start, *count),
        Instr::Bin { dst, a, b, .. } => {
            reg(*dst)?;
            reg(*a)?;
            reg(*b)
        }
        Instr::Jump { to } => jump(*to),
        Instr::JumpIfFalse { cond, to }
        | Instr::JumpIfTrue { cond, to }
        | Instr::JumpIfNone { cond, to } => {
            reg(*cond)?;
            jump(*to)
        }
        Instr::Call {
            func,
            dst,
            args,
            argc,
            on_error,
            keep_self,
        } => {
            reg(*dst)?;
            span(*args, *argc)?;
            let callee = program
                .functions
                .get(*func as usize)
                .filter(|_| *func != 0)
                .ok_or("unknown function")?;
            ensure(callee.params == *argc, "wrong number of arguments")?;
            ensure(may_call(f, callee), "call to a private function")?;
            ensure(f.is_async || !callee.is_async, "waiting outside a task")?;
            ensure(
                on_error.is_some() == callee.fails,
                "error handling does not match",
            )?;
            if let Some(handler) = on_error {
                reg(handler.reg)?;
                jump(handler.to)?;
            }
            ensure(
                !*keep_self || (callee.method_of.is_some() && *argc > 0),
                "not a method",
            )
        }
        Instr::Fail { src } => {
            ensure(f.fails, "this function cannot fail")?;
            reg(*src)
        }
        Instr::Abort { message } => message.map_or(Ok(()), reg),
        Instr::Return { src } => src.map_or(Ok(()), reg),
        Instr::New {
            dst,
            start,
            count,
            class,
        } => {
            reg(*dst)?;
            span(*start, *count)?;
            create(*class, *count)
        }
        Instr::Pack {
            dst,
            start,
            count,
            shape,
        } => {
            reg(*dst)?;
            span(*start, *count)?;
            match shape {
                Shape::Type(class) => create(*class, *count),
                Shape::List | Shape::Choice => Ok(()),
            }
        }
        Instr::Concat {
            dst,
            start,
            count,
            enums,
        } => {
            reg(*dst)?;
            span(*start, *count)?;
            ensure(enums.len() == *count as usize, "parts do not match")?;
            enums.iter().try_for_each(|e| enum_id(*e))
        }
        Instr::Get { dst, obj, step: s } => {
            reg(*dst)?;
            reg(*obj)?;
            step(s)
        }
        Instr::Len { dst, list } | Instr::Keys { dst, map: list } => {
            reg(*dst)?;
            reg(*list)
        }
        Instr::NewMap { dst, start, count } => {
            reg(*dst)?;
            span(
                *start,
                count.checked_mul(2).ok_or("registers out of range")?,
            )
        }
        Instr::Remove { root, path, key } => {
            reg(*root)?;
            reg(*key)?;
            path.iter().try_for_each(step)
        }
        Instr::AtEnd { dst, list, index } => {
            reg(*dst)?;
            reg(*list)?;
            reg(*index)
        }
        Instr::Set { root, path, src } | Instr::Push { root, path, src } => {
            reg(*root)?;
            reg(*src)?;
            path.iter().try_for_each(step)
        }
        Instr::Open { .. } | Instr::Close => Ok(()),
        Instr::Property { src, .. } => reg(*src),
        Instr::Handler {
            event,
            func,
            args,
            argc,
        } => handler(*func, *args, *argc, event.values()),
        Instr::Child {
            component,
            args,
            count,
            listeners,
        } => {
            span(*args, *count)?;
            let c = program
                .components
                .get(*component as usize)
                .ok_or("unknown component")?;
            ensure(c.props == *count, "wrong number of props")?;
            ensure(c.public || c.file == f.file, "use of a private component")?;
            ensure(f.method_of.is_some(), "a component outside a view")?;
            listeners.iter().try_for_each(|l| {
                ensure(l.event < c.events, "unknown event")?;
                handler(l.func, l.args, l.argc, 0)
            })
        }
        // An event nobody listens to is ignored, so its number needs no check.
        Instr::Emit { .. } => ensure(f.method_of.is_some(), "an event outside a component"),
        Instr::Spawn { func, args, argc } => {
            span(*args, *argc)?;
            let task = program
                .functions
                .get(*func as usize)
                .filter(|_| *func != 0)
                .ok_or("unknown function")?;
            ensure(task.params == *argc, "wrong number of arguments")?;
            ensure(may_call(f, task), "call to a private function")?;
            ensure(task.is_async && !task.fails, "bad task")
        }
        Instr::Native {
            call,
            dst,
            args,
            on_error,
        } => {
            reg(*dst)?;
            span(*args, call.params())?;
            ensure(f.is_async, "waiting outside a task")?;
            ensure(
                on_error.is_some() == call.fails(),
                "error handling does not match",
            )?;
            on_error.map_or(Ok(()), |handler| {
                reg(handler.reg)?;
                jump(handler.to)
            })
        }
        Instr::Print { src, enum_id: id } => {
            reg(*src)?;
            enum_id(*id)
        }
    }
}
