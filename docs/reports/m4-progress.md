# M4 progress

Date: 2026-12-26. Status: **in progress.**

## Done

- `dryn-pack`: writes and reads `.dpk` files. The reader checks versions, limits and hashes; tests cut the file and change each of its bytes.
- `dryn-vm`: programs as bytes, with a version. An exported app carries no lines nor names of functions.
- `dryn-runtime` is also a program: it runs the app that is in its own file. It starts windowed apps and console programs. An error shows in a dialog of the system.
- `cargo xtask template`: compiles the runtime and leaves the template, with its hashes and the licenses of what it contains, in `~/.dryn/templates` (or in `DRYN_HOME`).
- `dryn export windows [project]`: writes `build/windows/<name>.exe` and `THIRD-PARTY-LICENSES.txt`, with the name and version that Windows shows. Two exports give the same bytes.
- `dryn export linux [project]`: writes `build/linux/<name>.AppImage`, also from Windows. It starts on its own, without the official program of AppImage (record 0027).
- `dryn build` writes only the `.dpk`, and `dryn inspect` shows what a `.dpk` or an exported app contains and checks it.
- A signed `.exe` finds its app: the signature that follows it is skipped. Tried with `signtool` and a test certificate.
- Private fields (left from M2): each access says the type of the value. The verifier checks that the field is public or that the function is a method of that type, and the machine checks that the value really is of that type. Creating a `type` with private fields from another file is rejected too.
- `icon` in `dryn.toml`: the `.exe` and the window show it. Without it, they show a simple icon of Dryn (record 0024).
- A CI job makes the files of a tag, signs them and leaves them in a draft release. The preview `0.1.0-alpha.1` was published with it (record 0026).
- `dryn export` downloads the template the first time and checks its signature (record 0025). Tried with the published preview: `dryn.exe` from the ZIP, a new project and the Notepad work. The first export took 6 s with the download and the next one 0.2 s.
- Programs carry the C runtime (`crt-static`): without it, the `.exe` asked for `VCRUNTIME140.dll`, which a new Windows does not have.

## Try it

```
cargo xtask template
cargo run -p dryn-cli -- export windows examples/notes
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
| Export | 1.7 s for Linux and 2.3 s for Windows, with `dryn` compiled without optimizations |
| Size of the `.exe` | 10.2 MB, under the goal of 15 MB. It was 11.6 before programs were compiled as one piece |
| Memory in use | 135 MB (117 private); no work while idle |

Copied alone to an empty folder, it opens and closes well. If a byte of the app changes, a dialog says that it is damaged. This computer has the development tools, so it is **not** a clean one. The template no longer contains the folders of the computer that compiled it.

## Linux

Each time a version is prepared, `.github/try-linux.sh` tries the exported apps in Ubuntu 22.04 and 26.04, without a screen. Nothing is published if something fails:

- The Notepad opens 5 times on Wayland and 5 on X11, draws its window and tells the system its `id`.
- `unsquashfs`, 7-Zip and Linux itself open the image, and `desktop-file-validate` accepts the data of the app.
- It also starts from the files of its image, and from a copy in memory of the program alone, which is what AppImageLauncher makes.

By hand, in Ubuntu 26.04 with WSL 2, on Wayland:

| What | Result |
|---|---|
| Size of the `.AppImage` | 13.0 MB, under the goal of 15 MB. It was 16.1 before programs were compiled as one piece. The template takes 4.5 MB to download |
| Memory in use | 77 MB (9 private); no work while idle |
| The same project exported from Windows and from Linux | The same bytes |

- 7-Zip opens the image on its own but not the `.AppImage`: it only looks in the first 8 MB of a file. Gear Lever then uses `unsquashfs`.
- It needs glibc 2.35 (Ubuntu 22.04 or newer) because it is compiled there.
- On X11 it needs `libxkbcommon-x11`. Without it, the library of windows panics.
- In WSL, the first window after starting it often makes its desktop crash, and the app closes. The next ones open. It happens when the library of windows draws the title bar again. The desktops of GitHub do not do it, so it looks like an error of WSL.
- Not tried: a real Linux computer, a real GPU, the title bar by eye, the dialogs that open and save files, a screen reader, and the tools that add an app to the menu. For those, only what they do with the file was repeated.

## Not done

- The template of Linux is not published yet: it goes with the next version.
- `dryn inspect --json`.
- Signing from `dryn export`. For now it takes an external tool, such as `signtool`.
- The command `dryn templates`.
- `dev` templates, the name of the app in several languages, and fuzzing with `cargo-fuzz`.
- The `.exe` has not been tried on another computer nor with an antivirus. Without a signature, Windows may warn when it is downloaded.
