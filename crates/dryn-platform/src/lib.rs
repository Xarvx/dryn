// SPDX-License-Identifier: Zlib

//! Everything that depends on the operating system: windows, input and screen
//! readers.

mod access;
mod input;
mod jobs;
mod window;

pub use jobs::{Answer, Job};
pub use window::{App, Backend, Options, PlatformError, Summary, TextCursor, run};
