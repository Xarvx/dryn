// SPDX-License-Identifier: Zlib

//! Programs as bytes.

use crate::Program;

/// Changes when old bytes can no longer be read: with any change to the types of the bytecode.
pub const BYTECODE_VERSION: u16 = 2;

/// Why bytes are not a program.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the bytecode is damaged")]
pub struct DecodeError;

impl Program {
    /// The program as bytes. The same program always gives the same bytes.
    ///
    /// # Errors
    ///
    /// It does not fail with a program from the compiler.
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        postcard::to_allocvec(self).map_err(|_| DecodeError)
    }

    /// The program that [`Program::encode`] wrote. It still has to pass [`crate::verify`].
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError`] if the bytes are something else.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        match postcard::take_from_bytes(bytes) {
            Ok((program, [])) => Ok(program),
            _ => Err(DecodeError),
        }
    }

    /// Forgets lines and names of functions, which only help to find errors.
    pub fn remove_debug(&mut self) {
        for function in &mut self.functions {
            function.lines.fill(0);
            function.name.clear();
        }
    }
}
