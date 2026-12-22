// SPDX-License-Identifier: Zlib

//! Register-based bytecode virtual machine (record 0011).
//!
//! A program is [`verify`]-ed before it runs. The machine also never panics on malformed
//! bytecode: a bad register or index stops the program with an error.

mod bytecode;
mod encode;
mod value;
mod verify;
mod vm;

pub use bytecode::{
    BinOp, Class, Component, Constant, Function, Instr, Listener, Native, OnError, Program,
    Property, Reg, Shape, Step, Trigger, Widget,
};
pub use encode::{BYTECODE_VERSION, DecodeError};
pub use value::{Dict, Items, Key, Object, Value};
pub use verify::{VerifyError, verify};
pub use vm::{Handler, Leak, MAX_CALL_DEPTH, Node, Report, Request, RuntimeError, Session, run};
