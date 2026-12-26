// SPDX-License-Identifier: Zlib

//! Templates: the runtime, already compiled, that an app is put into.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

const SUMS: &str = "SHA256SUMS";
const DESCRIPTOR: &str = "template.toml";
const LICENSES: &str = "THIRD-PARTY-LICENSES.txt";

/// Largest file of a template, so that a small download cannot fill the memory.
const MAX_FILE: u64 = 256 * 1024 * 1024;

/// The key that signs the published templates. Its secret half is not in the repository.
pub const TEMPLATES_KEY: &[u8; 32] = include_bytes!("../assets/templates.pub");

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
    /// The list of hashes was not signed with the expected key.
    #[error("the template is not signed by Dryn")]
    Signature,
    /// It cannot hold this app.
    #[error("the template is for another version of Dryn: {0}")]
    Version(String),
}

/// What an app is exported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// A Windows `.exe` for 64-bit Intel and AMD processors.
    WindowsX64,
    /// A Linux program for 64-bit Intel and AMD processors.
    LinuxX64,
}

impl Target {
    /// Its name in templates.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::WindowsX64 => "windows-x64",
            Self::LinuxX64 => "linux-x64",
        }
    }

    /// The executable of its template.
    fn executable(self) -> &'static str {
        match self {
            Self::WindowsX64 => "base/app.exe",
            Self::LinuxX64 => "base/app",
        }
    }

    /// Everything in its published template, and nothing else.
    fn files(self) -> [&'static str; 4] {
        [SUMS, LICENSES, self.executable(), DESCRIPTOR]
    }
}

/// The folder of Dryn for this user: `DRYN_HOME`, or `.dryn` in their own folder.
#[must_use]
pub fn home() -> Option<PathBuf> {
    let set = std::env::var_os("DRYN_HOME").filter(|v| !v.is_empty());
    set.map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".dryn")))
}

fn name(target: Target) -> String {
    let version = env!("CARGO_PKG_VERSION");
    format!("template-{version}-{}-release", target.name())
}

/// The folder of a template inside [`home`].
#[must_use]
pub fn folder(home: &Path, target: Target) -> PathBuf {
    home.join("templates").join(name(target))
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
    let executable_name = target.executable();
    let descriptor = format!(
        "dryn_runtime = \"{}\"\ntarget = \"{}\"\nprofile = \"release\"\n\
         payload_mode = \"overlay\"\npayload_path = \"{}\"\n\
         bytecode_versions = [{bytecode_version}]\nformat_major = 1\n",
        env!("CARGO_PKG_VERSION"),
        target.name(),
        executable_name.trim_start_matches("base/")
    );
    std::fs::create_dir_all(folder.join("base"))?;
    let mut sums = String::new();
    for (name, bytes) in [
        (LICENSES, licenses.as_bytes()),
        (executable_name, executable),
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
    let name = name(target);
    let encoder = zstd::Encoder::new(Vec::new(), 19)?;
    let mut tar = tar::Builder::new(encoder);
    for file in target.files() {
        let bytes = std::fs::read(folder.join(file))?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        tar.append_data(&mut header, format!("{name}/{file}"), bytes.as_slice())?;
    }
    let bytes = tar.into_inner()?.finish()?;
    Ok((archive_name(target), bytes))
}

/// The name that [`archive`] gives to a template.
#[must_use]
pub fn archive_name(target: Target) -> String {
    format!("dryn-{}.tar.zst", name(target))
}

/// What a version publishes about one template.
#[derive(Debug, Clone, Copy)]
pub struct Published<'a> {
    /// The list of hashes, as `sha256sum` writes it.
    pub sums: &'a [u8],
    /// The Ed25519 signature of that list.
    pub signature: &'a [u8],
    /// The template, as [`archive`] makes it.
    pub archive: &'a [u8],
}

/// Puts a published template where [`Template::load`] finds it, if it was signed with `key`.
///
/// # Errors
///
/// Returns a [`TemplateError`] if it is not signed, is damaged or cannot be written. Then nothing
/// is left behind.
pub fn install(
    home: &Path,
    target: Target,
    key: &[u8],
    published: Published<'_>,
) -> Result<(), TemplateError> {
    use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
    // Nothing is looked at before this.
    UnparsedPublicKey::new(&ED25519, key)
        .verify(published.sums, published.signature)
        .map_err(|_| TemplateError::Signature)?;
    // The name has the version, so an old template cannot take the place of a new one.
    let archive = archive_name(target);
    let damaged = || TemplateError::Damaged(archive.clone());
    let sums = std::str::from_utf8(published.sums).map_err(|_| damaged())?;
    if expected(sums, &archive) != Some(sum(published.archive).as_str()) {
        return Err(damaged());
    }
    let files = unpack(target, published.archive).map_err(|_| damaged())?;

    let place = folder(home, target);
    let temporary = place.with_extension(format!("tmp{}", std::process::id()));
    let written = std::fs::create_dir_all(temporary.join("base"))
        .and_then(|()| {
            files
                .iter()
                .try_for_each(|(name, bytes)| std::fs::write(temporary.join(name), bytes))
        })
        .and_then(|()| std::fs::rename(&temporary, &place));
    written.map_err(|error| {
        // It may not exist.
        let _ = std::fs::remove_dir_all(&temporary);
        TemplateError::Io { path: place, error }
    })
}

/// The files of a published template. Names never become paths: only the known ones pass.
fn unpack(target: Target, archive: &[u8]) -> io::Result<Vec<(&'static str, Vec<u8>)>> {
    let folder = name(target);
    let mut files = Vec::new();
    for entry in tar::Archive::new(zstd::Decoder::new(archive)?).entries()? {
        let entry = entry?;
        let path = entry.path_bytes().into_owned();
        let known = target
            .files()
            .into_iter()
            .find(|file| format!("{folder}/{file}").as_bytes() == path)
            .filter(|file| files.iter().all(|(name, _)| name != file));
        let Some(known) = known.filter(|_| entry.header().entry_type().is_file()) else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        if entry.size() > MAX_FILE {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        let mut bytes = Vec::new();
        entry.take(MAX_FILE).read_to_end(&mut bytes)?;
        files.push((known, bytes));
    }
    if files.len() == target.files().len() {
        Ok(files)
    } else {
        Err(io::ErrorKind::UnexpectedEof.into())
    }
}

/// The hash of a file in a list of `sha256sum`.
fn expected<'a>(sums: &'a str, file: &str) -> Option<&'a str> {
    sums.lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(hash, name)| (name == file).then_some(hash))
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
            let bytes = read(folder.join(name))?;
            if expected(&sums, name) == Some(sum(&bytes).as_str()) {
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
    fn only_a_signed_template_is_installed() {
        use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
        let home = std::env::temp_dir().join(format!("dryn-install-{}", std::process::id()));
        let target = Target::WindowsX64;
        let author = home.join("author");
        seal(&folder(&author, target), target, 1, b"MZ", "MIT").unwrap();
        let (name, bytes) = archive(&author, target).unwrap();
        let keys = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let key = keys.public_key().as_ref();
        let user = home.join("user");
        let put = |key: &[u8], sums: &str, signed: &str, archive: &[u8]| {
            let signature = keys.sign(signed.as_bytes());
            let published = Published {
                sums: sums.as_bytes(),
                signature: signature.as_ref(),
                archive,
            };
            install(&user, target, key, published)
        };
        let list = |bytes: &[u8]| format!("{}  {name}\n", sum(bytes));
        let good = list(&bytes);

        // Signed by somebody else, or another list.
        let other = put(TEMPLATES_KEY, &good, &good, &bytes);
        assert!(matches!(other, Err(TemplateError::Signature)));
        let changed = put(key, &list(b"x"), &good, b"x");
        assert!(matches!(changed, Err(TemplateError::Signature)));
        // Signed, but it is another file, a template of another version or not a template.
        let old = good.replace("template-", "template-9");
        for (sums, archive) in [(&good, &bytes[1..]), (&old, &bytes), (&list(b"x"), b"x")] {
            let result = put(key, sums, sums, archive);
            assert!(matches!(result, Err(TemplateError::Damaged(_))), "{sums}");
        }
        assert!(!user.exists());

        put(key, &good, &good, &bytes).unwrap();
        let place = folder(&user, target);
        assert_eq!(Template::load(&place, target, 1).unwrap().executable, b"MZ");
        assert_eq!(
            std::fs::read_dir(user.join("templates")).unwrap().count(),
            1
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_template_has_only_its_own_files() {
        let target = Target::WindowsX64;
        let folder = name(target);
        let pack = |names: &[String]| {
            let mut tar = tar::Builder::new(zstd::Encoder::new(Vec::new(), 1).unwrap());
            for name in names {
                let mut header = tar::Header::new_gnu();
                // Written by hand: the library refuses names such as `..`.
                header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
                header.set_size(1);
                header.set_cksum();
                tar.append(&header, &b"x"[..]).unwrap();
            }
            tar.into_inner().unwrap().finish().unwrap()
        };
        let all = target
            .files()
            .map(|file| format!("{folder}/{file}"))
            .to_vec();
        assert_eq!(unpack(target, &pack(&all)).unwrap().len(), 4);
        assert!(unpack(target, &pack(&all[1..])).is_err());
        for extra in ["../evil", "/evil", "C:/evil", &all[0]] {
            let names = [&all[..], &[extra.to_owned()]].concat();
            assert!(unpack(target, &pack(&names)).is_err(), "{extra}");
        }
    }

    #[test]
    fn the_key_of_dryn_reads_what_openssl_signs() {
        let key = aws_lc_rs::signature::UnparsedPublicKey::new(
            &aws_lc_rs::signature::ED25519,
            TEMPLATES_KEY,
        );
        let signature = include_bytes!("../tests/openssl.sig");
        assert!(key.verify(b"Dryn templates\n", signature).is_ok());
    }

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
