# M1 report: I1, plurals and formats with `icu4x`

Status: **passed**, except currency (see below). Plurals, numbers, dates, trimmed size and loading from a blob all passed.
Code: `prototypes/i1-icu/` (disposable, outside the workspace). Crate: `icu` 2.4.0 (Unicode-3.0, allowed).

## Result

| Criterion | Result |
|---|---|
| Plural categories match CLDR | Passed. `en`: one/other. `es`: one/other and `many` for 1,000,000. `ar`: zero, one, two, few (3), many (11), other (100), all six. `ja`: always other |
| Number formatting | `1,234,567` (en, ar, ja here), `1.234.567` (es) |
| Date formatting | `December 20, 2026`, `20 de diciembre de 2026`, Arabic and `2026年12月20日` |
| Data size under 2 MB | Passed with margin. A release binary (size-optimized, LTO, stripped) with plurals, decimals and dates for **every** locale compiled in weighs 996 KB. Data for four languages will be a fraction of that |

## Trimmed blob and loading (measured)

- The blob was generated with `icu4x-datagen` 2.4.0 (`--format blob`), only the markers used by the
  prototype binary (`--markers-for-bin`) and only `en`, `es`, `ar`, `ja`.
- Size: **235,322 bytes** (about 230 KB), or about **26 KB** compressed with zlib. This is far below the 2 MB budget
  (plurals, decimals and long dates; add some room for other formats).
- `prototypes/i1-icu/src/bin/blob.rs` reads the blob from bytes at run time (`BlobDataProvider`) and gives the same
  plural, number and date results as the compiled-data build. A language missing from the blob (`fr`) returns an
  error, with no panic. Because the provider takes plain bytes, the blob can be a section of the `.dpk` payload.

## Not covered

1. **Currency** formatting is in `icu_experimental`, which is not a stable API. Decide whether to depend on it,
   wait, or format currency with an own small table.
2. Only long dates (`YMD::long`) and decimals were checked. Time, relative time and lists are untested.

## Conclusion

No reason to change the decision to use `icu4x`. The 2 MB budget is safe with a large margin, and loading from
the payload works. The `dryn export` step will run the datagen library for the app's languages.
