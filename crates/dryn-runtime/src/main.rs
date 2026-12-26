// SPDX-License-Identifier: Zlib

//! The runtime as a program: runs the app that `dryn export` put into this file.

// A console program changes this when it is exported.
#![windows_subsystem = "windows"]

use std::io::Write;
use std::process::ExitCode;

use dryn_core::PayloadSource;
use dryn_pack::{Payload, PayloadError};
use dryn_platform::{Executable, Options, show_error};
use dryn_vm::{BYTECODE_VERSION, Program};

fn load() -> Result<(Payload, Program), String> {
    let source = Executable.open().map_err(|e| e.to_string())?;
    let payload = Payload::open(source, BYTECODE_VERSION).map_err(|e| match e {
        PayloadError::Missing => "this is an empty Dryn template; use `dryn export`".to_owned(),
        e => e.to_string(),
    })?;
    let code = payload.read("bytecode/app").map_err(|e| e.to_string())?;
    let program = Program::decode(&code).map_err(|e| e.to_string())?;
    Ok((payload, program))
}

/// Whether a tool asks for what other AppImages do. It must not wait for a window to close.
#[cfg(target_os = "linux")]
fn asked_by_a_tool() -> bool {
    let first = std::env::args_os().nth(1);
    first.is_some_and(|a| a.as_encoded_bytes().starts_with(b"--appimage-"))
}

fn main() -> ExitCode {
    #[cfg(target_os = "linux")]
    if asked_by_a_tool() {
        eprintln!("this AppImage starts on its own; `unsquashfs` can open the image in it");
        return ExitCode::from(127);
    }
    let (payload, program) = match load() {
        Ok(loaded) => loaded,
        Err(e) => {
            show_error("Dryn", &e);
            return ExitCode::FAILURE;
        }
    };
    let manifest = payload.manifest();
    let Some(window) = &manifest.window else {
        let mut out = std::io::stdout().lock();
        let result = dryn_vm::run(&program, &mut out);
        let written = out.flush();
        return match (result, written) {
            (Ok(_), Ok(())) => ExitCode::SUCCESS,
            (Err(e), _) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
            (_, Err(e)) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    };
    let options = Options {
        id: Some(manifest.app_id.clone()),
        title: manifest.title().to_owned(),
        width: window.width,
        height: window.height,
        force_cpu: false,
        icon: None,
    };
    match dryn_runtime::run(program, options, Box::new(std::io::stdout())) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            show_error(manifest.title(), &e.to_string());
            ExitCode::FAILURE
        }
    }
}
