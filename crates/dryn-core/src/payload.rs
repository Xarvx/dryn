// SPDX-License-Identifier: Zlib

//! Where an app comes from when it is not a source file.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{Mutex, PoisonError};

/// Bytes that can be read from any place.
#[allow(clippy::len_without_is_empty)] // Nobody asks whether it is empty.
pub trait ReadAt {
    /// How many bytes there are.
    ///
    /// # Errors
    ///
    /// Returns the error of the system.
    fn len(&self) -> io::Result<u64>;

    /// Fills `bytes` with what starts at `offset`.
    ///
    /// # Errors
    ///
    /// Returns the error of the system, or `UnexpectedEof` if there are not enough bytes.
    fn read_at(&self, offset: u64, bytes: &mut [u8]) -> io::Result<()>;
}

/// The place where a platform keeps the payload of an app.
pub trait PayloadSource {
    /// Opens it.
    ///
    /// # Errors
    ///
    /// Returns the error of the system.
    fn open(&self) -> io::Result<Box<dyn ReadAt + Send + Sync>>;
}

impl ReadAt for Mutex<File> {
    fn len(&self) -> io::Result<u64> {
        let file = self.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(file.metadata()?.len())
    }

    fn read_at(&self, offset: u64, bytes: &mut [u8]) -> io::Result<()> {
        let mut file = self.lock().unwrap_or_else(PoisonError::into_inner);
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(bytes)
    }
}

impl ReadAt for Vec<u8> {
    fn len(&self) -> io::Result<u64> {
        Ok(self.as_slice().len() as u64)
    }

    fn read_at(&self, offset: u64, bytes: &mut [u8]) -> io::Result<()> {
        let part = usize::try_from(offset)
            .ok()
            .and_then(|start| self.get(start..)?.get(..bytes.len()))
            .ok_or(io::ErrorKind::UnexpectedEof)?;
        bytes.copy_from_slice(part);
        Ok(())
    }
}
