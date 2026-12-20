// SPDX-License-Identifier: Zlib

//! Simulates a UI thread that must tick every millisecond while images decode on worker threads.
//! `ui <file.jpg> <workers> <jobs>`

use std::sync::mpsc;
use std::time::{Duration, Instant};

use m2_image::{Cache, decode_reduced};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::sync::Arc::new(std::fs::read(&a[1]).expect("read"));
    let workers: usize = a[2].parse().expect("workers");
    let jobs: usize = a[3].parse().expect("jobs");
    let (tx, rx) = mpsc::channel::<(String, m2_image::Rgb)>();
    let (jtx, jrx) = mpsc::channel::<usize>();
    let jrx = std::sync::Arc::new(std::sync::Mutex::new(jrx));
    for _ in 0..workers {
        let (tx, jrx, bytes) = (tx.clone(), jrx.clone(), bytes.clone());
        std::thread::spawn(move || {
            loop {
                let Ok(job) = jrx.lock().expect("lock").recv() else { break };
                let img = decode_reduced(&bytes, 400 + job % 4 * 100).expect("decode");
                if tx.send((format!("img{job}"), img)).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    for j in 0..jobs {
        jtx.send(j).expect("send");
    }
    drop(jtx);
    let mut cache = Cache::new(8 * 1024 * 1024);
    let (mut done, mut max_gap, mut late) = (0usize, Duration::ZERO, 0u32);
    let mut gaps = Vec::new();
    let start = Instant::now();
    let mut last = Instant::now();
    while done < jobs {
        // The "UI tick": drain finished work (cheap), then sleep until the next 1 ms tick.
        while let Ok((k, img)) = rx.try_recv() {
            cache.insert(k, img);
            done += 1;
        }
        let now = Instant::now();
        let gap = now - last;
        last = now;
        max_gap = max_gap.max(gap);
        gaps.push(gap.as_secs_f64() * 1000.0);
        late += u32::from(gap > Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(1));
    }
    gaps.sort_by(|a, b| a.total_cmp(b));
    println!(
        "{jobs} decodes on {workers} worker(s) in {:.2}s; UI tick gap p50 {:.2} ms, p99 {:.2} ms, max {:.2} ms; ticks over 5 ms: {late}",
        start.elapsed().as_secs_f64(),
        gaps[gaps.len() / 2],
        gaps[gaps.len() * 99 / 100],
        max_gap.as_secs_f64() * 1000.0
    );
    println!("cache holds {} images, {:.1} MB (budget 8 MB)", cache.len(), cache.used() as f64 / 1e6);
}
