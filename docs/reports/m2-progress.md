# M2 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-dscript`: lexer, parser, AST with comments, type checker and compiler.
- `dryn-vm`: register machine with copy-on-write values.
- `dryn run <file.ds>` and `dryn check <file.ds>`. 102 tests pass.

`dryn run` covers: `Int`, `Float`, `Bool`, `Text`, `List`, variables and constants, functions, `if`, `while`, `for`, `match`, `enum` and `type` (fields only).

## Not done

`ref type`, `weak`, `choice`, `T?` and `none`, `try`/`fail`, `Map`, methods, anonymous functions, `import`, the bytecode verifier, `dryn new` and `dryn fmt`. Using one gives an error that says it is not supported.

## Limits of this version

- A function that returns a value needs `-> Type`; it is not inferred yet.
- Functions do not see top-level variables, only constants.

## Provisional choices (not in the specification)

| Choice | What the parser does now |
|---|---|
| Escapes in text | `\n`, `\t`, `\r`, `\"`, `\\`, `\{`, `\}` |
| Matching a `choice` case | `name(a, b):` |
| Integer overflow and division by zero | The program stops with an error |
| `Int / Int` | Gives an `Int`, dropping the remainder |
| `+` with `Text` | Not allowed; use `"{a}{b}"` |
| `for` over a list | Walks the list as it was when the loop began |
| Printing a list or a `type` | Not allowed yet |
| Features of later milestones | `component`, `async` and the like give error `E0102` |

## Questions for Xarvox

The specification does not say how to ask a list for its length. Proposal: `items.len()`.
