# 0027 — Dryn starts its own AppImages (M4)

- Status: **Accepted**
- Date: 2026-12-26
- Decided by: Xarvox (project owner)

## Context

An `.AppImage` is a program followed by an image, which is a file with other files inside. The official program opens the image as if it were a disk and starts the app that is there. It contains `libfuse`, under the license LGPL-2.1, which is not in the list of allowed ones, and it needs a component of the system (FUSE) that not every Linux has.

## Decision

- The program of the template starts the app itself. The official one is not used.
- The image is still there, with the icon and the data of the app, so that desktops and tools recognize the file.

Technical details, chosen by the development agent:

- The payload goes inside the program, before the list of sections that closes it. A tool that copies only the program takes the app with it.
- The image is not compressed and holds four small files. Dryn writes it with about 100 lines of its own instead of a library: `backhand`, the one of prototype S3, would bring several packages to use a small part of them.
- `id` in `dryn.toml` is checked when an app is packed, because it gives names to files. It has two or more parts joined with `.`, and each one starts with a letter and has letters without accents, digits, `-` or `_`.
- The window tells the system the `id` of its app. Linux finds its icon with it.
- Programs are compiled as one piece (`lto = "fat"` and `codegen-units = 1`). They are a fifth smaller. GitHub, which makes what is published, takes the same time; a small computer takes longer.

## Alternatives

- The official program: every tool knows it, but it needs an approval for LGPL-2.1, and FUSE on every computer.
- Only a program, without the image: simpler, but the app would have no icon nor name in the menus.
- Compiling the parts that run less often for size: 1.8 MB less, but opening an app would take longer.
- Ending the program at once when it fails (`panic = "abort"`): 1.3 MB less, but it changes what happens after an error.

## Consequences

- An app needs nothing installed to start, not even FUSE.
- Some tools ask the program for its files with options such as `--appimage-extract`. It answers that it does not have them. The tools that read the image on their own work.
- `docs/plugins-spec.md` put native plugins inside the image. Nothing opens it now, so their place in an AppImage is open again.
