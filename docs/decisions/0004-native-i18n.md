# 0004 — Native multi-language support

- Status: **Accepted**
- Date: 2026-12-20
- Decided by: Xarvox (project owner)

## Context

Translating an app usually needs spreadsheets or external tools.
The owner wants the whole flow centralized in Dryn.

## Options

| Option | Pros | Cons |
|---|---|---|
| Native i18n with its own Studio section | One flow, text files friendly to Git, no external tools | More work in Studio and CLI |
| Library or plugin only | Less core work | Each app solves it differently |
| External services only | Existing tooling | Dependency on third parties, privacy, cost |

## Decision

Dryn supports several languages natively.
Studio has a first-level "Translations" section.
Import and export of PO, XLIFF, CSV and JSON is optional.
Machine translation is not built in.

## Consequences

- New crate `dryn-i18n` and new document `docs/i18n-spec.md`.
- Layout uses logical properties (`start`, `end`) from M3.
- Catalogs are compiled into the payload. Regional data is trimmed to the app languages.
- See `docs/i18n-spec.md` for the full design and open questions.
