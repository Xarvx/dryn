// SPDX-License-Identifier: Zlib

//! Payload, injection, alignment and signing. The format is in `docs/payload-spec.md`.

mod dpk;
#[cfg(feature = "export")]
mod icon;
#[cfg(feature = "export")]
mod template;
#[cfg(feature = "export")]
mod windows;

pub use dpk::{Kind, Manifest, Payload, PayloadError, Size, Versions, Window, write};
#[cfg(feature = "export")]
pub use icon::{Icon, IconError, MAX_SIDE, MIN_SIDE};
#[cfg(feature = "export")]
pub use template::{
    Published, TEMPLATES_KEY, Target, Template, TemplateError, archive, archive_name, folder, home,
    install, seal,
};
#[cfg(feature = "export")]
pub use windows::{AppMeta, WindowsError, windows};
