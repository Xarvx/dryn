// SPDX-License-Identifier: Zlib

//! Payload, injection, alignment and signing. The format is in `docs/payload-spec.md`.

mod dpk;
#[cfg(feature = "export")]
mod icon;
#[cfg(feature = "export")]
mod linux;
#[cfg(feature = "export")]
mod squashfs;
#[cfg(feature = "export")]
mod template;
#[cfg(feature = "export")]
mod windows;

pub use dpk::{Kind, Manifest, Payload, PayloadError, Size, Versions, Window, write};
#[cfg(feature = "export")]
pub use icon::{Icon, IconError, MAX_SIDE, MIN_SIDE};
#[cfg(feature = "export")]
pub use linux::appimage;
#[cfg(feature = "export")]
pub use template::{
    Published, TEMPLATES_KEY, Target, Template, TemplateError, archive, archive_name, folder, home,
    install, seal,
};
#[cfg(feature = "export")]
pub use windows::windows;

/// Why an app cannot be exported.
#[cfg(feature = "export")]
#[derive(Debug, thiserror::Error)]
#[error("cannot prepare the app: {0}")]
pub struct ExportError(String);

/// What a system shows about an app.
#[cfg(feature = "export")]
#[derive(Debug, Clone, Copy)]
pub struct AppMeta<'a> {
    /// What the app is.
    pub app: &'a Manifest,
    /// Its icon.
    pub icon: &'a Icon,
}

/// Adds a payload to a program. It ends at a multiple of 8, where the signature of Windows and the
/// list of sections of Linux have to start.
#[cfg(feature = "export")]
fn append(program: &mut Vec<u8>, payload: &[u8]) {
    let end = (program.len() + payload.len()).next_multiple_of(8);
    program.resize(end - payload.len(), 0);
    program.extend(payload);
}
