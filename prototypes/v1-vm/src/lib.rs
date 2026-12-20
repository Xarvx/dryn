// SPDX-License-Identifier: Zlib

//! Prototype V1: minimal register VM with integers, functions and reference counting.
//!
//! Design notes: values are a 16-byte enum (`Int` or an `Rc` object, non-atomic counting as
//! decided for one isolate per thread). Instructions are a `Copy` enum of 4 bytes. Registers live
//! in one `Vec<Value>` stack, a call frame is a window into it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static LIVE_OBJECTS: Cell<i64> = const { Cell::new(0) };
}

/// Number of heap objects currently alive on this thread (for leak tests).
#[must_use]
pub fn live_objects() -> i64 {
    LIVE_OBJECTS.with(Cell::get)
}

/// A heap list. Counts itself so tests can prove that nothing leaks.
#[derive(Debug)]
pub struct List {
    items: RefCell<Vec<Value>>,
}

impl List {
    fn new() -> Rc<Self> {
        LIVE_OBJECTS.with(|c| c.set(c.get() + 1));
        Rc::new(Self { items: RefCell::new(Vec::new()) })
    }
}

impl Drop for List {
    fn drop(&mut self) {
        LIVE_OBJECTS.with(|c| c.set(c.get() - 1));
    }
}

/// A VM value.
#[derive(Debug, Clone)]
pub enum Value {
    /// 64-bit integer.
    Int(i64),
    /// Reference-counted list.
    List(Rc<List>),
}

/// One instruction. Registers are relative to the frame base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// `r[a] = imm`
    LoadI(u8, i16),
    /// `r[a] = r[b]`
    Move(u8, u8),
    /// `r[a] = r[b] + r[c]`
    Add(u8, u8, u8),
    /// `r[a] = r[b] - r[c]`
    Sub(u8, u8, u8),
    /// `r[a] = r[b] + imm`
    AddI(u8, u8, i8),
    /// `r[a] = r[b] * r[c]`
    Mul(u8, u8, u8),
    /// Jump by `off` if NOT `r[a] < r[b]`.
    JmpNotLt(u8, u8, i16),
    /// Jump by `off` if NOT `r[a] < imm`.
    JmpNotLtI(u8, i8, i16),
    /// Unconditional relative jump.
    Jmp(i16),
    /// Call function `f` with args in `r[a+1..]`; result goes to `r[a]`.
    Call(u8, u16),
    /// Return `r[a]`.
    Ret(u8),
    /// `r[a] = new list`
    NewList(u8),
    /// `list r[a]` push `r[b]`
    Push(u8, u8),
    /// `r[a] = len(list r[b])`
    Len(u8, u8),
    /// `r[a] = list r[b] [ r[c] ]`
    Get(u8, u8, u8),
}

/// A compiled function.
#[derive(Debug, Clone)]
pub struct Func {
    /// Code.
    pub code: Vec<Op>,
    /// Registers needed by the frame (including arguments).
    pub regs: u8,
}

/// Run-time error.
#[derive(Debug, PartialEq, Eq)]
pub enum VmError {
    /// Wrong value type for an instruction.
    Type,
    /// Index out of range.
    Index,
    /// Call stack too deep.
    StackOverflow,
    /// Integer overflow.
    Overflow,
}

struct Frame {
    func: u16,
    pc: usize,
    base: usize,
    ret_to: usize,
}

const MAX_FRAMES: usize = 10_000;

/// Runs `funcs[entry]` with `args`, returning its result.
///
/// # Errors
///
/// Returns a [`VmError`] on a type error, overflow, bad index or deep recursion.
pub fn run(funcs: &[Func], entry: u16, args: &[Value]) -> Result<Value, VmError> {
    let mut stack: Vec<Value> = Vec::with_capacity(1024);
    let mut frames: Vec<Frame> = Vec::with_capacity(64);
    stack.resize(usize::from(funcs[usize::from(entry)].regs), Value::Int(0));
    for (i, a) in args.iter().enumerate() {
        stack[i] = a.clone();
    }
    frames.push(Frame { func: entry, pc: 0, base: 0, ret_to: 0 });
    let mut func = &funcs[usize::from(entry)];
    let mut pc = 0usize;
    let mut base = 0usize;

    macro_rules! int {
        ($r:expr) => {
            match &stack[base + usize::from($r)] {
                Value::Int(n) => *n,
                Value::List(_) => return Err(VmError::Type),
            }
        };
    }
    macro_rules! set {
        ($r:expr, $v:expr) => {
            stack[base + usize::from($r)] = $v
        };
    }
    macro_rules! jump {
        ($off:expr) => {
            pc = (pc as isize + $off as isize) as usize
        };
    }

    loop {
        let op = func.code[pc];
        pc += 1;
        match op {
            Op::LoadI(a, i) => set!(a, Value::Int(i64::from(i))),
            Op::Move(a, b) => {
                let v = stack[base + usize::from(b)].clone();
                set!(a, v);
            }
            Op::Add(a, b, c) => {
                let v = int!(b).checked_add(int!(c)).ok_or(VmError::Overflow)?;
                set!(a, Value::Int(v));
            }
            Op::Sub(a, b, c) => {
                let v = int!(b).checked_sub(int!(c)).ok_or(VmError::Overflow)?;
                set!(a, Value::Int(v));
            }
            Op::AddI(a, b, i) => {
                let v = int!(b).checked_add(i64::from(i)).ok_or(VmError::Overflow)?;
                set!(a, Value::Int(v));
            }
            Op::Mul(a, b, c) => {
                let v = int!(b).checked_mul(int!(c)).ok_or(VmError::Overflow)?;
                set!(a, Value::Int(v));
            }
            Op::JmpNotLt(a, b, off) => {
                if int!(a) >= int!(b) {
                    jump!(off);
                }
            }
            Op::JmpNotLtI(a, i, off) => {
                if int!(a) >= i64::from(i) {
                    jump!(off);
                }
            }
            Op::Jmp(off) => jump!(off),
            Op::Call(a, f) => {
                if frames.len() >= MAX_FRAMES {
                    return Err(VmError::StackOverflow);
                }
                let callee = &funcs[usize::from(f)];
                let new_base = base + usize::from(a) + 1;
                let need = new_base + usize::from(callee.regs);
                if stack.len() < need {
                    stack.resize(need, Value::Int(0));
                }
                let top = frames.len() - 1;
                frames[top].pc = pc;
                frames.push(Frame { func: f, pc: 0, base: new_base, ret_to: base + usize::from(a) });
                func = callee;
                pc = 0;
                base = new_base;
            }
            Op::Ret(a) => {
                let v = std::mem::replace(&mut stack[base + usize::from(a)], Value::Int(0));
                let done = frames.pop().ok_or(VmError::Index)?;
                // Release the callee registers so lists are freed by scope, not at exit.
                let end = (base + usize::from(func.regs)).min(stack.len());
                for slot in &mut stack[base..end] {
                    *slot = Value::Int(0);
                }
                let Some(caller) = frames.last() else {
                    return Ok(v);
                };
                stack[done.ret_to] = v;
                func = &funcs[usize::from(caller.func)];
                pc = caller.pc;
                base = caller.base;
            }
            Op::NewList(a) => set!(a, Value::List(List::new())),
            Op::Push(a, b) => {
                let v = stack[base + usize::from(b)].clone();
                match &stack[base + usize::from(a)] {
                    Value::List(l) => l.items.borrow_mut().push(v),
                    Value::Int(_) => return Err(VmError::Type),
                }
            }
            Op::Len(a, b) => {
                let n = match &stack[base + usize::from(b)] {
                    Value::List(l) => l.items.borrow().len(),
                    Value::Int(_) => return Err(VmError::Type),
                };
                set!(a, Value::Int(i64::try_from(n).map_err(|_| VmError::Overflow)?));
            }
            Op::Get(a, b, c) => {
                let idx = int!(c);
                let v = match &stack[base + usize::from(b)] {
                    Value::List(l) => usize::try_from(idx)
                        .ok()
                        .and_then(|i| l.items.borrow().get(i).cloned())
                        .ok_or(VmError::Index)?,
                    Value::Int(_) => return Err(VmError::Type),
                };
                set!(a, v);
            }
        }
    }
}

/// `fib(n)` recursive. Function 0, arg in r0.
#[must_use]
pub fn fib_program() -> Vec<Func> {
    // r0 = n, r1 = tmp, r2 = result call slot (args start at r3)
    let code = vec![
        Op::JmpNotLtI(0, 2, 2),  // 0: if !(n<2) goto 3
        Op::Ret(0),              // 1: return n
        Op::Jmp(0),              // 2: (unused pad)
        Op::AddI(3, 0, -1),      // 3: arg = n-1
        Op::Call(2, 0),          // 4: r2 = fib(n-1)  (arg at r3)
        Op::AddI(4, 0, -2),      // 5: slot for second call
        Op::Move(5, 4),          // 6: r5 = n-2
        Op::Call(4, 0),          // 7: r4 = fib(r5)  (arg at r5)
        Op::Add(1, 2, 4),        // 8
        Op::Ret(1),              // 9
    ];
    vec![Func { code, regs: 8 }]
}

/// Loop `n` times adding `i` into an accumulator. Function 0, `n` in r0.
#[must_use]
pub fn loop_program() -> Vec<Func> {
    // r0=n r1=i r2=acc
    let code = vec![
        Op::LoadI(1, 0),         // 0
        Op::LoadI(2, 0),         // 1
        Op::JmpNotLt(1, 0, 4),   // 2: if !(i<n) goto 7
        Op::Add(2, 2, 1),        // 3
        Op::AddI(1, 1, 1),       // 4
        Op::Jmp(-4),             // 5: goto 2
        Op::Jmp(0),              // 6
        Op::Ret(2),              // 7
    ];
    vec![Func { code, regs: 4 }]
}

/// Builds a list of `n` lists (each with `m` ints) then returns the total length. All lists die
/// when the function returns.
#[must_use]
pub fn alloc_program() -> Vec<Func> {
    // r0=n r1=i r2=outer r3=inner r4=j r5=m(=8) r6=total
    let code = vec![
        Op::LoadI(5, 8),          // 0
        Op::LoadI(1, 0),          // 1
        Op::NewList(2),           // 2
        Op::JmpNotLt(1, 0, 10),   // 3: if !(i<n) goto 14
        Op::NewList(3),           // 4
        Op::LoadI(4, 0),          // 5
        Op::JmpNotLt(4, 5, 3),    // 6: if !(j<m) goto 10
        Op::Push(3, 4),           // 7
        Op::AddI(4, 4, 1),        // 8
        Op::Jmp(-4),              // 9: goto 6
        Op::Push(2, 3),           // 10
        Op::NewList(3),           // 11: drops previous inner reference held in r3
        Op::AddI(1, 1, 1),        // 12
        Op::Jmp(-11),             // 13: goto 3
        Op::Len(6, 2),            // 14
        Op::Ret(6),               // 15
    ];
    vec![Func { code, regs: 8 }]
}
