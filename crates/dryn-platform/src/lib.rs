// SPDX-License-Identifier: Zlib

//! Everything that depends on the operating system: windows, input and screen
//! readers.

mod access;
mod input;
mod jobs;
mod source;
mod window;

pub use jobs::{Answer, Job};
pub use source::{Executable, show_error};
pub use window::{App, Backend, Icon, Options, PlatformError, Summary, TextCursor, run};
