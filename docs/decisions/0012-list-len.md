# 0012 — The length of a list is `len()`

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/dscript-spec.md` did not say how to ask a list for its number of elements.

## Decision

`items.len()` returns it as an `Int`.

## Consequences

- The specification states it.
- It covers lists only. The length of `Text` is still undefined.
