// SPDX-License-Identifier: Zlib

//! Benchmark: fib(32) and a 10-million-iteration loop. Prints best of 5 runs.

use std::time::Instant;
use v1_vm::{Value, alloc_program, fib_program, live_objects, loop_program, run};

fn best<F: FnMut() -> i64>(mut f: F) -> (f64, i64) {
    let mut best = f64::MAX;
    let mut out = 0;
    for _ in 0..5 {
        let t = Instant::now();
        out = f();
        best = best.min(t.elapsed().as_secs_f64());
    }
    (best, out)
}

fn main() {
    let fib = fib_program();
    let (t, r) = best(|| match run(&fib, 0, &[Value::Int(32)]) {
        Ok(Value::Int(n)) => n,
        _ => -1,
    });
    println!("fib(32) = {r} in {t:.3}s");
    let lp = loop_program();
    let (t, r) = best(|| match run(&lp, 0, &[Value::Int(10_000_000)]) {
        Ok(Value::Int(n)) => n,
        _ => -1,
    });
    println!("loop 10M = {r} in {t:.3}s");
    let al = alloc_program();
    let (t, r) = best(|| match run(&al, 0, &[Value::Int(1_000_000)]) {
        Ok(Value::Int(n)) => n,
        _ => -1,
    });
    println!("alloc 1M lists = {r} in {t:.3}s, live objects after = {}", live_objects());
}
