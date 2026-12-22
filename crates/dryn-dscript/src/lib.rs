// SPDX-License-Identifier: Zlib

//! DScript lexer, parser, AST and bytecode compiler.

pub mod ast;
mod compiler;
mod error;
pub mod lexer;
pub mod parser;

pub use compiler::compile;
pub use error::Diagnostic;
pub use parser::parse;
