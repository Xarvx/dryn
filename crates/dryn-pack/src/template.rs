// SPDX-License-Identifier: Zlib

//! Templates: the runtime, already compiled, that an app is put into.

use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const SUMS: &str = "SHA256SUMS";
const DESCRIPTOR: &str = "template.toml";
const LICENSES: &str = "THIRD-PARTY-LICENSES.txt";

/// Why a template cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    /// It is not in the cache.
    #[error("there is no template in {}", .0.display())]
    Missing(PathBuf),
    /// A file cannot be read.
    #[error("{}: {error}", .path.display())]
    Io {
        /// Which file.
        path: PathBuf,
        /// Why.
        error: io::Error,
    },
    /// A file is not the one that was published.
    #[error("the template is damaged: {0}")]
    Damaged(String),
    /// It cannot hold this app.
    #[error("the template is for another version of Dryn: {0}")]
    Version(String),
}

/// What an app is exported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A Windows `.exe` for 64-bit Intel and AMD processors.
    WindowsX64,
}

impl Target {
    /// Its name in templates.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::WindowsX64 => "windows-x64",
        }
    }
}

/// The folder of Dryn for this user: `DRYN_HOME`, or `.dryn` in their own folder.
#[must_use]
pub fn home() -> Option<PathBuf> {
    let set = std::env::var_os("DRYN_HOME").filter(|v| !v.is_empty());
    set.map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".dryn")))
}

/// The folder of a template inside [`home`].
#[must_use]
pub fn folder(home: &Path, target: Target) -> PathBuf {
    home.join("templates").join(format!(
        "template-{}-{}-release",
        env!("CARGO_PKG_VERSION"),
        target.name()
    ))
}

fn read(path: PathBuf) -> Result<Vec<u8>, TemplateError> {
    std::fs::read(&path).map_err(|error| TemplateError::Io { path, error })
}

fn sum(bytes: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            // Writing to a text cannot fail.
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// Writes a template: its executable, the licenses of what it contains, a descriptor and the
/// list of hashes.
///
/// # Errors
///
/// Returns an error if a file cannot be written.
pub fn seal(
    folder: &Path,
    target: Target,
    bytecode_version: u16,
    executable: &[u8],
    licenses: &str,
) -> io::Result<()> {
    let descriptor = format!(
        "dryn_runtime = \"{}\"\ntarget = \"{}\"\nprofile = \"release\"\n\
         payload_mode = \"overlay\"\npayload_path = \"app.exe\"\n\
         bytecode_versions = [{bytecode_version}]\nformat_major = 1\n",
        env!("CARGO_PKG_VERSION"),
        target.name()
    );
    std::fs::create_dir_all(folder.join("base"))?;
    let mut sums = String::new();
    for (name, bytes) in [
        (LICENSES, licenses.as_bytes()),
        ("base/app.exe", executable),
        (DESCRIPTOR, descriptor.as_bytes()),
    ] {
        std::fs::write(folder.join(name), bytes)?;
        sums.extend([&sum(bytes), "  ", name, "\n"]);
    }
    std::fs::write(folder.join(SUMS), sums)
}

/// A template as one file, to publish it: its name and its bytes. The same template always gives
/// the same bytes.
///
/// # Errors
///
/// Returns an error if a file cannot be read or compressed.
pub fn archive(home: &Path, target: Target) -> io::Result<(String, Vec<u8>)> {
    let folder = folder(home, target);
    let name = folder
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let encoder = zstd::Encoder::new(Vec::new(), 19)?;
    let mut tar = tar::Builder::new(encoder);
    for file in [SUMS, LICENSES, "base/app.exe", DESCRIPTOR] {
        let bytes = std::fs::read(folder.join(file))?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        tar.append_data(&mut header, format!("{name}/{file}"), bytes.as_slice())?;
    }
    let bytes = tar.into_inner()?.finish()?;
    Ok((format!("dryn-{name}.tar.zst"), bytes))
}

/// A template that has been checked.
#[derive(Debug)]
pub struct Template {
    /// The executable that takes the payload.
    pub executable: Vec<u8>,
    /// The licenses of what it contains.
    pub licenses: Vec<u8>,
}

impl Template {
    /// Reads a template and checks that it is whole and can hold the app.
    ///
    /// # Errors
    ///
    /// Returns a [`TemplateError`] that says what is wrong.
    pub fn load(
        folder: &Path,
        target: Target,
        bytecode_version: u16,
    ) -> Result<Self, TemplateError> {
        if !folder.is_dir() {
            return Err(TemplateError::Missing(folder.to_path_buf()));
        }
        let damaged = |what: &str| TemplateError::Damaged(what.to_owned());
        let sums = String::from_utf8(read(folder.join(SUMS))?).map_err(|_| damaged(SUMS))?;
        // Only what is in the list is used.
        let file = |name: &str| {
            let expected = sums
                .lines()
                .filter_map(|line| line.split_once("  "))
                .find_map(|(hash, file)| (file == name).then_some(hash));
            let bytes = read(folder.join(name))?;
            if expected == Some(sum(&bytes).as_str()) {
                Ok(bytes)
            } else {
                Err(damaged(name))
            }
        };
        let descriptor = String::from_utf8(file(DESCRIPTOR)?)
            .ok()
            .and_then(|text| text.parse::<toml_edit::DocumentMut>().ok())
            .ok_or_else(|| damaged(DESCRIPTOR))?;
        let text = |key: &str| descriptor.get(key).and_then(toml_edit::Item::as_str);
        if text("target") != Some(target.name()) || text("payload_mode") != Some("overlay") {
            return Err(damaged(DESCRIPTOR));
        }
        let runs = descriptor
            .get("bytecode_versions")
            .and_then(toml_edit::Item::as_array)
            .is_some_and(|a| {
                a.iter()
                    .any(|v| v.as_integer() == Some(bytecode_version.into()))
            });
        if !runs || text("dryn_runtime") != Some(env!("CARGO_PKG_VERSION")) {
            let version = text("dryn_runtime").unwrap_or("?");
            return Err(TemplateError::Version(version.to_owned()));
        }
        // Anything but a plain name could leave the folder.
        let name = text("payload_path")
            .filter(|n| !n.contains(['/', '\\', ':']) && *n != "..")
            .ok_or_else(|| damaged(DESCRIPTOR))?;
        Ok(Self {
            executable: file(&format!("base/{name}"))?,
            licenses: file(LICENSES)?,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_template_is_checked() {
        let home = std::env::temp_dir().join(format!("dryn-template-{}", std::process::id()));
        let place = folder(&home, Target::WindowsX64);
        let load = |version| Template::load(&place, Target::WindowsX64, version);
        assert!(matches!(load(1), Err(TemplateError::Missing(_))));
        seal(&place, Target::WindowsX64, 1, b"MZ", "MIT").unwrap();
        let template = load(1).unwrap();
        assert_eq!(template.executable, b"MZ");
        assert_eq!(template.licenses, b"MIT");
        assert!(matches!(load(2), Err(TemplateError::Version(_))));
        let (name, bytes) = archive(&home, Target::WindowsX64).unwrap();
        assert!(name.starts_with("dryn-template-") && name.ends_with("-release.tar.zst"));
        assert_eq!(archive(&home, Target::WindowsX64).unwrap().1, bytes);
        // What is inside is the same template.
        let files = zstd::Decoder::new(bytes.as_slice()).unwrap();
        tar::Archive::new(files)
            .unpack(home.join("again/templates"))
            .unwrap();
        let again = folder(&home.join("again"), Target::WindowsX64);
        assert!(Template::load(&again, Target::WindowsX64, 1).is_ok());
        std::fs::write(place.join("base/app.exe"), b"MX").unwrap();
        assert!(matches!(load(1), Err(TemplateError::Damaged(_))));
        std::fs::remove_dir_all(home).unwrap();
    }
}
