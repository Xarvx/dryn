# M4 progress

Date: 2026-12-26. Status: **in progress.**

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
- A CI job makes the files of a tag, signs them and leaves them in a draft release. The preview `0.1.0-alpha.1` was published with it (record 0026).
- `dryn export` downloads the template the first time and checks its signature (record 0025). Tried with the published preview: `dryn.exe` from the ZIP, a new project and the Notepad work. The first export took 6 s with the download and the next one 0.2 s.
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

## Linux, on trial

`cargo xtask template` also makes the template of 64-bit Linux. It is not published, and `dryn export linux` does not exist: how the app is packed is still open (see "Linux" in `docs/payload-spec.md`). For the trial, the payload goes after the program, as on Windows.

| Where | Result |
|---|---|
| Ubuntu 26.04 in WSL 2, on Wayland | The Notepad opens and shows the same as on Windows. 78 MB in use (9 private), no work while idle |
| Ubuntu 22.04 and 26.04 on GitHub, without a screen, on Wayland and X11 | `.github/try-linux.sh` opens the Notepad 5 times on each and looks at what X11 shows |

- The program is 16.9 MB, over the goal of 15 MB. Compressed, it is 5.2 MB.
- It needs glibc 2.35 (Ubuntu 22.04 or newer) because it is compiled there.
- On X11 it needs `libxkbcommon-x11`. Without it, the library of windows panics.
- A GPU that is only a program (Mesa has one) no longer draws windows, and without a GPU the window keeps what was already drawing it.
- In WSL, the first window after starting it often makes its desktop crash, and the app closes. The next ones open. It happens when the library of windows draws the title bar again. The desktops of GitHub do not do it, so it looks like an error of WSL.
- Not tried: a real Linux computer, a real GPU, the title bar by eye, the dialogs that open and save files, and a screen reader.

## Not done

- AppImage.
- `dryn inspect --json`.
- Signing from `dryn export`. For now it takes an external tool, such as `signtool`.
- The command `dryn templates`.
- `dev` templates, the name of the app in several languages, and fuzzing with `cargo-fuzz`.
- The `.exe` has not been tried on another computer nor with an antivirus. Without a signature, Windows may warn when it is downloaded.
