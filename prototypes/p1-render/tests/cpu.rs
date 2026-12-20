// SPDX-License-Identifier: Zlib

use p1_render::{cpu, gpu, hash, scene};

#[test]
fn cpu_render_is_byte_identical_across_runs() {
    let Some(path) = scene::find_font() else {
        eprintln!("no font found; set DRYN_TEST_FONT");
        return;
    };
    let font = scene::load_font(&path).expect("font");
    let a = cpu::render(&scene::demo_scene(&font)).expect("render");
    let b = cpu::render(&scene::demo_scene(&font)).expect("render");
    assert_eq!(a, b);
    println!("cpu hash {:016x} font {path}", hash(&a));
}

#[test]
fn shapes_only_hash_is_stable() {
    // Rectangles only: no font involved, so this hash must be equal on every platform.
    let mut s = scene::Scene { width: 64, height: 64, background: Some(scene::Color(10, 20, 30, 255)), ..Default::default() };
    s.rects.push(scene::RoundRect { x: 4.0, y: 4.0, w: 50.0, h: 40.0, r: 10.0, color: scene::Color(200, 50, 50, 255) });
    s.rects.push(scene::RoundRect { x: 20.5, y: 20.5, w: 30.0, h: 30.0, r: 15.0, color: scene::Color(50, 200, 50, 128) });
    let a = cpu::render(&s).expect("render");
    assert_eq!(a, cpu::render(&s).expect("render"));
    println!("shapes hash {:016x}", hash(&a));
}

#[test]
fn falls_back_to_cpu_when_gpu_cannot_start() {
    let Some(path) = scene::find_font() else { return };
    let font = scene::load_font(&path).expect("font");
    let s = scene::demo_scene(&font);
    // No backend allowed: the GPU path cannot create an adapter.
    let (pixels, backend) = p1_render::render_with_fallback(&s, Some(wgpu::Backends::empty())).expect("render");
    assert!(matches!(backend, p1_render::Backend::Cpu(_)), "{backend:?}");
    assert_eq!(pixels, cpu::render(&s).expect("cpu"));
    println!("fallback reason: {backend:?}");
}

#[test]
fn gpu_matches_cpu_within_tolerance() {
    let Some(path) = scene::find_font() else { return };
    let font = scene::load_font(&path).expect("font");
    let s = scene::demo_scene(&font);
    let c = cpu::render(&s).expect("cpu");
    let Ok((g, info)) = gpu::render(&s, None) else {
        eprintln!("no GPU in this environment; skipped");
        return;
    };
    let (mut max, mut sum) = (0u8, 0u64);
    for (a, b) in c.iter().zip(&g) {
        let d = a.abs_diff(*b);
        max = max.max(d);
        sum += u64::from(d);
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = sum as f64 / c.len() as f64;
    println!("{}: max {max}, mean {mean:.4}", info.name);
    assert!(max <= 48, "max channel difference {max}");
    assert!(mean < 0.1, "mean difference {mean}");
}
