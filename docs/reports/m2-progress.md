# M2 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-dscript`: lexer, parser, AST with comments, type checker and compiler.
- `dryn-vm`: register machine with copy-on-write values.
- `dryn run <file.ds>` and `dryn check <file.ds>`. 119 tests pass.

`dryn run` covers: `Int`, `Float`, `Bool`, `Text`, `List`, variables and constants, functions, `if`, `while`, `for`, `match`, `enum`, `choice`, `type` and `ref type` with methods, `weak` fields, `drop`, optional values `T?` with `if let`, and errors with `fail`, `try`, `try:`/`catch` and `or`.

## Not done

Compile-time cycle analysis (`dryn run` only warns about objects never freed), methods without `self`, `Map`, methods, anonymous functions, `import` and the bytecode verifier. Using one gives an error that says it is not supported.

## Limits of this version

- A function that returns a value needs `-> Type`; it is not inferred yet.
- Functions do not see top-level variables, only constants.
- A default value cannot create another `type`: `balance: Money = Money()` is rejected.
- Calling a changing method on a value copies it first.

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
| Error types | Any type: `fail FileError("x")` |
| A failing call that nothing handles | Compile error |
| `try` at the top level | The program stops with `unhandled error: <message>` |
| One `try:` block | Catches a single error type |
| Methods inside a type | Fields go bare; other methods need `self.` |
| `let` holding an object | Its fields can change; the name cannot be reassigned |
| `self` method of a `ref type` | Cannot change its own fields |
| `weak` | Only as a field of a `type` or `ref type` |
| Program stopped by an error | No more `drop` blocks run |
| `dryn new` | A console project: `dryn.toml`, `src/main.ds`, `.gitignore`; `entry = "main"` |
| `dryn run` without a file | Runs `src/main.ds` of the project in this folder |
| `dryn fmt` | Fixes spaces and blank lines (at most one); line breaks and indentation stay |
| Features of later milestones | `component`, `async` and the like give error `E0103` |
