// SPDX-License-Identifier: Zlib

//! Prototype P1: one scene, two backends (CPU with `tiny-skia`, GPU with `wgpu`).

pub mod cpu;
pub mod gpu;
pub mod scene;

/// FNV-1a 64-bit hash of bytes, used to compare renders.
#[must_use]
pub fn hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Writes premultiplied RGBA bytes as a binary PPM (RGB, composited over white) for quick viewing.
///
/// # Errors
///
/// Returns an I/O error if the file cannot be written.
pub fn write_ppm(path: &str, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for px in rgba.chunks_exact(4) {
        let inv = 255 - u32::from(px[3]);
        for c in &px[..3] {
            out.push(u8::try_from((u32::from(*c) + inv).min(255)).unwrap_or(255));
        }
    }
    std::fs::write(path, out)
}

/// Which backend produced a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backend {
    /// GPU through `wgpu`, with the adapter name.
    Gpu(String),
    /// CPU through `tiny-skia`; the string says why the GPU was not used.
    Cpu(String),
}

/// Renders with the GPU and falls back to the CPU backend if the GPU cannot start.
///
/// # Errors
///
/// Returns a message only if the CPU backend also fails.
pub fn render_with_fallback(
    scene: &scene::Scene,
    force: Option<wgpu::Backends>,
) -> Result<(Vec<u8>, Backend), String> {
    match gpu::render(scene, force) {
        Ok((pixels, info)) => Ok((pixels, Backend::Gpu(format!("{} ({})", info.name, info.backend)))),
        Err(why) => Ok((cpu::render(scene)?, Backend::Cpu(why))),
    }
}
