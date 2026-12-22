# 0013 — A type with one field may omit its name

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/dscript-spec.md` writes `fail FileError("missing")`, while other types are built with named fields.

## Decision

A `type` with exactly one field may be built without naming it: `FileError("missing")`. The named form stays valid.

## Consequences

- Types with two or more fields still need names.
- Visibility applies as before: a private field cannot be set from outside.
