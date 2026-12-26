// SPDX-License-Identifier: Zlib

//! `dryn build`, `dryn export` and `dryn inspect`: apps as files. The stages are in section 3 of
//! `docs/payload-spec.md`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Instant;

use dryn_pack::{
    AppMeta, Icon, Kind, Manifest, Payload, Target, Template, TemplateError, Versions, Window,
};
use dryn_vm::BYTECODE_VERSION;

use crate::{download, project};

/// The name of the app as the name of a file that every system accepts.
fn file_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    if name.is_empty() { "app" } else { name }.to_owned()
}

/// Writes to a temporary file first, so that a failure leaves nothing halfway.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let result = std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, path));
    result.map_err(|e| {
        // It may not exist.
        let _ = std::fs::remove_file(&temporary);
        format!("{}: {e}", path.display())
    })
}

/// A project, compiled and packed.
struct Packed {
    app: Manifest,
    icon: Icon,
    payload: Vec<u8>,
}

fn pack(project: &str) -> Result<Packed, String> {
    let entry = project::entry(project)?;
    let missing = |key| format!("{project}: `dryn.toml` needs `{key}` in `[app]` to export");
    let app = entry
        .app
        .clone()
        .ok_or("only a project can be exported: a folder with `dryn.toml`")?;
    let icon = app.icon()?;
    let id = app.id.ok_or_else(|| missing("id"))?;
    let version = app.version.ok_or_else(|| missing("version"))?;

    let mut program = crate::build(&entry)?.program;
    let console = program.app.is_none();
    program.remove_debug();
    let code = program.encode().map_err(|e| e.to_string())?;
    let manifest = Manifest {
        app_id: id,
        name: app.names,
        version,
        entry: match &entry.component {
            Some(component) => format!("{}.{component}", entry.module),
            None => entry.module.clone(),
        },
        languages: app.languages,
        default_language: app.language,
        window: (!console).then_some(Window {
            width: crate::WINDOW.0,
            height: crate::WINDOW.1,
        }),
        limit: 0,
    };
    let entries = [(Kind::Bytecode, "bytecode/app", code.as_slice())];
    let payload = dryn_pack::write(manifest.clone(), BYTECODE_VERSION, &entries)
        .map_err(|e| format!("{project}: {e}"))?;
    Ok(Packed {
        app: manifest,
        icon,
        payload,
    })
}

fn create_folder(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))
}

/// `dryn build`: only the payload.
fn dpk(project: &str) -> Result<(PathBuf, usize), String> {
    let packed = pack(project)?;
    let folder = Path::new(project).join("build");
    create_folder(&folder)?;
    let path = folder.join(format!("{}.dpk", file_name(packed.app.title())));
    write(&path, &packed.payload)?;
    Ok((path, packed.payload.len()))
}

fn template(target: Target) -> Result<Template, String> {
    let home = dryn_pack::home().ok_or("cannot find your user folder; set `DRYN_HOME`")?;
    let folder = dryn_pack::folder(&home, target);
    let load = || Template::load(&folder, target, BYTECODE_VERSION);
    match load() {
        Err(TemplateError::Missing(_)) => {
            download::template(&home, target)?;
            load()
        }
        loaded => loaded,
    }
    .map_err(|e| e.to_string())
}

/// Exports the project and returns the file it wrote.
fn app(target: Target, project: &str) -> Result<(PathBuf, usize), String> {
    let packed = pack(project)?;
    let template = template(target)?;
    let meta = AppMeta {
        app: &packed.app,
        icon: &packed.icon,
    };
    let (system, ending, app) = match target {
        Target::WindowsX64 => {
            let app = dryn_pack::windows(&template.executable, &packed.payload, meta);
            ("windows", "exe", app)
        }
        Target::LinuxX64 => {
            let app = dryn_pack::appimage(&template.executable, &packed.payload, meta);
            ("linux", "AppImage", app)
        }
    };
    let app = app.map_err(|e| e.to_string())?;
    // What was written can be read again.
    Payload::open(Box::new(app.clone()), BYTECODE_VERSION)
        .and_then(|payload| payload.read("bytecode/app"))
        .map_err(|e| format!("the result is not valid: {e}"))?;

    let folder = Path::new(project).join("build").join(system);
    create_folder(&folder)?;
    write(&folder.join("THIRD-PARTY-LICENSES.txt"), &template.licenses)?;
    let path = folder.join(format!("{}.{ending}", file_name(packed.app.title())));
    write(&path, &app)?;
    #[cfg(unix)]
    if target == Target::LinuxX64 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok((path, app.len()))
}

/// Says what was written, or why nothing was.
fn report(started: Instant, result: Result<(PathBuf, usize), String>) -> ExitCode {
    match result {
        Ok((path, size)) => {
            let time = started.elapsed().as_secs_f64();
            println!("{}: {}, in {time:.1} s", path.display(), shown(size as u64));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("dryn: {e}");
            ExitCode::FAILURE
        }
    }
}

/// A size for people.
#[allow(clippy::cast_precision_loss)] // One decimal is shown.
fn shown(bytes: u64) -> String {
    match bytes as f64 / 1024.0 {
        kb if kb < 1.0 => format!("{bytes} bytes"),
        kb if kb < 1024.0 => format!("{kb:.1} KB"),
        kb => format!("{:.1} MB", kb / 1024.0),
    }
}

pub(crate) fn build(project: &str) -> ExitCode {
    report(Instant::now(), dpk(project))
}

pub(crate) fn export(target: &str, project: &str) -> ExitCode {
    let started = Instant::now();
    let target = match target {
        "windows" => Target::WindowsX64,
        "linux" => Target::LinuxX64,
        _ => {
            eprintln!("dryn: cannot export to `{target}` yet; use `windows` or `linux`");
            return ExitCode::from(2);
        }
    };
    let result = app(target, project);
    // The files of Windows do not say whether they can run.
    let forbidden = cfg!(windows) && target == Target::LinuxX64 && result.is_ok();
    let code = report(started, result);
    if forbidden {
        println!("  in Linux, allow it to run first: chmod +x *.AppImage");
    }
    code
}

/// Text from a file that may be hostile, without what could control the terminal.
fn plain(text: &str) -> String {
    text.escape_debug().to_string()
}

fn describe(path: &str) -> Result<String, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let payload = Payload::inspect(Box::new(Mutex::new(file))).map_err(|e| e.to_string())?;
    let about = payload.manifest();
    let Versions {
        format: [major, minor],
        bytecode,
        runtime: [x, y, z],
    } = payload.versions();
    let names = about
        .name
        .iter()
        .map(|(tag, name)| format!("{name} ({tag})"));
    let window = about.window.as_ref().map_or_else(
        || "none, it is a console program".to_owned(),
        |w| format!("{} x {}", w.width, w.height),
    );
    let mut out = String::new();
    for (key, value) in [
        ("id", about.app_id.clone()),
        ("name", names.collect::<Vec<_>>().join(", ")),
        ("version", about.version.clone()),
        ("entry", about.entry.clone()),
        ("languages", about.languages.join(", ")),
        ("default", about.default_language.clone()),
        ("window", window),
        ("format", format!("{major}.{minor}, bytecode {bytecode}")),
        ("needs", format!("Dryn {x}.{y}.{z}")),
    ] {
        out.extend([format!("{key:<10} {}\n", plain(&value))]);
    }
    out += "\ncontent:\n";
    for (name, size) in payload.entries() {
        // Reading it checks its hash.
        payload
            .read(name)
            .map_err(|e| format!("{}: {e}", plain(name)))?;
        let (stored, raw) = (shown(size.stored), shown(size.raw));
        out.extend([format!("  {:<24} {raw}, stored in {stored}\n", plain(name))]);
    }
    Ok(out)
}

/// `dryn inspect`: what a `.dpk` or an exported app contains.
pub(crate) fn inspect(path: &str) -> ExitCode {
    match describe(path) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn names_of_files_are_valid() {
        assert_eq!(file_name("Bloc de notas"), "Bloc de notas");
        assert_eq!(file_name("a/b: c?"), "a_b_ c_");
        assert_eq!(file_name(" ..x. "), "x");
        assert_eq!(file_name(".."), "app");
    }
}
