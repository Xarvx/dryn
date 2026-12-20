// SPDX-License-Identifier: Zlib

//! P5 benchmark: scroll a 100,000-row list; measure frame time, jumps and memory.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use p1_render::{cpu, scene};
use p5_list::{Heights, List};

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
// SAFETY: forwards every call to the system allocator and only adds bookkeeping.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static A: Counting = Counting;

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() as f64 - 1.0) * p) as usize]
}

fn run(n: usize, font_path: &str) {
    let before = LIVE.load(Ordering::Relaxed);
    let font = scene::load_font(font_path).expect("font");
    let mut list = List::new(n, 480.0, 640.0, font);
    let base = LIVE.load(Ordering::Relaxed) - before;
    // Warm up caches, then scroll 3000 frames (about 25 s at 120 px/s) with layout only, then with CPU render.
    let (mut lay, mut full) = (Vec::new(), Vec::new());
    for f in 0..3000 {
        list.scroll_by(if f % 600 < 300 { 14.0 } else { -9.0 });
        let t = Instant::now();
        let (_, s) = list.frame();
        lay.push(t.elapsed().as_secs_f64() * 1000.0);
        let t2 = Instant::now();
        let px = cpu::render(&s).expect("render");
        full.push(lay.last().copied().unwrap_or(0.0) + t2.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(px);
    }
    let mid = LIVE.load(Ordering::Relaxed) - before;
    // Jumps.
    let mut jumps = Vec::new();
    for k in 0..200 {
        let t = Instant::now();
        list.jump_to((k * 7919 + 13) % n);
        let (_, s) = list.frame();
        std::hint::black_box(&s);
        jumps.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "n={n:>7}: list setup {:>6} KB | after scrolling {:>6} KB | nodes/frame {} | measured rows {}",
        base / 1024,
        mid / 1024,
        list.last_nodes,
        list.measured_count
    );
    println!(
        "   layout+scene ms: p50 {:.3} p99 {:.3} max {:.3} | +cpu render ms: p50 {:.3} p99 {:.3} max {:.3} | jump+frame p50 {:.3} max {:.3}",
        pct(&mut lay.clone(), 0.5),
        pct(&mut lay.clone(), 0.99),
        pct(&mut lay, 1.0),
        pct(&mut full.clone(), 0.5),
        pct(&mut full.clone(), 0.99),
        pct(&mut full, 1.0),
        pct(&mut jumps.clone(), 0.5),
        pct(&mut jumps, 1.0)
    );
    println!("   total height estimate {:.0} px", list.heights.total());
}

fn main() {
    let path = scene::find_font().expect("no font; set DRYN_TEST_FONT");
    for n in [1_000, 100_000, 1_000_000] {
        run(n, &path);
    }
    // Pure data structure speed.
    let mut h = Heights::new(1_000_000, 64.0);
    let t = Instant::now();
    for i in 0..1_000_000usize {
        h.set(i, 40.0 + (i % 50) as f32);
    }
    println!("fenwick: 1M sets {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    let t = Instant::now();
    let mut acc = 0usize;
    for k in 0..1_000_000u64 {
        acc += h.row_at((k * 7919 % 40_000_000) as f64);
    }
    println!("fenwick: 1M row_at lookups {:.1} ms (acc {acc})", t.elapsed().as_secs_f64() * 1000.0);
}
