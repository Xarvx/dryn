# 0022 — M3 is closed

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

Everything in the output list of M3 in `docs/roadmap.md` is in place: the Counter, no drawing while idle, image tests on the CPU, and memory and start measured against the goals. The measurements are in `docs/reports/m3-progress.md`, taken on Windows only.

## Decision

- Close M3 (minimal desktop UI).
- Accept the provisional rules of its report. They move to `docs/dscript-spec.md`, section 13.
- Accept `arboard` (MIT or Apache-2.0) for copy and paste.

What is missing moves forward, without a milestone yet:

- Trying Linux and macOS.
- Updating only the part of the view that changes. Today the whole view is described again.
- `Color.blue`, a font size, and `t"..."` texts (these with i18n, M7).
- Listening to an app with Narrator, and trying copy and paste in the real window.

## Consequences

- M4 (desktop packaging) is next: the Notepad as an `.exe` that works without installing Dryn.
- M1 stays open for the prototypes that need hardware (record 0010).
