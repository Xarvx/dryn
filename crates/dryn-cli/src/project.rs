// SPDX-License-Identifier: Zlib

//! Projects on disk: `dryn new`, finding the entry file and `dryn fmt`.
//!
//! The layout follows section 3 of `docs/tooling-spec.md`. A new project is a console program that
//! starts at `src/main.ds`.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dryn_pack::Icon;

use crate::read;

const MANIFEST: &str = "dryn.toml";
/// Largest icon file that is read.
const MAX_ICON_BYTES: u64 = 8 * 1024 * 1024;
const ENTRY: &str = "src/main.ds";

/// What to compile and run.
#[derive(Debug)]
pub(crate) struct Entry {
    /// The entry file.
    pub(crate) path: String,
    /// Folder where imported modules are looked for.
    pub(crate) root: PathBuf,
    /// Module name of the entry file.
    pub(crate) module: String,
    /// The component that is the app, if the project names one.
    pub(crate) component: Option<String>,
    /// Name to show.
    pub(crate) title: String,
    /// What `dryn.toml` says about the app. A file on its own has none.
    pub(crate) app: Option<App>,
}

/// What only an exported app needs.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct App {
    pub(crate) id: Option<String>,
    pub(crate) version: Option<String>,
    /// The name in each language.
    pub(crate) names: BTreeMap<String, String>,
    pub(crate) languages: Vec<String>,
    /// The language it was written in.
    pub(crate) language: String,
    /// The PNG of its icon.
    pub(crate) icon: Option<PathBuf>,
}

impl App {
    /// Reads the icon, or gives the one of Dryn if the project names none.
    pub(crate) fn icon(&self) -> Result<Icon, String> {
        let Some(path) = &self.icon else {
            return Ok(Icon::default());
        };
        let wrong = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let size = std::fs::metadata(path).map_err(|e| wrong(&e))?.len();
        if size > MAX_ICON_BYTES {
            return Err(wrong(&"the icon is larger than 8 MB"));
        }
        let file = std::fs::read(path).map_err(|e| wrong(&e))?;
        Icon::read(&file).map_err(|e| wrong(&e))
    }
}

/// The entry for `path`: that file, or what the project in that folder says.
pub(crate) fn entry(path: &str) -> Result<Entry, String> {
    let given = Path::new(path);
    if given.is_dir() {
        return project(given, path);
    }
    let name = given
        .file_stem()
        .map_or_else(|| "main".to_owned(), |s| s.to_string_lossy().into_owned());
    Ok(Entry {
        path: path.to_owned(),
        root: given.parent().unwrap_or(Path::new("")).to_path_buf(),
        module: name.clone(),
        component: None,
        title: name,
        app: None,
    })
}

fn project(folder: &Path, shown: &str) -> Result<Entry, String> {
    // Paths in messages are easier to read without a leading `./`.
    let folder = if shown == "." { Path::new("") } else { folder };
    let file = folder.join(MANIFEST);
    if !file.is_file() {
        return Err(format!(
            "`{shown}` is not a Dryn project: it has no {MANIFEST}"
        ));
    }
    let file = file.to_string_lossy();
    let manifest = read(&file).map_err(|e| format!("{file}: {e}"))?;
    let mut manifest = Manifest::parse(&manifest).map_err(|e| format!("{file}: {e}"))?;
    if let Some(icon) = &mut manifest.app.icon {
        *icon = folder.join(&icon);
    }
    let root: PathBuf = folder
        .components()
        .chain(Path::new("src").components())
        .collect();
    Ok(Entry {
        path: crate::module_path(&root, &manifest.module)
            .to_string_lossy()
            .into_owned(),
        root,
        module: manifest.module,
        component: manifest.component,
        title: manifest.name,
        app: Some(manifest.app),
    })
}

/// The parts of `dryn.toml` that running needs.
#[derive(Debug, PartialEq)]
struct Manifest {
    name: String,
    module: String,
    component: Option<String>,
    app: App,
}

impl Manifest {
    fn parse(source: &str) -> Result<Self, String> {
        let document = source
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| e.to_string().trim_end().to_owned())?;
        let app = document.get("app").ok_or("it has no `[app]` section")?;
        let entry = match app.get("entry") {
            Some(entry) => entry.as_str().ok_or("`entry` must be a text")?,
            None => "main",
        };
        let valid = entry.split('.').all(|part| {
            part.starts_with(|c: char| c.is_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_alphanumeric() || c == '_')
        });
        if !valid {
            return Err(format!(
                "`entry = \"{entry}\"` is not valid; write it like \"main.Notepad\""
            ));
        }
        // `main.Notepad` is a component of a module; `main` alone is a console program.
        let (module, component) = match entry.rsplit_once('.') {
            Some((module, last)) if last.starts_with(char::is_uppercase) => (module, Some(last)),
            _ => (entry, None),
        };
        let language = document
            .get("i18n")
            .and_then(|i| i.get("default")?.as_str())
            .unwrap_or("en");
        let name = match app.get("name") {
            None => Some(module),
            Some(name) => name.as_str().or_else(|| {
                // `{ en = "Notes", es = "Notas" }`
                let names = name.as_table_like()?;
                let first = || names.iter().next().map(|(_, n)| n);
                names.get(language).or_else(first)?.as_str()
            }),
        };
        let name = name.ok_or("`name` must be a text, or one text per language")?;
        let text = |key: &str| match app.get(key) {
            None => Ok(None),
            Some(value) => match value.as_str() {
                Some(value) => Ok(Some(value.to_owned())),
                None => Err(format!("`{key}` must be a text")),
            },
        };
        let icon = text("icon")?;
        // The project must work the same in any folder and in any system.
        let inside = |path: &str| {
            !path.contains(['\\', ':'])
                && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
        };
        if let Some(icon) = icon.as_deref().filter(|icon| !inside(icon)) {
            return Err(format!(
                "`icon = {icon:?}` is not valid; write a path inside the project, like \"assets/icon.png\""
            ));
        }
        let names = app.get("name").and_then(|n| n.as_table_like());
        let mut names: BTreeMap<String, String> = names
            .into_iter()
            .flat_map(|names| names.iter())
            .filter_map(|(tag, name)| Some((tag.to_owned(), name.as_str()?.to_owned())))
            .collect();
        names
            .entry(language.to_owned())
            .or_insert_with(|| name.to_owned());
        let languages = document
            .get("i18n")
            .and_then(|i| i.get("languages")?.as_array())
            .map(|all| all.iter().filter_map(|l| Some(l.as_str()?.to_owned())));
        Ok(Self {
            app: App {
                id: text("id")?,
                version: text("version")?,
                names,
                languages: languages.map_or_else(|| vec![language.to_owned()], Iterator::collect),
                language: language.to_owned(),
                icon: icon.map(PathBuf::from),
            },
            name: name.to_owned(),
            module: module.to_owned(),
            component: component.map(str::to_owned),
        })
    }
}

fn valid_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn create(name: &str) -> io::Result<()> {
    let root = Path::new(name);
    // Fails if the folder exists, so nothing is ever overwritten.
    std::fs::create_dir(root)?;
    std::fs::create_dir(root.join("src"))?;
    let id = name.replace('-', "_").to_ascii_lowercase();
    std::fs::write(
        root.join(MANIFEST),
        format!(
            "[app]\nid = \"com.example.{id}\"\nname = \"{name}\"\nversion = \"0.1.0\"\nentry = \"main\"\n"
        ),
    )?;
    std::fs::write(
        root.join(ENTRY),
        format!("## Entry point of {name}.\n\nprint(\"Hello from {name}\")\n"),
    )?;
    std::fs::write(root.join(".gitignore"), "/build/\n")
}

pub(crate) fn new(name: &str) -> ExitCode {
    if !valid_name(name) {
        eprintln!("dryn: use a name with letters, digits, `_` or `-`, starting with a letter");
        return ExitCode::FAILURE;
    }
    match create(name) {
        Ok(()) => {
            println!("created {name}\n\n  cd {name}\n  dryn run");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("dryn: cannot create `{name}`: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Every `.ds` file under `path`. Links are not followed, so the walk always ends.
fn sources(path: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = std::fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let kind = entry.file_type()?;
        let child = entry.path();
        if kind.is_dir() {
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if !hidden && entry.file_name() != "target" {
                sources(&child, out)?;
            }
        } else if kind.is_file() && child.extension().is_some_and(|e| e == "ds") {
            out.push(child);
        }
    }
    Ok(())
}

/// Formats one file; `true` if it was not already formatted.
fn format_file(path: &Path, check: bool) -> Result<bool, String> {
    let src = read(&path.to_string_lossy())?;
    let formatted = dryn_fmt::format(&src).map_err(|e| e.to_string())?;
    if formatted == src {
        return Ok(false);
    }
    if !check {
        std::fs::write(path, formatted).map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// `dryn fmt [--check] [paths]`; with no path, the current project.
pub(crate) fn fmt(args: &[String]) -> ExitCode {
    let check = args.iter().any(|a| a == "--check");
    let mut paths: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--check")
        .collect();
    if let Some(option) = paths.iter().find(|p| p.starts_with('-')) {
        eprintln!("dryn: unknown option `{option}`");
        return ExitCode::from(2);
    }
    if paths.is_empty() {
        if !Path::new(MANIFEST).is_file() {
            eprintln!("dryn: no {MANIFEST} here; name a file or folder");
            return ExitCode::FAILURE;
        }
        paths.push(".");
    }
    let mut files = Vec::new();
    for path in paths {
        let path = Path::new(path);
        if path.is_dir() {
            if let Err(e) = sources(path, &mut files) {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        } else {
            files.push(path.to_path_buf());
        }
    }
    let mut failed = false;
    for file in files {
        match format_file(&file, check) {
            Ok(true) if check => {
                println!("{}: not formatted", file.display());
                failed = true;
            }
            Ok(true) => println!("{}: formatted", file.display()),
            Ok(false) => {}
            Err(e) => {
                eprintln!("{}: {e}", file.display());
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::Manifest;

    fn parts(source: &str) -> Result<(String, String, Option<String>), String> {
        Manifest::parse(source).map(|m| (m.name, m.module, m.component))
    }

    #[test]
    fn the_manifest_names_the_app() {
        let some = |s: &str| Some(s.to_owned());
        let ok = |name: &str, module: &str, component| {
            Ok((name.to_owned(), module.to_owned(), component))
        };
        // The example of `docs/tooling-spec.md`.
        let names = "[app]\nname = { en = \"Notes\", es = \"Notas\" }\nentry = \"main.Notepad\"\n";
        assert_eq!(parts(names), ok("Notes", "main", some("Notepad")));
        let spanish = format!("{names}[i18n]\ndefault = \"es\"\n");
        assert_eq!(parts(&spanish), ok("Notas", "main", some("Notepad")));
        assert_eq!(
            parts("[app]\nname = \"x\"\nentry = \"ui.start.App\"\n"),
            ok("x", "ui.start", some("App"))
        );
        assert_eq!(parts("[app]\n"), ok("main", "main", None));
        assert_eq!(parts("[app]\nentry = \"a.b\"\n"), ok("a.b", "a.b", None));
    }

    #[test]
    fn a_wrong_manifest_is_explained() {
        for wrong in [
            "",
            "[app",
            "[app]\nentry = 3\n",
            "[app]\nentry = \"../main\"\n",
            "[app]\nentry = \"main.\"\n",
            "[app]\nentry = \"C:/x\"\n",
            "[app]\nname = 3\n",
            "[app]\nname = {}\n",
            "[app]\nversion = 1.0\n",
            "[app]\nicon = 1\n",
            "[app]\nicon = \"\"\n",
            "[app]\nicon = \"../icon.png\"\n",
            "[app]\nicon = \"/icon.png\"\n",
            "[app]\nicon = \"C:/icon.png\"\n",
            "[app]\nicon = 'a\\icon.png'\n",
        ] {
            assert!(parts(wrong).is_err(), "{wrong}");
        }
    }
}
