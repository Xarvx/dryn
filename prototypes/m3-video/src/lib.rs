// SPDX-License-Identifier: Zlib

//! Prototype M-3 helpers: Media Foundation startup and a few attribute shortcuts.

use windows::Win32::Media::MediaFoundation::{IMFAttributes, MFStartup, MFCreateAttributes, MFSTARTUP_FULL};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::core::{GUID, Result};

/// `MF_VERSION` (SDK version 2, API version 0x70).
pub const MF_VERSION: u32 = 0x0002_0070;

/// Initialises COM and Media Foundation for the current process.
pub fn startup() -> Result<()> {
    // SAFETY: plain initialisation calls with valid arguments, once per process.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL)
    }
}

/// Packs two `u32` values the way `MFSetAttributeSize` does.
pub fn pack(a: u32, b: u32) -> u64 {
    (u64::from(a) << 32) | u64::from(b)
}

/// Creates an empty attribute store.
pub fn attributes() -> Result<IMFAttributes> {
    let mut a = None;
    // SAFETY: `a` is a valid out pointer.
    unsafe { MFCreateAttributes(&mut a, 4)? };
    a.ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))
}

/// Subtype GUID helper kept for readability in the binaries.
pub fn same(a: &GUID, b: &GUID) -> bool {
    a == b
}
