# M4 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-pack`: writes and reads `.dpk` files. The reader checks versions, limits and hashes; tests cut the file and change each of its bytes.
- `dryn-vm`: programs as bytes, with a version. An exported app carries no lines nor names of functions.
- `dryn-runtime` is also a program: it runs the app at the end of its own file. It starts windowed apps and console programs. An error shows in a dialog of the system.
- `cargo xtask template`: compiles the runtime and leaves the template, with its hashes and the licenses of what it contains, in `~/.dryn/templates` (or in `DRYN_HOME`).
- `dryn export windows [project]`: writes `build/windows/<name>.exe` and `THIRD-PARTY-LICENSES.txt`, with the name and version that Windows shows. Two exports give the same bytes.
- Programs carry the C runtime (`crt-static`): without it, the `.exe` asked for `VCRUNTIME140.dll`, which a new Windows does not have.

## Try it

```
cargo xtask template
cargo run --release -p dryn-cli -- export windows examples/notes
```

## Provisional rules

The documents do not say these; they wait for approval:

- The target is called `windows` and gives an `.exe` for 64-bit processors.
- The result goes to `build/<target>` inside the project, a folder that `dryn new` already ignores.
- Only a project can be exported, and its `dryn.toml` needs `id` and `version`. A version is one to four numbers.
- `DRYN_HOME` changes the folder `~/.dryn`.
- The window of an app starts at 800 x 600. `dryn.toml` cannot change it yet.
- An app can only be run by a runtime with its same bytecode version.
- The index of the `.dpk` is CBOR. The bytecode uses `postcard`.

## Against the specification

- The header of the `.dpk` said 64 bytes, but its fields added up to 62. The reserved part is now 8 bytes instead of 6.
- `docs/payload-spec.md` asks for one chunk of bytecode for each module, loaded when needed. For now there is **one for the whole program**: it is small, and separate chunks need to be linked at the start.

## Measurements

Windows 10, an i7 of 7th generation, for the Notepad:

| What | Result |
|---|---|
| Export | 1.3 to 1.5 s, with `dryn` compiled without optimizations |
| Size of the `.exe` | 11.6 MB, under the goal of 15 MB. The app itself is 989 bytes |
| Memory in use | 143 MB (117 private); no work while idle |

Copied alone to an empty folder, it opens and closes well. If a byte of the app changes, a dialog says that it is damaged. This computer has the development tools, so it is **not** a clean one. The template also contains paths of the computer that compiled it, inside messages of Rust; the CI will have to remove them.

## Not done

- AppImage, and `dryn inspect` and `dryn build`.
- The verifier does not check access to private fields. Record 0016 left it for M4.
- The icon: `dryn.toml` has no way to name one yet. The app shows the one of Windows.
- Signing. A signature is written after the payload, and the reader does not skip it yet: **a signed `.exe` would not find its app.**
- Templates that are published, downloaded and signed, and the CI that makes them. Where they are published is **[Open]**.
- `dev` templates, the name of the app in several languages, and fuzzing with `cargo-fuzz`.
- The `.exe` has not been tried on another computer nor with an antivirus. Without a signature, Windows may warn when it is downloaded.
