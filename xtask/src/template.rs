// SPDX-License-Identifier: Zlib

//! What a version publishes: the runtime as a template for `dryn export`, and `dryn` itself.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use dryn_pack::Target;

/// What this system makes, and its name for Rust.
const HOST: Option<(Target, &str)> = if cfg!(not(target_arch = "x86_64")) {
    None
} else if cfg!(windows) {
    Some((Target::WindowsX64, "x86_64-pc-windows-msvc"))
} else if cfg!(target_os = "linux") {
    Some((Target::LinuxX64, "x86_64-unknown-linux-gnu"))
} else {
    None
};

fn host() -> Result<(Target, &'static str), String> {
    HOST.ok_or_else(|| "this only works on 64-bit Windows and Linux".to_owned())
}

fn output(command: &mut Command) -> Result<String, String> {
    let output = command.output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

fn cargo(root: &Path) -> Command {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo.current_dir(root);
    cargo
}

/// The folder where cargo unpacked a library.
fn sources(library: &str) -> Option<PathBuf> {
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(std::env::home_dir()?.join(".cargo")))?;
    let mut registries = fs::read_dir(home.join("registry/src")).ok()?.flatten();
    registries.find_map(|r| Some(r.path().join(library)).filter(|p| p.is_dir()))
}

/// The license files of a folder, in order.
fn licenses(folder: &Path) -> Vec<String> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_uppercase();
            [
                "LICENSE",
                "LICENCE",
                "COPYING",
                "COPYRIGHT",
                "NOTICE",
                "UNLICENSE",
            ]
            .iter()
            .any(|start| name.starts_with(start))
        })
        .map(|e| e.path())
        .collect();
    files.sort();
    let text = |path| Some(fs::read_to_string(path).ok()?.replace("\r\n", "\n"));
    files.iter().filter_map(text).collect()
}

/// The standard text, for libraries that name this license but do not include it.
const MIT: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";

/// What is known about a library that brings no license file: who made it and where it is.
fn without_file(library: &str, license: &str) -> Result<String, String> {
    let folder = sources(library).ok_or_else(|| format!("cannot find the files of {library}"))?;
    let manifest = fs::read_to_string(folder.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let value = |key: &str| {
        let (_, rest) = manifest.split_once(&format!("\n{key} = "))?;
        let end = if rest.starts_with('[') { ']' } else { '\n' };
        let value = rest.split(end).next()?.replace(['[', '"', '\n'], "");
        Some(value.trim().trim_end_matches(',').to_owned())
    };
    let authors = value("authors").unwrap_or_else(|| "its contributors".to_owned());
    let place = value("repository").unwrap_or_default();
    Ok(format!(
        "{library} ({license})\n  Copyright {authors}\n  {place}\n"
    ))
}

/// The licenses of everything that ends up in the program of `package`. Equal texts appear
/// once.
fn third_party(root: &Path, package: &str, intro: &str) -> Result<String, String> {
    let tree = output(cargo(root).args([
        "tree",
        "--package",
        package,
        "--edges=normal,no-proc-macro",
        "--prefix=none",
        "--format={p}|{l}",
        "--target",
        host()?.1,
    ]))?;
    let mut libraries: Vec<(String, String)> = tree
        .lines()
        .filter_map(|line| {
            let (package, license) = line.trim_end_matches(" (*)").split_once('|')?;
            let (name, version) = package.split_once(" v")?;
            // Our own have a path after the version.
            (!version.contains(' ')).then(|| (format!("{name}-{version}"), license.to_owned()))
        })
        .collect();
    libraries.sort();
    libraries.dedup();

    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |text: String, who: &str| texts.entry(text).or_default().push(who.to_owned());
    let mut list = String::new();
    let mut missing = String::new();
    for (library, license) in &libraries {
        list.extend(["  ", library, " - ", license, "\n"]);
        let found = sources(library).map_or_else(Vec::new, |f| licenses(&f));
        if found.is_empty() {
            missing += &without_file(library, license)?;
        }
        for text in found {
            add(text, library);
        }
    }
    let read = |path: PathBuf| {
        fs::read_to_string(&path)
            .map(|t| t.replace("\r\n", "\n"))
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    add(read(root.join("LICENSE"))?, "Dryn");
    let font = "crates/dryn-text/fonts/NotoSans-OFL.txt";
    add(read(root.join(font))?, "Noto Sans (font)");
    let rust = output(cargo(root).env_remove("CARGO").args(["-V"]))?;
    let mut out = format!(
        "{intro}\n\n\
         Libraries:\n{list}  Rust standard library ({}) - MIT OR Apache-2.0\n  \
         Noto Sans (font) - OFL-1.1\n",
        rust.trim()
    );
    let mut texts: Vec<_> = texts.into_iter().collect();
    texts.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    for (text, who) in texts {
        let line = "=".repeat(80);
        let who = who.join(", ");
        out.extend([
            "\n",
            &line,
            "\n",
            &who,
            "\n",
            &line,
            "\n\n",
            text.trim(),
            "\n",
        ]);
    }
    let line = "=".repeat(80);
    let intro = "Libraries that name their license without including its text. The text of \
                 Apache-2.0 is above and the one of MIT is below.";
    out.extend([
        "\n", &line, "\n", intro, "\n", &line, "\n\n", &missing, "\n", MIT, "\n",
    ]);
    Ok(out)
}

/// The setting of cargo that keeps the folders of this computer out of the messages of Rust.
fn without_paths(root: &Path) -> Result<String, String> {
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home
        .or_else(|| Some(std::env::home_dir()?.join(".cargo")))
        .ok_or("cannot find the folder of cargo")?;
    let mut flags = String::new();
    for (folder, name) in [(home.as_path(), "cargo"), (root, "dryn")] {
        let folder = folder
            .to_str()
            .ok_or("a folder has a name that is not text")?;
        // Single quotes: nothing inside is special in TOML.
        flags.extend([format!("'--remap-path-prefix={folder}={name}',")]);
    }
    let triple = host()?.1;
    Ok(format!("target.{triple}.rustflags=[{flags}]"))
}

/// Compiles a program to publish it, and returns the name of its file and its bytes.
fn compile(root: &Path, package: &str, program: &str) -> Result<(String, Vec<u8>), String> {
    let status = cargo(root)
        .args(["build", "--release", "--package", package])
        .arg("--config")
        .arg(without_paths(root)?)
        .status();
    if !status.map_err(|e| e.to_string())?.success() {
        return Err(format!("{package} does not compile"));
    }
    let target = std::env::var_os("CARGO_TARGET_DIR");
    let target = target.map_or_else(|| root.join("target"), PathBuf::from);
    let name = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    let file = target.join("release").join(&name);
    let bytes = fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok((name, bytes))
}

/// `dryn` and the texts that go with it, in the folder `out`.
fn write_cli(root: &Path, out: &Path) -> Result<PathBuf, String> {
    let (name, program) = compile(root, "dryn-cli", "dryn")?;
    let intro = "Dryn contains the software listed here.";
    let licenses = third_party(root, "dryn-cli", intro)?;
    let license = fs::read(root.join("LICENSE")).map_err(|e| format!("LICENSE: {e}"))?;
    let wrong = |e: std::io::Error| format!("{}: {e}", out.display());
    fs::create_dir_all(out).map_err(wrong)?;
    for (name, bytes) in [
        (name.as_str(), program.as_slice()),
        ("LICENSE.txt", &license),
        ("THIRD-PARTY-LICENSES.txt", licenses.as_bytes()),
    ] {
        fs::write(out.join(name), bytes).map_err(wrong)?;
    }
    Ok(out.to_owned())
}

fn make(root: &Path) -> Result<PathBuf, String> {
    let (target, _) = host()?;
    let (_, runtime) = compile(root, "dryn-runtime", "dryn-runtime")?;
    let intro = "This app is made with Dryn and contains the software listed here.";
    let home = dryn_pack::home().ok_or("cannot find the user folder; set `DRYN_HOME`")?;
    let folder = dryn_pack::folder(&home, target);
    dryn_pack::seal(
        &folder,
        target,
        dryn_vm::BYTECODE_VERSION,
        &runtime,
        &third_party(root, "dryn-runtime", intro)?,
    )
    .map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(folder)
}

/// The template as one file in the folder `out`, ready to publish.
fn archive(out: &Path) -> Result<PathBuf, String> {
    let home = dryn_pack::home().ok_or("cannot find the user folder; set `DRYN_HOME`")?;
    let wrong = |e: std::io::Error| format!("{}: {e}", out.display());
    let (name, bytes) = dryn_pack::archive(&home, host()?.0).map_err(wrong)?;
    fs::create_dir_all(out).map_err(wrong)?;
    fs::write(out.join(&name), bytes).map_err(wrong)?;
    Ok(out.join(name))
}

pub(crate) fn template(root: &Path, out: Option<&Path>) -> ExitCode {
    let made = make(root).and_then(|folder| out.map_or(Ok(folder), archive));
    finish("template", made)
}

pub(crate) fn cli(root: &Path, out: &Path) -> ExitCode {
    finish("cli", write_cli(root, out))
}

fn finish(task: &str, made: Result<PathBuf, String>) -> ExitCode {
    match made {
        Ok(path) => {
            println!("{task}: {}", path.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{task}: {e}");
            ExitCode::FAILURE
        }
    }
}
