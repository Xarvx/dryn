# 0016 — M2 is closed

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

Everything `docs/roadmap.md` lists for M2 is in place, with two known gaps.

## Decision

Close M2 (minimal language). The gaps move forward:

- The bytecode verifier does not check access to private fields. To be done in M4, when bytecode is first loaded from a file.
- Compile-time cycle analysis stays **[Open]**; leaks are reported at run time (record 0014).

## Consequences

- M3 (minimal desktop UI) is next. Its libraries are still **[Open]**.
- M1 stays open for the prototypes that need hardware (record 0010).
