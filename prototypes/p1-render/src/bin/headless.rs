// SPDX-License-Identifier: Zlib

//! Renders the demo scene with both backends, compares them and writes PPM files.

use p1_render::{cpu, gpu, hash, scene, write_ppm};

fn main() {
    let path = scene::find_font().expect("no font; set DRYN_TEST_FONT");
    let font = scene::load_font(&path).expect("font");
    let s = scene::demo_scene(&font);
    let c1 = cpu::render(&s).expect("cpu");
    let c2 = cpu::render(&s).expect("cpu");
    println!("cpu: run1 {:016x} run2 {:016x} identical={}", hash(&c1), hash(&c2), c1 == c2);
    write_ppm("cpu.ppm", s.width, s.height, &c1).expect("write");
    match gpu::render(&s, None) {
        Ok((g, info)) => {
            println!("gpu: {} ({})", info.name, info.backend);
            write_ppm("gpu.ppm", s.width, s.height, &g).expect("write");
            let (mut max, mut sum, mut over) = (0u32, 0u64, 0u32);
            for (a, b) in c1.iter().zip(&g) {
                let d = u32::from(a.abs_diff(*b));
                max = max.max(d);
                sum += u64::from(d);
                over += u32::from(d > 8);
            }
            #[allow(clippy::cast_precision_loss)]
            let mean = sum as f64 / c1.len() as f64;
            println!("diff cpu vs gpu: max {max}/255, mean {mean:.4}, channels above 8: {over} of {}", c1.len());
        }
        Err(e) => println!("gpu unavailable: {e}"),
    }
}
