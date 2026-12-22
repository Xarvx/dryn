// SPDX-License-Identifier: Zlib

//! Register-based bytecode virtual machine (record 0011).
//!
//! A program is [`verify`]-ed before it runs. The machine also never panics on malformed
//! bytecode: a bad register or index stops the program with an error.

mod bytecode;
mod value;
mod verify;
mod vm;

pub use bytecode::{BinOp, Class, Function, Instr, OnError, Program, Reg, Step};
pub use value::{Dict, Items, Key, Object, Value};
pub use verify::{VerifyError, verify};
pub use vm::{Leak, MAX_CALL_DEPTH, Report, RuntimeError, run};
