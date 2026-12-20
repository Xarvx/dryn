# 0006 — `symphonia` (MPL-2.0) allowed in experiments only

- Status: **Accepted**
- Date: 2026-12-20
- Decided by: Xarvox (project owner)

## Context

`symphonia` is the main pure-Rust audio decoder. Its license is MPL-2.0, which is not in the allowed list.
Prototype M-1 needs a decoder to measure audio playback.

## Decision

Prototypes may use `symphonia` as an experiment. It does not enter the product workspace.
Using it in a product crate needs a new approval, after the experiment reports what it costs and what the alternatives are
(system decoders first, as `docs/services-spec.md` says).

## Consequences

- Prototypes live outside the workspace, so `cargo deny` on the workspace is not affected.
- The M-1 report must state the MPL-2.0 obligations (source of modified MPL files stays available) before any product use.
