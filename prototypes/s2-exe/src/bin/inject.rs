// SPDX-License-Identifier: Zlib

//! `inject <template.exe> <payload> <icon.png> <out.exe>`

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let exe = std::fs::read(&a[1]).expect("template");
    let payload = std::fs::read(&a[2]).expect("payload");
    let meta = s2_exe::Meta { icon: &a[3], product: "Dryn Demo", company: "Xarvox and the Dryn contributors", description: "Dryn S2 prototype", version: (1, 2, 3, 4) };
    let out = s2_exe::patch(&exe, &payload, &meta).expect("patch");
    std::fs::write(&a[4], out).expect("write");
}
