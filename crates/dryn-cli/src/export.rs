// SPDX-License-Identifier: Zlib

//! `dryn export`: puts an app into a template. The stages are in section 3 of
//! `docs/payload-spec.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use dryn_pack::{AppMeta, Kind, Manifest, Payload, Target, Template, TemplateError, Window};
use dryn_vm::{BYTECODE_VERSION, Program};

use crate::project;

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

/// The payload of a program.
fn payload(mut program: Program, manifest: Manifest) -> Result<Vec<u8>, String> {
    program.remove_debug();
    let code = program.encode().map_err(|e| e.to_string())?;
    let entries = [(Kind::Bytecode, "bytecode/app", code.as_slice())];
    dryn_pack::write(manifest, BYTECODE_VERSION, &entries).map_err(|e| e.to_string())
}

fn template(target: Target) -> Result<Template, String> {
    let home = dryn_pack::home().ok_or("cannot find your user folder; set `DRYN_HOME`")?;
    let folder = dryn_pack::folder(&home, target);
    Template::load(&folder, target, BYTECODE_VERSION).map_err(|e| match e {
        TemplateError::Missing(_) => format!(
            "{e}\n  help: templates cannot be downloaded yet; in the repository of Dryn, run \
             `cargo xtask template`"
        ),
        e => e.to_string(),
    })
}

/// Exports the project and returns the file it wrote.
fn windows(project: &str) -> Result<(PathBuf, usize), String> {
    let entry = project::entry(project)?;
    let missing = |key| format!("{project}: `dryn.toml` needs `{key}` in `[app]` to export");
    let app = entry
        .app
        .clone()
        .ok_or("only a project can be exported: a folder with `dryn.toml`")?;
    let id = app.id.ok_or_else(|| missing("id"))?;
    let version = app.version.ok_or_else(|| missing("version"))?;

    let built = crate::build(&entry)?;
    let console = built.program.app.is_none();
    let bytes = payload(
        built.program,
        Manifest {
            app_id: id,
            name: app.names,
            version: version.clone(),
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
        },
    )?;

    let template = template(Target::WindowsX64)?;
    let meta = AppMeta {
        name: &entry.title,
        version: &version,
        console,
    };
    let app = dryn_pack::windows(&template.executable, &bytes, meta).map_err(|e| e.to_string())?;
    // What was written can be read again.
    Payload::open(Box::new(app.clone()), BYTECODE_VERSION)
        .and_then(|payload| payload.read("bytecode/app"))
        .map_err(|e| format!("the result is not valid: {e}"))?;

    let folder = Path::new(project).join("build").join("windows");
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    write(&folder.join("THIRD-PARTY-LICENSES.txt"), &template.licenses)?;
    let path = folder.join(format!("{}.exe", file_name(&entry.title)));
    write(&path, &app)?;
    Ok((path, app.len()))
}

pub(crate) fn export(target: &str, project: &str) -> ExitCode {
    let started = Instant::now();
    if target != "windows" {
        eprintln!("dryn: cannot export to `{target}` yet; use `windows`");
        return ExitCode::from(2);
    }
    match windows(project) {
        Ok((path, size)) => {
            #[allow(clippy::cast_precision_loss)] // One decimal is shown.
            let size = size as f64 / (1024.0 * 1024.0);
            println!(
                "{}: {size:.1} MB, in {:.1} s",
                path.display(),
                started.elapsed().as_secs_f64()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("dryn: {e}");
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
