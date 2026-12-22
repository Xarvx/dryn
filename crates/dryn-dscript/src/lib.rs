// SPDX-License-Identifier: Zlib

//! DScript lexer, parser, AST and bytecode compiler.

pub mod ast;
mod compiler;
mod error;
pub mod lexer;
mod modules;
pub mod parser;
pub mod printer;

pub use compiler::compile;
pub use error::Diagnostic;
pub use modules::{Compiled, FileError, compile_program};
pub use parser::parse;
pub use printer::to_source;
