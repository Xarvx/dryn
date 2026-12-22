// SPDX-License-Identifier: Zlib

//! Everything that depends on the operating system: windows and input.

mod window;

pub use window::{App, Backend, Options, PlatformError, Summary, run};
