# 0014 — Cycles are reported when the program runs

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/dscript-spec.md` asks for a compile error on possible cycles between `ref type`, but leaves the analysis rules open. A rule based only on types would reject the specification's own `Node` with `children: List[Node]`.

## Decision

First, report real leaks: when `dryn run` finishes, it warns (`W0001`) about objects that were never freed, with the type, the count and the line that created one.

The compile-time analysis stays **[Open]**. It is postponed, not dropped.

## Consequences

- No false alarms, but nothing is reported before running, nor for a program stopped by an error.
- `drop` does not run for leaked objects.
