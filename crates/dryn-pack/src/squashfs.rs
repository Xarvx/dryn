// SPDX-License-Identifier: Zlib

//! The image of an `.AppImage`: a `SquashFS` 4.0 with a few files in one folder. Nothing in it is
//! compressed, so the same files always give the same bytes and every tool can read them.
//!
//! The format is explained in <https://dr-emann.github.io/squashfs/>.

use std::collections::BTreeMap;

const HEADER: usize = 96;
/// Most bytes in a block of a file, and its logarithm.
const BLOCK: usize = 1 << BLOCK_LOG;
const BLOCK_LOG: u16 = 17;
/// Most bytes in a table. They could have more parts, but nothing here needs them.
const TABLE: usize = 8 * 1024;
/// Says that a block of a file, or a table, is not compressed.
const RAW_BLOCK: u32 = 1 << 24;
const RAW_TABLE: u16 = 1 << 15;
/// The kinds of nodes.
const FOLDER: u16 = 1;
const FILE: u16 = 2;
/// The place of a table that is not there.
const NONE: u64 = u64::MAX;

fn shorts(out: &mut Vec<u8>, numbers: &[u16]) {
    out.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
}

fn words(out: &mut Vec<u8>, numbers: &[u32]) {
    out.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
}

/// Adds a table and returns where it is.
#[allow(clippy::cast_possible_truncation)] // It fits, or `image` gives nothing.
fn table(out: &mut Vec<u8>, content: &[u8]) -> u64 {
    let place = out.len() as u64;
    shorts(out, &[content.len() as u16 | RAW_TABLE]);
    out.extend(content);
    place
}

/// An image with these files, each with its permissions and its bytes. There is none if they do
/// not fit in its tables.
#[allow(clippy::cast_possible_truncation)] // What does not fit is looked for at the end.
pub(crate) fn image(files: &BTreeMap<&str, (u16, &[u8])>) -> Option<Vec<u8>> {
    let count = files.len() as u32;
    let mut out = vec![0; HEADER];
    // Each file has a node, with what is known about it, and a name that says where its node is.
    let (mut nodes, mut names) = (Vec::new(), Vec::new());
    // How many names follow the first, the part of the table of their nodes, and the first number.
    words(&mut names, &[count.checked_sub(1)?, 0, 1]);
    let mut places = BTreeMap::new();
    for (number, (name, (mode, bytes))) in (1..).zip(files) {
        shorts(&mut names, &[nodes.len() as u16, number as u16 - 1, FILE]);
        shorts(&mut names, &[name.len().checked_sub(1)? as u16]);
        names.extend(name.as_bytes());
        // Equal files share their bytes.
        let place = *places.entry(*bytes).or_insert_with(|| {
            out.extend(*bytes);
            out.len() - bytes.len()
        });
        shorts(&mut nodes, &[FILE, *mode, 0, 0]);
        words(&mut nodes, &[0, number, place as u32]);
        // It does not share its last block with other files.
        words(&mut nodes, &[u32::MAX, 0, bytes.len() as u32]);
        for block in bytes.chunks(BLOCK) {
            words(&mut nodes, &[block.len() as u32 | RAW_BLOCK]);
        }
    }
    let root = nodes.len() as u64;
    shorts(&mut nodes, &[FOLDER, 0o755, 0, 0]);
    words(&mut nodes, &[0, count + 1, 0, 2]);
    // The format counts three bytes more.
    shorts(&mut nodes, &[names.len() as u16 + 3, 0]);
    words(&mut nodes, &[count + 2]);

    let nodes_at = table(&mut out, &nodes);
    let names_at = table(&mut out, &names);
    // The table of shared blocks is empty, but 7-Zip needs its place to know where the names end.
    let shared_at = out.len() as u64;
    // Everything belongs to the administrator, who is number 0.
    let owner = table(&mut out, &[0; 4]);
    let owners = out.len() as u64;
    out.extend(owner.to_le_bytes());
    let used = out.len() as u64;

    let mut header = b"hsqs".to_vec();
    words(&mut header, &[count + 1, 0, BLOCK as u32, 0]);
    // The compression would be gzip, which every tool has. The third number says that nothing is
    // compressed and what is missing. There is one owner, and the version is 4.0.
    shorts(&mut header, &[1, BLOCK_LOG, 0x0a1b, 1, 4, 0]);
    for place in [root, used, owners, NONE] {
        header.extend(place.to_le_bytes());
    }
    for place in [nodes_at, names_at, shared_at, NONE] {
        header.extend(place.to_le_bytes());
    }
    out[..HEADER].copy_from_slice(&header);
    out.resize(out.len().next_multiple_of(4096), 0);
    let fits = nodes.len().max(names.len()) <= TABLE && u32::try_from(used).is_ok();
    fits.then_some(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn an_image_has_its_files_and_does_not_change() {
        let large = vec![7; BLOCK + 1];
        let files = BTreeMap::from([
            ("start", (0o755, &b"#!/bin/sh\n"[..])),
            ("large", (0o644, &large)),
            (".again", (0o644, &large)),
        ]);
        let image = image(&files).unwrap();
        assert_eq!(image.len() % 4096, 0);
        // The large file is there only once.
        assert!(image.len() < 2 * BLOCK);
        // `.github/try-linux.sh` opens an image with the tools of Linux. If this one changes,
        // look at that too.
        assert_eq!(blake3::hash(&image).to_hex()[..16], *"5123597427d7ab16");
    }

    #[test]
    fn what_does_not_fit_gives_no_image() {
        let long = "x".repeat(TABLE);
        assert!(image(&BTreeMap::from([(long.as_str(), (0o644, &b""[..]))])).is_none());
        assert!(image(&BTreeMap::new()).is_none());
    }
}
