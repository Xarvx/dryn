// SPDX-License-Identifier: Zlib

//! The `.dpk` file: header, sections, index and trailer.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use dryn_core::ReadAt;
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 8] = b"DRYNPAK\0";
const MAGIC_END: &[u8; 8] = b"DRYNEND\0";
const FORMAT_MAJOR: u16 = 1;
const FORMAT_MINOR: u16 = 0;
const HEADER: usize = 64;
const TRAILER: usize = 32;
/// The start of an entry that is not compressed, so that it can be mapped to memory.
const ALIGNMENT: usize = 4096;
/// Fixed, because another level gives other bytes.
const LEVEL: i32 = 19;
/// The index and the manifest are read before there are limits, so they have this one.
const MAX_TABLE: u64 = 16 * 1024 * 1024;
const MANIFEST: &str = "manifest";

/// Why an app cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum PayloadError {
    /// The system could not read it.
    #[error("cannot read the app: {0}")]
    Io(#[from] io::Error),
    /// There is no payload.
    #[error("there is no app in this file")]
    Missing,
    /// It is not what was written.
    #[error("the app is damaged ({0}); get it again")]
    Damaged(&'static str),
    /// It was made for another version.
    #[error("the app needs another version of Dryn ({0}); export it again")]
    Version(String),
    /// Something is larger than its limit.
    #[error("`{0}` is larger than the app allows")]
    TooLarge(String),
}

use PayloadError::Damaged;

/// What an entry is. The file keeps them in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// What the app is.
    Manifest,
    /// Compiled code.
    Bytecode,
    /// An image, a font, a sound...
    Asset,
    /// Something from a later version.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Codec {
    None,
    Zstd,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    name: String,
    kind: Kind,
    offset: u64,
    stored_len: u64,
    raw_len: u64,
    codec: Codec,
    #[serde(with = "serde_hash")]
    hash: [u8; 32],
}

/// A hash as CBOR bytes instead of a list of numbers.
mod serde_hash {
    use serde::de::Error;
    use serde::{Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(hash: &[u8; 32], to: S) -> Result<S::Ok, S::Error> {
        to.serialize_bytes(hash)
    }

    pub(super) fn deserialize<'d, D: Deserializer<'d>>(from: D) -> Result<[u8; 32], D::Error> {
        struct Bytes;
        impl serde::de::Visitor<'_> for Bytes {
            type Value = [u8; 32];
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("32 bytes")
            }
            fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<[u8; 32], E> {
                bytes
                    .try_into()
                    .map_err(|_| E::invalid_length(bytes.len(), &self))
            }
        }
        from.deserialize_bytes(Bytes)
    }
}

/// How the window of the app starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    /// Width in logical pixels.
    pub width: u32,
    /// Height in logical pixels.
    pub height: u32,
}

/// What the app is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Its identifier, such as `com.example.notes`.
    pub app_id: String,
    /// Its name in each language.
    pub name: BTreeMap<String, String>,
    /// Its version.
    pub version: String,
    /// The component or module that starts it.
    pub entry: String,
    /// The languages it speaks, as BCP 47 tags.
    pub languages: Vec<String>,
    /// The language it was written in.
    pub default_language: String,
    /// Its window. A console program has none.
    pub window: Option<Window>,
    /// Size that no entry may pass.
    pub limit: u64,
}

impl Manifest {
    /// The name in the language of the app, or in any other.
    #[must_use]
    pub fn title(&self) -> &str {
        self.name
            .get(&self.default_language)
            .or_else(|| self.name.values().next())
            .map_or(&self.app_id, |n| n)
    }
}

fn cbor<T: Serialize>(value: &T) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    ciborium::into_writer(value, &mut bytes).map_err(io::Error::other)?;
    Ok(bytes)
}

fn major_minor_patch() -> [u16; 3] {
    let mut parts = env!("CARGO_PKG_VERSION")
        .split(['.', '-'])
        .map(|part| part.parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

/// Whether an id is like `com.example.notes`. Systems use it as the name of files, among others.
fn valid_id(id: &str) -> bool {
    let valid = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphabetic())
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    id.len() <= 128 && id.contains('.') && id.split('.').all(valid)
}

/// Writes a payload. The same input always gives the same bytes. The limit of the manifest is
/// set to what the entries need.
///
/// # Errors
///
/// Returns an error if the id of the app is not like `com.example.notes`, or if a name repeats, is
/// not a plain path with `/`, or is the one of the manifest.
pub fn write(
    mut manifest: Manifest,
    bytecode_version: u16,
    entries: &[(Kind, &str, &[u8])],
) -> io::Result<Vec<u8>> {
    let wrong = |name: &str| io::Error::other(format!("`{name}` is not a valid name"));
    let id = &manifest.app_id;
    if !valid_id(id) {
        return Err(io::Error::other(format!(
            "`id = {id:?}` is not valid; write it like \"com.example.notes\", with letters without \
             accents, digits, `-` and `_`"
        )));
    }
    let mut names = BTreeSet::from([MANIFEST]);
    for (_, name, _) in entries {
        let plain = name
            .split('/')
            .all(|part| !matches!(part, "" | "." | "..") && !part.contains(['\\', ':', '\0']));
        if !plain || !names.insert(name) {
            return Err(wrong(name));
        }
    }
    let largest = entries.iter().map(|(_, _, bytes)| bytes.len()).max();
    manifest.limit = largest.unwrap_or(0) as u64;
    let manifest = cbor(&manifest)?;
    let mut all = vec![(Kind::Manifest, MANIFEST, manifest.as_slice())];
    all.extend(entries);
    all.sort_by_key(|(kind, name, _)| (*kind, *name));

    let mut out = vec![0; HEADER];
    let mut index = Vec::new();
    for (kind, name, raw) in all {
        // Images, sounds and fonts are already compressed.
        let (codec, stored) = if kind == Kind::Asset {
            out.resize(out.len().next_multiple_of(ALIGNMENT), 0);
            (Codec::None, raw.to_vec())
        } else {
            (Codec::Zstd, zstd::bulk::compress(raw, LEVEL)?)
        };
        index.push(Entry {
            name: name.to_owned(),
            kind,
            offset: out.len() as u64,
            stored_len: stored.len() as u64,
            raw_len: raw.len() as u64,
            codec,
            hash: *blake3::hash(raw).as_bytes(),
        });
        out.extend(stored);
    }
    index.sort_by(|a, b| a.name.cmp(&b.name));
    let index = cbor(&index)?;
    let start = out.len() as u64;

    let mut header = Vec::with_capacity(HEADER);
    header.extend(MAGIC);
    for number in [FORMAT_MAJOR, FORMAT_MINOR, bytecode_version] {
        header.extend(number.to_le_bytes());
    }
    header.extend(0_u32.to_le_bytes()); // No flags: no debug, signature or plugins.
    for number in major_minor_patch() {
        header.extend(number.to_le_bytes());
    }
    header.extend(start.to_le_bytes());
    header.extend((index.len() as u64).to_le_bytes());
    header.extend(&blake3::hash(&index).as_bytes()[..16]);
    out[..header.len()].copy_from_slice(&header);
    out.extend(index);

    let length = (out.len() + TRAILER) as u64;
    let mut trailer = Vec::with_capacity(TRAILER);
    trailer.extend(MAGIC_END);
    trailer.extend(length.to_le_bytes());
    trailer.extend(length.to_le_bytes());
    trailer.extend(crc32fast::hash(&trailer).to_le_bytes());
    trailer.resize(TRAILER, 0);
    out.extend(trailer);
    Ok(out)
}

/// The number of `N` bytes at `at`, which is always inside.
fn bytes<const N: usize>(from: &[u8], at: usize) -> [u8; N] {
    std::array::from_fn(|i| from[at + i])
}

/// Where the payload ends if something follows it: the signature of a Windows program, or the list
/// of sections that closes a Linux one.
fn end_inside(source: &dyn ReadAt) -> Option<u64> {
    let number = |at: u64| {
        let mut number = [0; 4];
        source.read_at(at, &mut number).ok()?;
        Some(u32::from_le_bytes(number))
    };
    let first = number(0)?;
    if first.to_le_bytes() == *b"\x7fELF" {
        // Of 64 bits, and with the smallest byte of each number first.
        let known = number(4)? & 0xffff == 0x0102;
        let list = u64::from(number(0x2c)?) << 32 | u64::from(number(0x28)?);
        return known.then_some(list);
    }
    if first & 0xffff != 0x5a4d {
        return None; // Not `MZ`.
    }
    let pe = u64::from(number(0x3c)?);
    if number(pe)? != 0x4550 {
        return None; // Not `PE`.
    }
    // The list of tables is 112 bytes into the header of 64-bit programs, and the one of
    // signatures is the fifth. Unlike the others, it says a place in the file.
    let table = pe + 24 + 112 + 4 * 8;
    let is_64_bit = number(pe + 24)? & 0xffff == 0x20b;
    Some(u64::from(number(table)?)).filter(|at| is_64_bit && *at != 0)
}

/// What a payload says about the program that can read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versions {
    /// Version of the format.
    pub format: [u16; 2],
    /// Version of the bytecode.
    pub bytecode: u16,
    /// The oldest runtime that works.
    pub runtime: [u16; 3],
}

/// The size of an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// In the file.
    pub stored: u64,
    /// Once it is read.
    pub raw: u64,
}

/// An open payload. Entries are read when they are needed.
pub struct Payload {
    source: Box<dyn ReadAt + Send + Sync>,
    /// Where the payload starts, and where its entries end.
    start: u64,
    end: u64,
    index: Vec<Entry>,
    manifest: Manifest,
    versions: Versions,
}

impl Payload {
    /// Finds the payload at the end of a file or of a program, and reads its index and its manifest.
    /// `bytecode_version` is the one that can run.
    ///
    /// # Errors
    ///
    /// Returns a [`PayloadError`] if there is none, or it is damaged or from another version.
    pub fn open(
        source: Box<dyn ReadAt + Send + Sync>,
        bytecode_version: u16,
    ) -> Result<Self, PayloadError> {
        let payload = Self::inspect(source)?;
        let Versions {
            bytecode, runtime, ..
        } = payload.versions;
        if runtime > major_minor_patch() {
            let [major, minor, patch] = runtime;
            return Err(PayloadError::Version(format!("{major}.{minor}.{patch}")));
        }
        if bytecode != bytecode_version {
            return Err(PayloadError::Version(format!("bytecode {bytecode}")));
        }
        Ok(payload)
    }

    /// Opens a payload to look at it, even if this version of Dryn cannot run it.
    ///
    /// # Errors
    ///
    /// Returns a [`PayloadError`] if there is none, it is damaged or its format is another.
    pub fn inspect(source: Box<dyn ReadAt + Send + Sync>) -> Result<Self, PayloadError> {
        let mut total = source.len()?;
        let trailer_at = |total: u64| {
            let at = total.checked_sub(TRAILER as u64);
            let mut trailer = [0; TRAILER];
            source.read_at(at.ok_or(PayloadError::Missing)?, &mut trailer)?;
            Ok::<_, PayloadError>(trailer)
        };
        let mut trailer = trailer_at(total)?;
        if !trailer.starts_with(MAGIC_END) {
            total = end_inside(&*source)
                .filter(|at| *at < total)
                .ok_or(PayloadError::Missing)?;
            trailer = trailer_at(total)?;
        }
        if !trailer.starts_with(MAGIC_END) {
            return Err(PayloadError::Missing);
        }
        if crc32fast::hash(&trailer[..24]) != u32::from_le_bytes(bytes(&trailer, 24)) {
            return Err(Damaged("trailer"));
        }
        let length = u64::from_le_bytes(bytes(&trailer, 16));
        let start = total.checked_sub(length).ok_or(Damaged("length"))?;
        if length < (HEADER + TRAILER) as u64 {
            return Err(Damaged("length"));
        }
        let mut header = [0; HEADER];
        source.read_at(start, &mut header)?;
        if !header.starts_with(MAGIC) {
            return Err(Damaged("header"));
        }
        let short = |at| u16::from_le_bytes(bytes(&header, at));
        if short(8) != FORMAT_MAJOR {
            return Err(PayloadError::Version(format!("format {}", short(8))));
        }
        let versions = Versions {
            format: [short(8), short(10)],
            bytecode: short(12),
            runtime: [short(18), short(20), short(22)],
        };

        let mut payload = Self {
            source,
            start,
            end: length - TRAILER as u64,
            index: Vec::new(),
            manifest: Manifest {
                app_id: String::new(),
                name: BTreeMap::new(),
                version: String::new(),
                entry: String::new(),
                languages: Vec::new(),
                default_language: String::new(),
                window: None,
                limit: MAX_TABLE,
            },
            versions,
        };
        let index_length = u64::from_le_bytes(bytes(&header, 32));
        if index_length > MAX_TABLE {
            return Err(PayloadError::TooLarge("index".to_owned()));
        }
        let index = payload.part(u64::from_le_bytes(bytes(&header, 24)), index_length)?;
        if blake3::hash(&index).as_bytes()[..16] != header[40..56] {
            return Err(Damaged("index"));
        }
        payload.index = ciborium::from_reader(index.as_slice()).map_err(|_| Damaged("index"))?;
        if !payload.index.is_sorted_by(|a, b| a.name < b.name) {
            return Err(Damaged("index"));
        }
        let manifest = payload.read(MANIFEST)?;
        payload.manifest =
            ciborium::from_reader(manifest.as_slice()).map_err(|_| Damaged("manifest"))?;
        Ok(payload)
    }

    /// Bytes of the payload, once it is known that they are inside.
    fn part(&self, offset: u64, length: u64) -> Result<Vec<u8>, PayloadError> {
        let inside = offset.checked_add(length).is_some_and(|e| e <= self.end);
        let size = usize::try_from(length).ok().filter(|_| inside);
        let mut part = vec![0; size.ok_or(Damaged("an entry is outside"))?];
        self.source.read_at(self.start + offset, &mut part)?;
        Ok(part)
    }

    /// What the app is.
    #[must_use]
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// What can read it.
    #[must_use]
    pub fn versions(&self) -> Versions {
        self.versions
    }

    /// The names of the entries, in order, and their sizes.
    pub fn entries(&self) -> impl Iterator<Item = (&str, Size)> {
        self.index.iter().map(|e| {
            let size = Size {
                stored: e.stored_len,
                raw: e.raw_len,
            };
            (e.name.as_str(), size)
        })
    }

    /// Reads an entry and checks it.
    ///
    /// # Errors
    ///
    /// Returns a [`PayloadError`] if it does not exist, is damaged or passes the limit.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, PayloadError> {
        let place = self.index.binary_search_by(|e| e.name.as_str().cmp(name));
        let entry = &self.index[place.map_err(|_| Damaged("something is missing"))?];
        // The manifest does not limit itself: it can be larger than a small app.
        let limit = if name == MANIFEST {
            MAX_TABLE
        } else {
            self.manifest.limit
        };
        if entry.raw_len > limit {
            return Err(PayloadError::TooLarge(name.to_owned()));
        }
        let size = usize::try_from(entry.raw_len).map_err(|_| Damaged("size"))?;
        let stored = self.part(entry.offset, entry.stored_len)?;
        let raw = match entry.codec {
            Codec::None => stored,
            // It never writes more than `size` bytes.
            Codec::Zstd => {
                zstd::bulk::decompress(&stored, size).map_err(|_| Damaged("compression"))?
            }
        };
        if raw.len() != size || blake3::hash(&raw) != entry.hash {
            return Err(Damaged("an entry has changed"));
        }
        Ok(raw)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn manifest() -> Manifest {
        Manifest {
            app_id: "com.example.notes".to_owned(),
            name: BTreeMap::from([
                ("en".to_owned(), "Notes".to_owned()),
                ("es".to_owned(), "Notas".to_owned()),
            ]),
            version: "0.1.0".to_owned(),
            entry: "main.Notes".to_owned(),
            languages: vec!["es".to_owned()],
            default_language: "es".to_owned(),
            window: Some(Window {
                width: 800,
                height: 600,
            }),
            limit: 0,
        }
    }

    fn example() -> Vec<u8> {
        let code = b"code ".repeat(100);
        let entries = [
            (Kind::Asset, "assets/z.png", b"picture".as_slice()),
            (Kind::Bytecode, "bytecode/app", &code),
            (Kind::Asset, "assets/a.png", b"other"),
        ];
        write(manifest(), 7, &entries).unwrap()
    }

    fn open(bytes: Vec<u8>) -> Result<Payload, PayloadError> {
        Payload::open(Box::new(bytes), 7)
    }

    #[test]
    fn what_is_written_is_read() {
        let bytes = example();
        assert_eq!(bytes, example());
        // At the end of another file, as in an executable.
        let after = [b"MZ executable".to_vec(), bytes.clone()].concat();
        for file in [bytes, after] {
            let payload = open(file).unwrap();
            let mut expected = manifest();
            expected.limit = 500;
            assert_eq!(payload.manifest(), &expected);
            assert_eq!(payload.manifest().title(), "Notas");
            let names = ["assets/a.png", "assets/z.png", "bytecode/app", "manifest"];
            assert!(payload.entries().map(|(n, _)| n).eq(names));
            assert_eq!(payload.read("bytecode/app").unwrap().len(), 500);
            assert_eq!(payload.read("assets/z.png").unwrap(), b"picture");
            let place = payload.index.iter().find(|e| e.name == "assets/z.png");
            assert_eq!(place.unwrap().offset % 4096, 0);
            assert!(matches!(payload.read("nothing"), Err(Damaged(_))));
        }
    }

    #[test]
    fn names_are_plain_paths() {
        for name in ["", "/a", "a/", "../a", "a/../b", "a\\b", "C:/a", "manifest"] {
            assert!(write(manifest(), 7, &[(Kind::Asset, name, b"")]).is_err());
        }
        let twice = [(Kind::Asset, "a", b"".as_slice()); 2];
        assert!(write(manifest(), 7, &twice).is_err());
    }

    /// The example with other bytes in the header.
    fn with_header(at: usize, bytes: &[u8]) -> Result<Payload, PayloadError> {
        let mut file = example();
        file[at..at + bytes.len()].copy_from_slice(bytes);
        open(file)
    }

    #[test]
    fn the_manifest_can_be_larger_than_the_app() {
        let small = write(manifest(), 7, &[(Kind::Bytecode, "bytecode/app", b"x")]);
        let payload = open(small.unwrap()).unwrap();
        assert_eq!(payload.manifest().limit, 1);
        assert!(payload.read(MANIFEST).unwrap().len() > 1);
        assert_eq!(payload.read("bytecode/app").unwrap(), b"x");
    }

    #[test]
    fn versions_are_checked() {
        let version = |r| matches!(r, Err(PayloadError::Version(_)));
        assert!(version(with_header(8, &[2])));
        // Something new, but compatible.
        assert!(with_header(10, &[9]).is_ok());
        assert!(version(with_header(12, &[8])));
        assert!(version(with_header(18, &[200])));
    }

    #[test]
    fn a_payload_of_another_version_can_be_inspected() {
        let mut file = example();
        file[12] = 8;
        let payload = Payload::inspect(Box::new(file)).unwrap();
        assert_eq!(payload.versions().bytecode, 8);
        assert_eq!(payload.manifest().version, "0.1.0");
    }

    #[test]
    fn a_signature_after_the_payload_is_skipped() {
        // The parts of a 64-bit Windows program that say where its signature is.
        let mut program = vec![0; 512];
        program[..2].copy_from_slice(b"MZ");
        program[0x3c] = 0x80;
        program[0x80..0x82].copy_from_slice(b"PE");
        program[0x98..0x9a].copy_from_slice(&0x20b_u16.to_le_bytes());
        let end = program.len() + example().len();
        let signed = |at: usize| {
            let mut program = program.clone();
            let at = u32::try_from(at).unwrap().to_le_bytes();
            program[0x128..0x12c].copy_from_slice(&at);
            [program, example(), b"signature".repeat(9)].concat()
        };
        let payload = open(signed(end)).unwrap();
        assert_eq!(payload.read("bytecode/app").unwrap().len(), 500);
        for wrong in [0, 5, end - 1, end + 1, end + 9999] {
            let error = open(signed(wrong));
            assert!(matches!(error, Err(PayloadError::Missing)), "{wrong}");
        }
    }

    #[test]
    fn damage_never_panics_nor_passes() {
        let good = example();
        assert!(matches!(open(Vec::new()), Err(PayloadError::Missing)));
        let read = |bytes: Vec<u8>| -> Result<Vec<Vec<u8>>, PayloadError> {
            let payload = open(bytes)?;
            let names: Vec<String> = payload.entries().map(|(n, _)| n.to_owned()).collect();
            names.iter().map(|n| payload.read(n)).collect()
        };
        let expected = read(good.clone()).unwrap();
        for cut in (0..good.len()).step_by(7) {
            assert!(read(good[..cut].to_vec()).is_err(), "cut at {cut}");
        }
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0xff;
            // What nobody reads, such as the filling, can change.
            if let Ok(entries) = read(bad) {
                assert!(entries == expected, "changed at {at}");
            }
        }
    }

    #[test]
    fn nothing_grows_past_the_limit() {
        // An index that asks for more than the manifest allows, with a good hash.
        let mut payload = open(example()).unwrap();
        payload.manifest.limit = 499;
        let error = payload.read("bytecode/app");
        assert!(matches!(error, Err(PayloadError::TooLarge(_))));
        // It says that it is smaller than it is.
        payload.index[2].raw_len = 10;
        assert!(matches!(payload.read("bytecode/app"), Err(Damaged(_))));
    }
}
