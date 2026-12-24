# M4 progress

Date: 2026-12-23. Status: **in progress.**

## Done

- `dryn-pack`: writes and reads `.dpk` files. The reader checks versions, limits and hashes; tests cut the file and change each of its bytes.
- `dryn-vm`: programs as bytes, with a version. An exported app carries no lines nor names of functions.
- `dryn-runtime` is also a program: it runs the app at the end of its own file. It starts windowed apps and console programs. An error shows in a dialog of the system.
- `cargo xtask template`: compiles the runtime and leaves the template, with its hashes and the licenses of what it contains, in `~/.dryn/templates` (or in `DRYN_HOME`).
- `dryn export windows [project]`: writes `build/windows/<name>.exe` and `THIRD-PARTY-LICENSES.txt`, with the name and version that Windows shows. Two exports give the same bytes.
- `dryn build` writes only the `.dpk`, and `dryn inspect` shows what a `.dpk` or an exported `.exe` contains and checks it.
- A signed `.exe` finds its app: the signature that follows it is skipped. Tried with `signtool` and a test certificate.
- Private fields (left from M2): each access says the type of the value. The verifier checks that the field is public or that the function is a method of that type, and the machine checks that the value really is of that type. Creating a `type` with private fields from another file is rejected too.
- `icon` in `dryn.toml`: the `.exe` and the window show it. Without it, they show a simple icon of Dryn (record 0024).
- A CI job that makes the template of a tag and leaves it in a draft release. It was started by hand and its template works here; publishing a draft has not been tried, because there is no tag yet.
- `dryn export` downloads the template the first time and checks its signature (record 0025).
- Programs carry the C runtime (`crt-static`): without it, the `.exe` asked for `VCRUNTIME140.dll`, which a new Windows does not have.

## Try it

```
cargo xtask template
cargo run --release -p dryn-cli -- export windows examples/notes
```

## Rules

The rules that were provisional here were accepted with record 0023. They are now in `docs/payload-spec.md`.

## Against the specification

- The header of the `.dpk` said 64 bytes, but its fields added up to 62. The reserved part is now 8 bytes instead of 6.
- `docs/payload-spec.md` asks for one chunk of bytecode for each module, loaded when needed. For now there is **one for the whole program**: it is small, and separate chunks need to be linked at the start. Accepted in record 0023.

## Measurements

Windows 10, an i7 of 7th generation, for the Notepad:

| What | Result |
|---|---|
| Export | 1.3 to 1.5 s, with `dryn` compiled without optimizations |
| Size of the `.exe` | 11.6 MB, under the goal of 15 MB. The app itself is 989 bytes |
| Memory in use | 143 MB (117 private); no work while idle |

Copied alone to an empty folder, it opens and closes well. If a byte of the app changes, a dialog says that it is damaged. This computer has the development tools, so it is **not** a clean one. The template no longer contains the folders of the computer that compiled it.

## Not done

- AppImage.
- `dryn inspect --json`.
- Signing from `dryn export`. For now it takes an external tool, such as `signtool`.
- The command `dryn templates`.
- Downloading a template from GitHub itself: tried only with a local server, because no version is published yet.
- `dev` templates, the name of the app in several languages, and fuzzing with `cargo-fuzz`.
- The `.exe` has not been tried on another computer nor with an antivirus. Without a signature, Windows may warn when it is downloaded.
