// SPDX-License-Identifier: Zlib

//! `player <file> [seconds] [buffer_frames]`: loops the file through `cpal` and prints latency and underrun stats.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, OutputCallbackInfo, SampleFormat};
use m1_audio::Decoder;

/// Lock-free single-producer single-consumer ring of `f32` samples (capacity is a power of two).
struct Ring {
    data: Vec<AtomicU32>,
    head: AtomicUsize, // next read
    tail: AtomicUsize, // next write
    mask: usize,
}

impl Ring {
    fn new(min: usize) -> Self {
        let cap = min.next_power_of_two();
        Self { data: (0..cap).map(|_| AtomicU32::new(0)).collect(), head: AtomicUsize::new(0), tail: AtomicUsize::new(0), mask: cap - 1 }
    }
    fn len(&self) -> usize {
        self.tail.load(Ordering::Acquire).wrapping_sub(self.head.load(Ordering::Acquire))
    }
    fn space(&self) -> usize {
        self.data.len() - self.len()
    }
    fn push_all(&self, v: &[f32]) {
        let t = self.tail.load(Ordering::Relaxed);
        for (i, x) in v.iter().enumerate() {
            self.data[(t + i) & self.mask].store(x.to_bits(), Ordering::Relaxed);
        }
        self.tail.store(t.wrapping_add(v.len()), Ordering::Release);
    }
    fn pop_into(&self, out: &mut [f32]) -> usize {
        let h = self.head.load(Ordering::Relaxed);
        let n = self.len().min(out.len());
        for (i, o) in out[..n].iter_mut().enumerate() {
            *o = f32::from_bits(self.data[(h + i) & self.mask].load(Ordering::Relaxed));
        }
        self.head.store(h.wrapping_add(n), Ordering::Release);
        n
    }
}

#[derive(Default)]
struct Stats {
    callbacks: AtomicU64,
    underruns: AtomicU64,
    xruns: AtomicU64,
    errors: AtomicU64,
    lat_min_us: AtomicU64,
    lat_max_us: AtomicU64,
    lat_sum_us: AtomicU64,
    cb_max_us: AtomicU64,
    frames: AtomicU64,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = Path::new(&args[1]);
    let seconds: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    let want_frames: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);

    let host = cpal::default_host();
    let device = host.default_output_device().expect("no output device");
    println!("host {:?}, device {:?}", host.id(), device.id().map(|i| i.to_string()));
    let supported = device.default_output_config().expect("config");
    println!("default config: {supported:?}");
    let mut config: cpal::StreamConfig = supported.clone().into();
    if want_frames > 0 {
        config.buffer_size = BufferSize::Fixed(want_frames);
    }
    println!("using {config:?}");
    assert!(matches!(supported.sample_format(), SampleFormat::F32), "this prototype handles f32 devices only");
    let (rate, channels) = (config.sample_rate, usize::from(config.channels));

    // Decoder thread: decode, resample (linear) and remix to the device format, fill a bounded queue.
    let queue = Arc::new(Ring::new(rate as usize * channels / 2));
    let stop = Arc::new(AtomicBool::new(false));
    let cap = queue.data.len();
    let (q2, stop2, p) = (queue.clone(), stop.clone(), path.to_path_buf());
    let t_decode = std::thread::spawn(move || {
        let mut decoded_frames = 0u64;
        let t = Instant::now();
        while !stop2.load(Ordering::Relaxed) {
            let mut dec = Decoder::open(&p).expect("open");
            let ratio = f64::from(dec.rate) / f64::from(rate);
            let src_ch = dec.channels;
            let mut carry: Vec<f32> = Vec::new();
            let mut pos = 0.0f64;
            while let Some(chunk) = dec.next_chunk().expect("chunk") {
                carry.extend_from_slice(chunk);
                decoded_frames += (chunk.len() / src_ch) as u64;
                let frames = carry.len() / src_ch;
                let mut out = Vec::new();
                while (pos as usize) + 1 < frames {
                    let i = pos as usize;
                    let f = (pos - i as f64) as f32;
                    for c in 0..channels {
                        let sc = c.min(src_ch - 1);
                        let a = carry[i * src_ch + sc];
                        let b = carry[(i + 1) * src_ch + sc];
                        out.push(a + (b - a) * f);
                    }
                    pos += ratio;
                }
                let used = (pos as usize).min(frames);
                carry.drain(..used * src_ch);
                pos -= used as f64;
                loop {
                    if stop2.load(Ordering::Relaxed) {
                        return (decoded_frames, t.elapsed());
                    }
                    if q2.space() >= out.len() {
                        q2.push_all(&out);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
        (decoded_frames, t.elapsed())
    });
    // Pre-roll so the first callbacks do not count as underruns.
    while queue.len() < cap / 2 {
        std::thread::sleep(Duration::from_millis(5));
    }

    let stats = Arc::new(Stats { lat_min_us: AtomicU64::new(u64::MAX), ..Stats::default() });
    let (s_cb, s_err, q_cb) = (stats.clone(), stats.clone(), queue.clone());
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], info: &OutputCallbackInfo| {
                let t0 = Instant::now();
                let ts = info.timestamp();
                let lat = ts.playback.duration_since(ts.callback).as_micros() as u64;
                s_cb.lat_min_us.fetch_min(lat, Ordering::Relaxed);
                s_cb.lat_max_us.fetch_max(lat, Ordering::Relaxed);
                s_cb.lat_sum_us.fetch_add(lat, Ordering::Relaxed);
                s_cb.callbacks.fetch_add(1, Ordering::Relaxed);
                s_cb.frames.fetch_add((data.len() / channels) as u64, Ordering::Relaxed);
                let filled = q_cb.pop_into(data);
                if filled < data.len() {
                    data[filled..].fill(0.0);
                    s_cb.underruns.fetch_add(1, Ordering::Relaxed);
                }
                s_cb.cb_max_us.fetch_max(t0.elapsed().as_micros() as u64, Ordering::Relaxed);
            },
            move |err| {
                s_err.errors.fetch_add(1, Ordering::Relaxed);
                if matches!(err.kind(), cpal::ErrorKind::Xrun) {
                    s_err.xruns.fetch_add(1, Ordering::Relaxed);
                } else {
                    eprintln!("stream error: {err}");
                }
            },
            None,
        )
        .expect("stream");
    stream.play().expect("play");
    let start = Instant::now();
    while start.elapsed().as_secs() < seconds {
        std::thread::sleep(Duration::from_millis(500));
    }
    drop(stream);
    stop.store(true, Ordering::Relaxed);
    let (decoded, dt) = t_decode.join().expect("decoder thread");
    let n = stats.callbacks.load(Ordering::Relaxed).max(1);
    println!(
        "played {seconds}s: callbacks {n}, avg buffer {} frames, underruns {}, xrun errors {}, other errors {}",
        stats.frames.load(Ordering::Relaxed) / n,
        stats.underruns.load(Ordering::Relaxed),
        stats.xruns.load(Ordering::Relaxed),
        stats.errors.load(Ordering::Relaxed) - stats.xruns.load(Ordering::Relaxed),
    );
    println!(
        "output latency (callback to playback): min {:.1} ms, avg {:.1} ms, max {:.1} ms; longest callback {:.2} ms",
        stats.lat_min_us.load(Ordering::Relaxed) as f64 / 1000.0,
        stats.lat_sum_us.load(Ordering::Relaxed) as f64 / n as f64 / 1000.0,
        stats.lat_max_us.load(Ordering::Relaxed) as f64 / 1000.0,
        stats.cb_max_us.load(Ordering::Relaxed) as f64 / 1000.0,
    );
    println!("decoder thread: {decoded} source frames in {:.2}s of wall time", dt.as_secs_f64());
}
