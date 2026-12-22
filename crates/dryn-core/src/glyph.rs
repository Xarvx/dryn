// SPDX-License-Identifier: Zlib

//! The picture of one glyph, made by the text engine and drawn by the renderer.

use std::sync::atomic::{AtomicU64, Ordering};

/// How much each pixel of a glyph is covered, 0 to 255, row by row.
#[derive(Debug)]
pub struct GlyphImage {
    id: u64,
    width: u32,
    height: u32,
    coverage: Vec<u8>,
}

impl GlyphImage {
    /// Returns `None` if `coverage` does not have `width * height` bytes, or is empty.
    #[must_use]
    pub fn new(width: u32, height: u32, coverage: Vec<u8>) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let size = u64::from(width) * u64::from(height);
        (size > 0 && u64::try_from(coverage.len()) == Ok(size)).then(|| Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            coverage,
        })
    }

    /// Different for every image, so a renderer can cache by it.
    #[must_use]
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// `width * height` bytes.
    #[must_use]
    pub fn coverage(&self) -> &[u8] {
        &self.coverage
    }
}
