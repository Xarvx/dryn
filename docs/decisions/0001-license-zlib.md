# 0001 — zlib license and owner

- Status: **Accepted**
- Date: 2026-12-20
- Decided by: Xarvox (project owner)

## Context

Dryn is open source and public.
The Dryn runtime is embedded in every app that users export.
The owner preferred zlib. MIT or another license was acceptable if the project direction required it.

## Options

| Option | Pros | Cons |
|---|---|---|
| zlib | No license notice required in binaries. Free commercial use. Simple | No explicit patent grant |
| MIT | Well known | Requires the notice in copies. Affects every exported app |
| MIT + Apache-2.0 | Patents covered. Rust standard | Two texts. Notices required in binaries |
| Copyleft (GPL, MPL) | Protects the open code | Binds exported apps. Conflicts with the goal |

## Decision

Use **zlib** (SPDX: `Zlib`).
Copyright holder: "Xarvox and the Dryn contributors".

## Consequences

- Every source file starts with `// SPDX-License-Identifier: Zlib`.
- Every `Cargo.toml` declares `license = "Zlib"`.
- Dependencies must use a compatible license. The allowed list is in `CLAUDE.md`.
- `dryn export` includes a third-party licenses file in every app.
- There is no explicit patent grant. The owner accepts this.
- The license grants no trademark rights. "Dryn", "DScript" and "Xarvox" are reserved.
- Changing the license later needs the agreement of all contributors.
  This is why a developer certificate of origin (DCO) is required from day one.
