# 0003 — Project languages

- Status: **Accepted**
- Date: 2026-12-20
- Decided by: Xarvox (project owner)

## Context

The project is public and open source, and needs external contributors.
The first documents were written in Spanish.

## Decision

- **Code** is in English: identifiers, comments and commit messages.
- **Documentation** is in English (canonical version).
- Every document also has a **Spanish version** under `docs/es/`.
- Code examples are identical in both versions, written in English. Only the prose changes language.
- Product texts (CLI, compiler and Studio messages) use the Dryn translation system
  (see `docs/i18n-spec.md`). Initial languages: English (base) and Spanish.

## Consequences

- A change to an English document updates its Spanish mirror in the same change.
- Each file in `docs/es/` starts with `<!-- source: <path> | hash: <short hash> -->`.
- `cargo xtask docs-sync` fails if a mirror is missing and warns if its hash is stale.
- The pull request template has a "Spanish mirror updated" checkbox.
- Terms are kept consistent through `docs/glossary.md`.
