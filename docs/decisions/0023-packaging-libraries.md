# 0023 — Libraries and first rules for packaging (M4)

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/payload-spec.md` decides the format (CBOR, `zstd`, BLAKE3, CRC, SHA-256), but not the libraries. M4 needs them to export an `.exe`.

## Decision

| Part | Library | License |
|---|---|---|
| Bytecode as bytes | `serde` and `postcard` 1 | MIT or Apache-2.0 |
| Manifest and index, in CBOR | `ciborium` | Apache-2.0 |
| Compression | `zstd` (the C library, compiled into Dryn) | BSD-3-Clause; its binding, MIT or Apache-2.0 |
| Hash of each entry | `blake3` | CC0-1.0 or Apache-2.0 |
| Check of the trailer | `crc32fast` | MIT or Apache-2.0 |
| Hash of the templates | `sha2` | MIT or Apache-2.0 |
| Version data in the `.exe` | `editpe`, tried in M1 | BSD-2-Clause |

Dryn reads and writes the container itself: it is short.

Also accepted, now in `docs/payload-spec.md`:

- The bytecode of an app is one chunk for the whole program for now, instead of one for each module.
- The rules about names, places and versions of `dryn export windows` (sections 4, 6 and 7).

## Consequences

- Compiling Dryn needs a C compiler, because of `zstd`. Whoever only uses Dryn does not need it. `ruzstd`, in pure Rust, avoids it, but it compresses less.
- The licenses file of each export is made by our own code in `xtask`, without `cargo-about`: nothing to install.
