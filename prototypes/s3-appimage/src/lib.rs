// SPDX-License-Identifier: Zlib

//! Prototype S3: rebuild an AppImage (ELF runtime + SquashFS image) with a new payload,
//! in pure Rust (no `mksquashfs`).

use std::io::{BufReader, Cursor};

use backhand::{FilesystemReader, FilesystemWriter, NodeHeader};

/// End of the ELF file proper (section header table end), where an AppImage type 2 image starts.
///
/// # Errors
///
/// Returns a message if the bytes are not a 64-bit little-endian ELF.
pub fn squashfs_offset(elf: &[u8]) -> Result<usize, String> {
    if elf.len() < 64 || &elf[..4] != b"\x7fELF" || elf[4] != 2 || elf[5] != 1 {
        return Err("not a 64-bit little-endian ELF".to_owned());
    }
    let shoff = u64::from_le_bytes(elf[0x28..0x30].try_into().map_err(|_| "short")?);
    let shentsize = u64::from(u16::from_le_bytes(elf[0x3a..0x3c].try_into().map_err(|_| "short")?));
    let shnum = u64::from(u16::from_le_bytes(elf[0x3c..0x3e].try_into().map_err(|_| "short")?));
    usize::try_from(shoff + shentsize * shnum).map_err(|e| e.to_string())
}

fn header() -> NodeHeader {
    NodeHeader { permissions: 0o755, uid: 0, gid: 0, mtime: 0 }
}

/// Builds a minimal AppDir image with a fixed timestamp.
///
/// # Errors
///
/// Returns a message on SquashFS write errors.
pub fn build_image(files: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let mut fs = FilesystemWriter::default();
    fs.set_time(0);
    fs.set_only_root_id();
    for (path, data) in files {
        let mut dir = String::new();
        let parts: Vec<&str> = path.split('/').collect();
        for p in &parts[..parts.len() - 1] {
            dir.push('/');
            dir.push_str(p);
            let _ = fs.push_dir(dir.as_str(), header());
        }
        fs.push_file(Cursor::new(data.to_vec()), *path, header()).map_err(|e| e.to_string())?;
    }
    let mut out = Cursor::new(Vec::new());
    fs.write(&mut out).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Replaces (or adds) `path` inside an AppImage and returns the new AppImage bytes.
///
/// # Errors
///
/// Returns a message when the runtime or image is invalid.
pub fn replace_payload(appimage: &[u8], path: &str, data: &[u8]) -> Result<Vec<u8>, String> {
    let off = squashfs_offset(appimage)?;
    let reader = FilesystemReader::from_reader_with_offset(BufReader::new(Cursor::new(&appimage[off..])), 0)
        .map_err(|e| format!("read: {e}"))?;
    let mut fs = FilesystemWriter::from_fs_reader(&reader).map_err(|e| format!("convert: {e}"))?;
    fs.set_time(0);
    if fs.replace_file(path, Cursor::new(data.to_vec())).is_err() {
        fs.push_file(Cursor::new(data.to_vec()), path, header()).map_err(|e| e.to_string())?;
    }
    let mut out = Cursor::new(Vec::new());
    fs.write(&mut out).map_err(|e| format!("write: {e}"))?;
    let mut result = appimage[..off].to_vec();
    result.extend_from_slice(&out.into_inner());
    Ok(result)
}

/// Reads one file out of an AppImage.
///
/// # Errors
///
/// Returns a message when the file is missing or the image is invalid.
pub fn read_file(appimage: &[u8], path: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let off = squashfs_offset(appimage)?;
    let reader = FilesystemReader::from_reader_with_offset(BufReader::new(Cursor::new(&appimage[off..])), 0)
        .map_err(|e| format!("read: {e}"))?;
    let want = format!("/{}", path.trim_start_matches('/'));
    for node in reader.files() {
        if node.fullpath.to_string_lossy().replace('\\', "/") == want {
            if let backhand::InnerNode::File(f) = &node.inner {
                let mut out = Vec::new();
                reader.file(f).reader().read_to_end(&mut out).map_err(|e| e.to_string())?;
                return Ok(out);
            }
        }
    }
    Err(format!("{path} not found"))
}

/// A minimal ELF64 header plus one empty section header, used as a stand-in for the AppImage runtime.
#[must_use]
pub fn fake_runtime() -> Vec<u8> {
    let mut e = vec![0u8; 192];
    e[..4].copy_from_slice(b"\x7fELF");
    e[4] = 2;
    e[5] = 1;
    e[6] = 1;
    e[0x10] = 2; // ET_EXEC
    e[0x12] = 0x3e; // x86-64
    e[0x28..0x30].copy_from_slice(&128u64.to_le_bytes()); // e_shoff
    e[0x34..0x36].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize
    e[0x3a..0x3c].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
    e[0x3c..0x3e].copy_from_slice(&1u16.to_le_bytes()); // e_shnum
    e
}
