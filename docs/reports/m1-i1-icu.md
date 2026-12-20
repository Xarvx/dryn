# M1 report: I1, plurals and formats with `icu4x`

Status: **partly passed**. Plurals, numbers, dates and size passed. Lazy loading and currency are not tested.
Code: `prototypes/i1-icu/` (disposable, outside the workspace). Crate: `icu` 2.4.0 (Unicode-3.0, allowed).

## Result

| Criterion | Result |
|---|---|
| Plural categories match CLDR | Passed. `en`: one/other. `es`: one/other and `many` for 1,000,000. `ar`: zero, one, two, few (3), many (11), other (100), all six. `ja`: always other |
| Number formatting | `1,234,567` (en, ar, ja here), `1.234.567` (es) |
| Date formatting | `December 20, 2026`, `20 de diciembre de 2026`, Arabic and `2026年12月20日` |
| Data size under 2 MB | Passed with margin. A release binary (size-optimized, LTO, stripped) with plurals, decimals and dates for **every** locale compiled in weighs 996 KB. Data for four languages will be a fraction of that |

## Not covered (must be done before closing I1)

1. **Lazy loading from the payload** (`icu_provider_blob` 2.4.0 exists, same license). Not exercised yet.
   It needs a data blob generated for the app's languages (`icu_provider_export`), which is the planned
   `dryn export` step.
2. **Currency** formatting. It is in `icu_experimental`, which is not a stable API. Decide whether to
   depend on it, wait, or format currency with an own small table.
3. **Trimmed blob measurement.** The 996 KB figure is a ceiling, not a measurement of a trimmed blob.

## Conclusion

No reason to change the decision to use `icu4x`. The 2 MB budget looks safe. Next step (inside I1, small):
generate a blob for `en`, `es`, `ar`, `ja`, load it at run time and measure its exact size.
