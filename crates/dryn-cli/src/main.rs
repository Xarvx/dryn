// SPDX-License-Identifier: Zlib

//! The `dryn` command line interface.

use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    if matches!(args.next().as_deref(), Some("--version" | "-V")) {
        println!("dryn {VERSION}");
        ExitCode::SUCCESS
    } else {
        eprintln!("dryn {VERSION}: design stage. Only `--version` is available.");
        ExitCode::from(2)
    }
}
