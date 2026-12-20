// SPDX-License-Identifier: Zlib

//! Prototype S2: append a payload overlay to a Windows executable and patch its icon and version info.
//!
//! Overlay layout, at the very end of the file: `payload | u64 len (LE) | u64 FNV-1a of payload (LE) | "DRYNPAY1"`.
//! The Windows loader ignores bytes after the last section, so the executable keeps running.

use editpe::{Image, VersionInfo, VersionStringTable};

const MAGIC: &[u8; 8] = b"DRYNPAY1";

/// FNV-1a 64-bit.
#[must_use]
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Metadata to write into the executable.
pub struct Meta<'a> {
    /// Path to a PNG or ICO file.
    pub icon: &'a str,
    /// Product name.
    pub product: &'a str,
    /// Company name.
    pub company: &'a str,
    /// File description.
    pub description: &'a str,
    /// Version as `(major, minor, patch, build)`.
    pub version: (u16, u16, u16, u16),
}

/// Appends the overlay. Any existing overlay is replaced first.
#[must_use]
pub fn with_overlay(exe: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = strip_overlay(exe).to_vec();
    out.extend_from_slice(payload);
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(&fnv1a(payload).to_le_bytes());
    out.extend_from_slice(MAGIC);
    out
}

/// Returns the executable bytes without a trailing overlay (or all bytes when there is none).
#[must_use]
pub fn strip_overlay(exe: &[u8]) -> &[u8] {
    match find_overlay(exe) {
        Some((start, _)) => &exe[..start],
        None => exe,
    }
}

/// Returns `(payload_start, payload)` when a valid overlay is present.
#[must_use]
pub fn find_overlay(exe: &[u8]) -> Option<(usize, &[u8])> {
    let n = exe.len();
    if n < 24 || &exe[n - 8..] != MAGIC {
        return None;
    }
    let len = usize::try_from(u64::from_le_bytes(exe[n - 24..n - 16].try_into().ok()?)).ok()?;
    let hash = u64::from_le_bytes(exe[n - 16..n - 8].try_into().ok()?);
    let start = n.checked_sub(24)?.checked_sub(len)?;
    let payload = &exe[start..start + len];
    (fnv1a(payload) == hash).then_some((start, payload))
}

/// Patches icon, version info and sets the overlay. Returns the new executable bytes.
///
/// # Errors
///
/// Returns a message if the executable cannot be parsed or patched.
pub fn patch(exe: &[u8], payload: &[u8], meta: &Meta<'_>) -> Result<Vec<u8>, String> {
    let base = strip_overlay(exe);
    let mut image = Image::parse(base.to_vec()).map_err(|e| format!("parse: {e}"))?;
    let mut res = image.resource_directory().cloned().unwrap_or_default();
    res.remove_main_icon().map_err(|e| format!("remove icon: {e}"))?;
    res.set_main_icon_file(meta.icon).map_err(|e| format!("icon: {e}"))?;
    let mut vi = VersionInfo::default();
    let (a, b, c, d) = meta.version;
    vi.info.file_version = editpe::types::VersionU32 { major: u32::from(a) << 16 | u32::from(b), minor: u32::from(c) << 16 | u32::from(d) };
    vi.info.product_version = vi.info.file_version;
    let mut table = VersionStringTable { key: "040904b0".to_owned(), ..VersionStringTable::default() };
    let ver = format!("{a}.{b}.{c}.{d}");
    for (k, v) in [
        ("CompanyName", meta.company),
        ("FileDescription", meta.description),
        ("FileVersion", ver.as_str()),
        ("ProductName", meta.product),
        ("ProductVersion", ver.as_str()),
    ] {
        table.strings.insert(k.to_owned(), v.to_owned());
    }
    vi.strings.push(table);
    vi.vars.push(editpe::types::VersionU16 { major: 0x0409, minor: 0x04b0 });
    res.set_version_info(&vi).map_err(|e| format!("version: {e}"))?;
    image.set_resource_directory(res).map_err(|e| format!("resources: {e}"))?;
    let mut bytes = Vec::new();
    image.write_writer(&mut bytes).map_err(|e| format!("write: {e}"))?;
    Ok(with_overlay(&bytes, payload))
}
