// SPDX-License-Identifier: Zlib

//! Apps that were put into an executable, and how they fail.

use std::fs::File;
use std::io::{self, Write};
use std::sync::Mutex;

use dryn_core::{PayloadSource, ReadAt};

/// The payload of the program that is running.
#[derive(Debug, Clone, Copy)]
pub struct Executable;

impl PayloadSource for Executable {
    fn open(&self) -> io::Result<Box<dyn ReadAt + Send + Sync>> {
        // Some tools of Linux run a copy in memory, whose path does not exist.
        #[cfg(target_os = "linux")]
        let path = "/proc/self/exe";
        #[cfg(not(target_os = "linux"))]
        let path = std::env::current_exe()?;
        Ok(Box::new(Mutex::new(File::open(path)?)))
    }
}

/// Shows an error in a dialog of the system and waits until it closes. An exported app may have no
/// console, and some Linux systems have nothing that shows dialogs, so it goes to both.
pub fn show_error(title: &str, message: &str) {
    // There is nowhere else to say that this fails.
    let _ = writeln!(io::stderr(), "{title}: {message}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .show();
}
