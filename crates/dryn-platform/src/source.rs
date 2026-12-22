// SPDX-License-Identifier: Zlib

//! Apps that were put into an executable, and how they fail.

use std::fs::File;
use std::io;
use std::sync::Mutex;

use dryn_core::{PayloadSource, ReadAt};

/// The payload at the end of the program that is running.
#[derive(Debug, Clone, Copy)]
pub struct Executable;

impl PayloadSource for Executable {
    fn open(&self) -> io::Result<Box<dyn ReadAt + Send + Sync>> {
        let file = File::open(std::env::current_exe()?)?;
        Ok(Box::new(Mutex::new(file)))
    }
}

/// Shows an error in a dialog of the system and waits until it closes. An exported app has no
/// console to write it to.
pub fn show_error(title: &str, message: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .show();
}
