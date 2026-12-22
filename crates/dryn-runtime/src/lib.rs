// SPDX-License-Identifier: Zlib

//! Runs a compiled DScript app: the virtual machine, its widgets and a window.
//!
//! It is what an export template will contain.

mod app;

use std::io::Write;

use dryn_platform::{Options, PlatformError};
use dryn_vm::{Program, Report, RuntimeError};

pub use app::ProgramApp;

/// Why an app stopped.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The program failed.
    #[error("{0}")]
    Program(#[from] RuntimeError),
    /// The window failed.
    #[error("{0}")]
    Platform(#[from] PlatformError),
}

/// Opens a window with the component of `program` and returns when it closes. `print` writes to
/// `out`. The report lists objects that were never freed.
///
/// It must be called from the main thread.
///
/// # Errors
///
/// Returns an [`AppError`] if the program stops with an error or nothing can be drawn.
pub fn run(
    program: Program,
    options: Options,
    out: Box<dyn Write + '_>,
) -> Result<Report, AppError> {
    let mut app = ProgramApp::start(program, out)?;
    dryn_platform::run(options, &mut app, |_| {})?;
    Ok(app.finish()?)
}
