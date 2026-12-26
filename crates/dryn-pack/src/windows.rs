// SPDX-License-Identifier: Zlib

//! Windows `.exe`: the payload goes after the end of the executable, where Windows does not
//! look.

use editpe::types::{VersionU16, VersionU32};
use editpe::{Image, VersionInfo, VersionStringTable};

use crate::{AppMeta, ExportError, append};

/// Up to four numbers. What follows a `-` or a `+` does not count.
fn numbers(version: &str) -> Option<[u16; 4]> {
    let plain = version.split(['-', '+']).next()?;
    let mut numbers = [0; 4];
    for (i, part) in plain.split('.').enumerate() {
        *numbers.get_mut(i)? = part.parse().ok()?;
    }
    Some(numbers)
}

/// Puts a payload and the data of the app into the executable of a template.
///
/// # Errors
///
/// Returns an error if the version is not made of numbers or the executable is not valid.
pub fn windows(template: &[u8], payload: &[u8], meta: AppMeta<'_>) -> Result<Vec<u8>, ExportError> {
    let wrong = |e: &dyn std::fmt::Display| ExportError(e.to_string());
    let (name, version) = (meta.app.title(), &meta.app.version);
    let [major, minor, patch, build] = numbers(version)
        .ok_or_else(|| wrong(&format!("`version = \"{version}\"` is not like \"1.2.3\"")))?;
    let mut image = Image::parse(template).map_err(|e| wrong(&e))?;
    let mut resources = image.resource_directory().cloned().unwrap_or_default();

    let mut info = VersionInfo::default();
    info.info.file_version = VersionU32 {
        major: u32::from(major) << 16 | u32::from(minor),
        minor: u32::from(patch) << 16 | u32::from(build),
    };
    info.info.product_version = info.info.file_version;
    let mut table = VersionStringTable {
        key: "040904b0".to_owned(), // English, in Unicode: what tools expect to find.
        ..VersionStringTable::default()
    };
    for (key, value) in [
        ("FileDescription", name),
        ("FileVersion", version),
        ("ProductName", name),
        ("ProductVersion", version),
    ] {
        table.strings.insert(key.to_owned(), value.to_owned());
    }
    info.strings.push(table);
    info.vars.push(VersionU16 {
        major: 0x0409,
        minor: 0x04b0,
    });
    resources.set_version_info(&info).map_err(|e| wrong(&e))?;
    let icon = meta.icon.ico().map_err(|e| wrong(&e))?;
    resources.remove_main_icon().map_err(|e| wrong(&e))?;
    resources.set_main_icon(icon).map_err(|e| wrong(&e))?;
    image
        .set_resource_directory(resources)
        .map_err(|e| wrong(&e))?;
    // The template is a windowed program (2). A console program is 3.
    image.set_subsystem(if meta.app.window.is_none() { 3 } else { 2 });
    let mut app = image.data().to_vec();
    append(&mut app, payload);
    Ok(app)
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_are_numbers() {
        assert_eq!(numbers("1.2.3"), Some([1, 2, 3, 0]));
        assert_eq!(numbers("1.2.3-beta.1+x"), Some([1, 2, 3, 0]));
        for wrong in ["", "a", "1..2", "1.2.3.4.5", "70000.0"] {
            assert_eq!(numbers(wrong), None, "{wrong}");
        }
    }
}
