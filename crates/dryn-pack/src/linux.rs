// SPDX-License-Identifier: Zlib

//! Linux `.AppImage`: a program with its payload inside, and after it an image with the icon and
//! the data that desktops show. The program starts on its own, so nothing has to open the image
//! to use the app.

use std::collections::BTreeMap;

use crate::{AppMeta, ExportError, Manifest, append, squashfs};

/// Some tools take out the image and start this. The app is not there, but they say where it is.
const APP_RUN: &str = "#!/bin/sh\nexec \"${APPIMAGE:?open the .AppImage file itself}\" \"$@\"\n";

/// The side of the icon that desktops look for.
const ICON_SIDE: u32 = 256;

/// The program with the payload before the list of its sections, which is what closes it. For the
/// tools, all of it is the program.
fn with_payload(template: &[u8], payload: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| Some(u16::from_le_bytes(*template.get(at..)?.first_chunk()?));
    let sections = u64::from_le_bytes(*template.get(0x28..)?.first_chunk()?);
    let size = usize::from(number(0x3a)?) * usize::from(number(0x3c)?);
    let (program, last) = template.split_at_checked(usize::try_from(sections).ok()?)?;
    // 64 bits, and the smallest byte of each number first.
    let known = program.starts_with(b"\x7fELF\x02\x01") && program.len() >= 64;
    if !known || last.len() != size {
        return None;
    }
    let mut app = program.to_vec();
    append(&mut app, payload);
    let sections = app.len() as u64;
    app.extend(last);
    app[0x28..0x30].copy_from_slice(&sections.to_le_bytes());
    // How tools know an AppImage, of the second type.
    app[8..11].copy_from_slice(b"AI\x02");
    Some(app)
}

/// A text of a `.desktop` file, which has one line for each value.
fn value(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// What desktops show about the app.
fn desktop_entry(app: &Manifest) -> String {
    let mut out = "[Desktop Entry]\nType=Application\n".to_owned();
    let mut line = |key: &str, text: &str| out.extend([key, "=", &value(text), "\n"]);
    line("Name", app.title());
    for (tag, name) in &app.name {
        // Linux writes `pt_BR` instead of `pt-BR`.
        if tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            line(&format!("Name[{}]", tag.replace('-', "_")), name);
        }
    }
    // Tools write here where the file is.
    line("Exec", "AppRun");
    line("Icon", &app.app_id);
    let console = app.window.is_none();
    line("Terminal", if console { "true" } else { "false" });
    line("Categories", "Utility;");
    // The name of its windows, so that they have its icon.
    line("StartupWMClass", &app.app_id);
    line("X-AppImage-Version", &app.version);
    out
}

/// Puts a payload and the data of the app into the program of a template.
///
/// # Errors
///
/// Returns an error if the template is not a 64-bit Linux program or the icon cannot be written.
pub fn appimage(
    template: &[u8],
    payload: &[u8],
    meta: AppMeta<'_>,
) -> Result<Vec<u8>, ExportError> {
    let wrong = |why: &str| ExportError(why.to_owned());
    let mut app = with_payload(template, payload)
        .ok_or_else(|| wrong("the template is not a program for Linux"))?;
    let icon = meta.icon.png(ICON_SIDE);
    let icon = icon.map_err(|e| wrong(&e.to_string()))?;
    let id = &meta.app.app_id;
    let (entry, picture) = (format!("{id}.desktop"), format!("{id}.png"));
    let text = desktop_entry(meta.app);
    let files = BTreeMap::from([
        (".DirIcon", (0o644, icon.as_slice())),
        ("AppRun", (0o755, APP_RUN.as_bytes())),
        (&entry, (0o644, text.as_bytes())),
        (&picture, (0o644, &icon)),
    ]);
    app.extend(squashfs::image(&files).ok_or_else(|| wrong("the names are too long"))?);
    Ok(app)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{Icon, Kind, Payload, Window};

    fn manifest() -> Manifest {
        let names = [("en", "Notes\n1"), ("pt-BR", "Notas"), ("x]\nExec", "evil")];
        Manifest {
            app_id: "com.example.notes".to_owned(),
            name: names
                .map(|(tag, name)| (tag.to_owned(), name.to_owned()))
                .into(),
            version: "1.2.3".to_owned(),
            entry: "main.Notes".to_owned(),
            languages: vec!["en".to_owned()],
            default_language: "en".to_owned(),
            window: Some(Window {
                width: 800,
                height: 600,
            }),
            limit: 0,
        }
    }

    /// The start of a Linux program, some content and a list of two sections.
    fn program() -> Vec<u8> {
        let mut program = vec![0; 64];
        program[..6].copy_from_slice(b"\x7fELF\x02\x01");
        program.extend(b"content");
        let sections = program.len() as u64;
        program[0x28..0x30].copy_from_slice(&sections.to_le_bytes());
        program[0x3a] = 64;
        program[0x3c] = 2;
        program.extend([9; 128]);
        program
    }

    #[test]
    fn the_payload_is_inside_the_program() {
        let app = manifest();
        let entries = [(Kind::Bytecode, "bytecode/app", &b"code"[..])];
        let payload = crate::write(app.clone(), 1, &entries).unwrap();
        let icon = Icon::default();
        let meta = AppMeta {
            app: &app,
            icon: &icon,
        };
        let file = appimage(&program(), &payload, meta).unwrap();
        assert!(file == appimage(&program(), &payload, meta).unwrap());

        // The list of sections still closes the program, and the image starts there.
        let place = u64::from_le_bytes(*file[0x28..].first_chunk().unwrap());
        let end = usize::try_from(place).unwrap() + 128;
        assert_eq!((place % 8, &file[8..11]), (0, &b"AI\x02"[..]));
        assert_eq!(file[end - 128..end], [9; 128]);
        assert!(file[end..].starts_with(b"hsqs"));

        // Also when a tool copies the program and leaves the image.
        for file in [file[..end].to_vec(), file] {
            let read = Payload::open(Box::new(file), 1).unwrap();
            assert_eq!(read.read("bytecode/app").unwrap(), b"code");
        }
    }

    #[test]
    fn only_a_program_for_linux_serves() {
        let good = program();
        assert!(with_payload(&good, b"").is_some());
        assert!(with_payload(b"MZ", b"").is_none());
        assert!(with_payload(&good[..good.len() - 1], b"").is_none());
        assert!(with_payload(&[&good[..], b"x"].concat(), b"").is_none());
        // The list of sections cannot be where the header is.
        let mut early = good[..64].to_vec();
        early[0x28..0x30].fill(0);
        early[0x3c] = 1;
        assert!(with_payload(&early, b"").is_none());
        let mut large = good.clone();
        large[0x2f] = 0xff;
        assert!(with_payload(&large, b"").is_none());
        let mut old = good;
        old[4] = 1; // 32 bits.
        assert!(with_payload(&old, b"").is_none());
    }

    #[test]
    fn a_name_cannot_write_other_lines() {
        let expected = "[Desktop Entry]\nType=Application\nName=Notes\\n1\nName[en]=Notes\\n1\n\
                        Name[pt_BR]=Notas\nExec=AppRun\nIcon=com.example.notes\nTerminal=false\n\
                        Categories=Utility;\nStartupWMClass=com.example.notes\n\
                        X-AppImage-Version=1.2.3\n";
        assert_eq!(desktop_entry(&manifest()), expected);
        assert_eq!(value("a\\b\u{1b}\t"), "a\\\\b\\t");
    }
}
