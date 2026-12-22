# 0007 — DScript lexical rules and Unicode identifiers

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

Prototype V2 had to fix points that `docs/dscript-spec.md` did not state (`docs/reports/m1-v2-lexer.md`).

## Options

| Option | Pros | Cons |
|---|---|---|
| ASCII identifiers only | Simple, no extra data | Rejects names like `año` |
| Unicode identifiers (UAX #31) | Fits a multi-language engine | Two small dependencies; look-alike characters are possible |

## Decision

The eight lexical rules of the V2 report are accepted. Identifiers follow Unicode UAX #31 and are compared after NFC normalization.

## Consequences

- `docs/dscript-spec.md` section 2 states the rules.
- `dryn-dscript` depends on `unicode-ident` and `unicode-normalization`.
- A warning for look-alike identifiers is left for later.
