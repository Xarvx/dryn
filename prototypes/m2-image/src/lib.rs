// SPDX-License-Identifier: Zlib

//! Prototype M-2: reduced JPEG decoding, off the UI thread, with a memory-budgeted cache.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use zune_core::bytestream::ZCursor;
use zune_core::options::JpegScale;
use zune_jpeg::JpegDecoder;

/// Allocator wrapper that tracks live and peak bytes. Install it in a binary with `#[global_allocator]`.
pub struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

/// Bytes currently allocated.
#[must_use]
pub fn live_bytes() -> usize {
    LIVE.load(Ordering::Relaxed)
}
/// Highest value of live bytes since the last reset.
#[must_use]
pub fn peak_bytes() -> usize {
    PEAK.load(Ordering::Relaxed)
}
/// Resets the peak to the current live value.
pub fn reset_peak() {
    PEAK.store(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
}

// SAFETY: forwards every call to the system allocator and only adds counters.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if new >= l.size() {
            let now = LIVE.fetch_add(new - l.size(), Ordering::Relaxed) + new - l.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        } else {
            LIVE.fetch_sub(l.size() - new, Ordering::Relaxed);
        }
        unsafe { System.realloc(p, l, new) }
    }
}

/// A decoded RGB image.
#[derive(Debug, Clone)]
pub struct Rgb {
    /// Width in pixels.
    pub w: usize,
    /// Height in pixels.
    pub h: usize,
    /// `w * h * 3` bytes.
    pub data: Vec<u8>,
}

/// Picks the smallest reduction (1/8 to 7/8) whose output still covers `target_w` pixels of width.
/// `None` means the image is too small to reduce and must be decoded at full size.
#[must_use]
pub fn pick_scale(width: usize, target_w: usize) -> Option<JpegScale> {
    let all = [
        JpegScale::Eighth,
        JpegScale::Quarter,
        JpegScale::ThreeEighths,
        JpegScale::Half,
        JpegScale::FiveEighths,
        JpegScale::ThreeQuarters,
        JpegScale::SevenEighths,
    ];
    all.into_iter().find(|s| (width * s.numerator()).div_ceil(s.denominator()) >= target_w)
}

/// Decodes with the reduced IDCT (or at full size when no reduction fits).
///
/// # Errors
///
/// Returns a message on a decode error.
pub fn decode_reduced(bytes: &[u8], target_w: usize) -> Result<Rgb, String> {
    let mut d = JpegDecoder::new(ZCursor::new(bytes));
    d.decode_headers().map_err(|e| format!("{e:?}"))?;
    let info = d.info().ok_or("no info")?;
    let Some(scale) = pick_scale(usize::from(info.width), target_w) else {
        return decode_full(bytes);
    };
    let (w, h) = d.scaled_dimensions(scale).ok_or("no dims")?;
    let mut data = vec![0u8; d.scaled_output_buffer_size(scale).ok_or("no size")?];
    d.decode_scaled_into(scale, &mut data).map_err(|e| format!("{e:?}"))?;
    Ok(Rgb { w, h, data })
}

/// Decodes at full size (baseline for comparison).
///
/// # Errors
///
/// Returns a message on a decode error.
pub fn decode_full(bytes: &[u8]) -> Result<Rgb, String> {
    let mut d = JpegDecoder::new(ZCursor::new(bytes));
    let data = d.decode().map_err(|e| format!("{e:?}"))?;
    let info = d.info().ok_or("no info")?;
    Ok(Rgb { w: usize::from(info.width), h: usize::from(info.height), data })
}

/// LRU cache with a byte budget.
pub struct Cache {
    budget: usize,
    used: usize,
    tick: u64,
    items: HashMap<String, (u64, Rgb)>,
}

impl Cache {
    /// Creates a cache that keeps at most `budget` bytes of pixels.
    #[must_use]
    pub fn new(budget: usize) -> Self {
        Self { budget, used: 0, tick: 0, items: HashMap::new() }
    }

    /// Returns a cached image and marks it as recently used.
    pub fn get(&mut self, key: &str) -> Option<&Rgb> {
        self.tick += 1;
        let t = self.tick;
        self.items.get_mut(key).map(|e| {
            e.0 = t;
            &e.1
        })
    }

    /// Inserts an image, evicting the least recently used entries until it fits.
    pub fn insert(&mut self, key: String, img: Rgb) {
        let size = img.data.len();
        if size > self.budget {
            return;
        }
        if let Some((_, old)) = self.items.remove(&key) {
            self.used -= old.data.len();
        }
        while self.used + size > self.budget {
            let Some(oldest) = self.items.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| k.clone()) else { break };
            if let Some((_, old)) = self.items.remove(&oldest) {
                self.used -= old.data.len();
            }
        }
        self.tick += 1;
        self.used += size;
        self.items.insert(key, (self.tick, img));
    }

    /// Bytes of pixels held.
    #[must_use]
    pub fn used(&self) -> usize {
        self.used
    }

    /// Number of images held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True when empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
