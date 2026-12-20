# M1 report: V2, lexer with `INDENT`, `DEDENT` and `:` blocks

Status: **passed**. Code: `prototypes/v2-lexer/` (disposable, outside the workspace).

## Result

| Criterion | Target | Result |
|---|---|---|
| Hard cases | at least 50 | 74 cases, all pass |
| Fuzzing | no panics | 600,000 mutations, 200,000 random inputs, every prefix of the corpus: no panic, invariants hold |
| Speed | not defined | 2.6 MB of blocks in 131 ms, 1M unclosed `(` in 191 ms, 5 MB string in 6 ms |

Fuzzing is a seeded mutation fuzzer inside `cargo test`, not `cargo-fuzz`: libFuzzer needs nightly Rust
and is not practical on the Windows MSVC development machine. It can be added in CI on Linux later.

## Rules the prototype fixes (proposed additions to `docs/dscript-spec.md`)

These were not fully stated in the spec. Xarvox should confirm them; none contradicts a **[Decided]** item.

1. Indent is exactly 4 spaces per level. A tab in code is an error. Any other width is an error.
2. A line ending in `:` (a trailing comment is ignored) opens a block; the next logical line must be
   exactly one level deeper. A line that does not open a block cannot be followed by a deeper line.
3. Newlines inside `()`, `[]`, `{}` never end a statement. Outside brackets a line ending in `,`, `+`,
   `and` or `or` continues on the next line.
4. Blank lines and comment-only lines never affect layout, whatever their indentation.
5. `{expr}` inside a string may contain nested strings (limit 64 levels, so hostile input cannot overflow).
   A single `{` that is not closed is an error; a literal brace is written `\{`.
6. Triple-quoted strings keep their content, tabs and newlines untouched.
7. Identifiers are ASCII only for now. Non-ASCII is allowed in strings and comments.
8. CRLF equals LF. A lone `\r` is an error. A leading BOM is skipped.

## Ambiguities found

- `a -> b` needs `->` as one token; `5.seconds` lexes as `5 . seconds` (a method on an integer), while
  `1.5.seconds` is a float then a method. The spec should say so.
- Continuation after `-`, `*` or `/` is not supported, because `-x` starts a valid statement. Only `+`, `,`,
  `and`, `or` continue. Proposal: keep it this way and use brackets for the rest.
- Non-ASCII identifiers (for example Spanish names with `ñ`) are rejected. Decide whether to allow
  Unicode identifiers (UAX #31) before M2.

## Not covered

Parsing (the lexer only). Error messages are codes, not yet translated text. Unicode identifiers.
