// SPDX-License-Identifier: Zlib

//! Register-based bytecode virtual machine (record 0011).
//!
//! The machine never panics on malformed bytecode: a bad register or index stops the program
//! with an error. A full verifier for bytecode loaded from a payload is not written yet.

mod bytecode;
mod value;
mod vm;

pub use bytecode::{BinOp, Function, Instr, OnError, Program, Reg, Step};
pub use value::{Items, Value};
pub use vm::{MAX_CALL_DEPTH, RuntimeError, run};
