// SPDX-License-Identifier: Zlib

//! Payload, injection, alignment and signing. The format is in `docs/payload-spec.md`.

mod dpk;
#[cfg(feature = "export")]
mod template;
#[cfg(feature = "export")]
mod windows;

pub use dpk::{Kind, Manifest, Payload, PayloadError, Size, Versions, Window, write};
#[cfg(feature = "export")]
pub use template::{Target, Template, TemplateError, folder, home, seal};
#[cfg(feature = "export")]
pub use windows::{AppMeta, WindowsError, windows};
