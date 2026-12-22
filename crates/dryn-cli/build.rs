// SPDX-License-Identifier: Zlib

//! Gives the main thread the 8 MB of stack it already has on Linux and macOS. Windows gives
//! 1 MB, too little to lay out widgets nested as deeply as the virtual machine allows.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let is = |name: &str, value: &str| std::env::var(name).is_ok_and(|v| v == value);
    if is("CARGO_CFG_TARGET_OS", "windows") {
        let option = if is("CARGO_CFG_TARGET_ENV", "msvc") {
            "/STACK:8388608"
        } else {
            "-Wl,--stack,8388608"
        };
        println!("cargo::rustc-link-arg-bins={option}");
    }
}
