// SPDX-License-Identifier: Zlib

//! The "template": a tiny program that reads the overlay from its own executable.

fn main() {
    let exe = std::fs::read(std::env::current_exe().expect("exe path")).expect("read self");
    match s2_exe::find_overlay(&exe) {
        Some((_, p)) => println!("payload ok: {} bytes, text = {:?}", p.len(), String::from_utf8_lossy(p)),
        None => println!("no payload"),
    }
}
