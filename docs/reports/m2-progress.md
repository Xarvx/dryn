# M2 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-dscript`: lexer, parser, AST with comments, type checker and compiler.
- `dryn-vm`: register machine with copy-on-write values.
- `dryn run <file.ds>` and `dryn check <file.ds>`. 106 tests pass.

`dryn run` covers: `Int`, `Float`, `Bool`, `Text`, `List`, variables and constants, functions, `if`, `while`, `for`, `match`, `enum`, `choice`, `type` (fields only), optional values `T?` with `if let`, and errors with `fail`, `try`, `try:`/`catch` and `or`.

## Not done

`ref type`, `weak`, `Map`, methods, anonymous functions, `import`, the bytecode verifier, `dryn new` and `dryn fmt`. Using one gives an error that says it is not supported.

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
| Building a `choice` value | `Shape.circle(2.0)`, `Shape.empty` |
| Error types | Any type, built with named fields: `fail FileError(message = "x")` |
| A failing call that nothing handles | Compile error |
| `try` at the top level | The program stops with `unhandled error: <message>` |
| One `try:` block | Catches a single error type |
| Features of later milestones | `component`, `async` and the like give error `E0103` |

## Questions for Xarvox

The specification writes `fail FileError("missing")`, without a field name, but every other type is built with named fields. Should a type with a single field accept it without the name?
