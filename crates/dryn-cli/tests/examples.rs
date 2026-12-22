// SPDX-License-Identifier: Zlib

//! Runs the examples with the real `dryn` binary.

// Tests fail by panicking.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

fn run(example: &str) -> (bool, String, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO_BIN_EXE_dryn"))
        .args(["run", example])
        .current_dir(root)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
    (
        output.status.success(),
        text(output.stdout),
        text(output.stderr),
    )
}

#[test]
fn the_m2_demo_prints_what_is_expected() {
    let expected = include_str!("../../../examples/library/expected.txt").replace("\r\n", "\n");
    assert_eq!(run("examples/library"), (true, expected, String::new()));
}

#[test]
fn every_example_runs_without_warnings() {
    for example in [
        "examples/basics.ds",
        "examples/errors.ds",
        "examples/objects.ds",
        "examples/shop",
    ] {
        let (ok, _, errors) = run(example);
        assert!(ok && errors.is_empty(), "{example}: {errors}");
    }
}
