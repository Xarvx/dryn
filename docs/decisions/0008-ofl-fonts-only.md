# 0008 — Allow the SIL OFL for fonts only

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

The renderer needs a bundled font so text is identical on every platform. Good open fonts use the SIL Open Font License, which was not allowed.

## Decision

SIL OFL 1.1 (`OFL-1.1`) is allowed for **font files only**. It is not allowed for code dependencies.

## Consequences

- `CLAUDE.md` and `CONTRIBUTING.md` state the exception. `deny.toml` does not change, because it audits crates.
- A bundled font keeps its license file and appears in the third-party licenses file of every export.
