# 0005 — Allow BSL-1.0 dependencies

- Status: **Accepted**
- Date: 2026-12-20
- Decided by: Xarvox (project owner)

## Context

Prototype S3 (`backhand`, SquashFS) pulls `xxhash-rust` under BSL-1.0 (Boost Software License).
`cargo deny` rejected it because the license was not in the allowed list.
BSL-1.0 is permissive and close to MIT. It does not require a notice in binaries.

## Options

| Option | Pros | Cons |
|---|---|---|
| Allow BSL-1.0 | Keeps `backhand` and pure-Rust packaging | One more license to track |
| Reject it | Shorter list | Needs `mksquashfs` or another crate for AppImage |

## Decision

BSL-1.0 is an allowed dependency license, like the others in the list.

## Consequences

- `CLAUDE.md`, `CONTRIBUTING.md` and `deny.toml` add `BSL-1.0` to the allowed list.
- No other license changes. MPL-2.0, LGPL, GPL, AGPL and licenses without SPDX still need approval.
