# 0026 — The first preview, 0.1.0-alpha.1 (M4)

- Status: **Accepted**
- Date: 2026-12-26
- Decided by: Xarvox (project owner)

## Context

The name and the scope of the first public release were open. Without a published version, the download of templates could not be tried, and whoever wanted to use Dryn had to compile it.

## Decision

- The first version is `0.1.0-alpha.1`. It is published before M4 is closed, and marked as a preview on GitHub.
- It contains `dryn.exe` for 64-bit Windows and the signed template.
- It promises nothing stable.

Technical details, chosen by the development agent:

- Every crate has the same version as Dryn. Nothing is published on crates.io.
- `dryn-<version>-windows-x64.zip` holds `dryn.exe`, the license of Dryn and those of the software it contains. `cargo xtask cli <folder>` makes them.
- The hash of the ZIP is in the signed list too.
- A version with a hyphen is marked as a preview.

## Alternatives

- Waiting for AppImage and the end of M4: a rounder first version, but the way of publishing would stay untried until then.

## Consequences

- `dryn.exe` has no certificate of Windows. Windows may warn when it is opened.
- What 0.1.0 contains is still open.
