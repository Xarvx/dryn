# 0011 — `not`, `print` and a register VM

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

Writing the M2 parser showed gaps in `docs/dscript-spec.md`: no negation, no console output, and the VM kind still open.

## Decision

1. Negation is the word `not`. It binds looser than comparisons and tighter than `and`.
2. `print(value)` writes one line to the console.
3. The VM is **register-based**, as measured in prototype V1.
4. Text accepts the escapes `\n`, `\t`, `\r`, `\"`, `\\`, `\{` and `\}`.
5. A `choice` case is matched with `name(a, b):`.

## Consequences

- `docs/dscript-spec.md` states these points.
- `not` is a reserved word.
