# M2 progress

Date: 2026-12-22. Status: **closed** (record 0016).

## Done

- `dryn-dscript`: lexer, parser, AST with comments, type checker and compiler.
- `dryn-vm`: register machine with copy-on-write values.
- `dryn run <file.ds>` and `dryn check <file.ds>`. 143 tests pass.

`dryn run` covers: `Int`, `Float`, `Bool`, `Text`, `List`, variables and constants, functions, `if`, `while`, `for`, `match`, `enum`, `choice`, `type` and `ref type` with methods, `weak` fields, `drop`, optional values `T?` with `if let`, and errors with `fail`, `try`, `try:`/`catch` and `or`.

## Not done

Compile-time cycle analysis (`dryn run` only warns about objects never freed), methods without `self`, anonymous functions, the standard library (`ui`, `files`, ...) and type checks in the bytecode verifier. Using one gives an error that says it is not supported.

## Demo and what is left to close M2

`dryn run examples/library` is the demo: a small library in three files. Its output is checked by a test.

Everything `docs/roadmap.md` lists for M2 is in place, with the gap in the verifier described below. The project owner closed the milestone (record 0016).

## Text and tree

`to_source` in `dryn-dscript` writes an AST back as text. Parsing it again gives the same AST, comments included; tests check every example and every pair of operators. It does **not** keep blank lines, redundant parentheses or how a literal was spelled, because the AST does not store them. Blocks (M6) must not rewrite a whole file this way, or the user's blank lines would be lost.

Found while writing the demo:
- Every type with private fields needs a `pub` function in its file to create it.
- Lists have no way to remove or look for an element; the specification defines none.

## Bytecode verifier

Programs are verified before they run: registers, jumps and tables, calls to private functions and methods, and creating an object with private fields from another file.

**Missing:** register types, so access to private **fields** (and creating private value types) is not verified. The bytecode needs type information for that; it fits with defining the `.dpk` format (M4), the first time bytecode is loaded from disk.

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
| Where `import a.b` looks | `a/b.ds` next to the entry file; names match exactly, also on Windows |
| `import a.b` without `as` | Used as `a.b.name` |
| An imported file | Declarations only |
| Files importing each other | Allowed |
| A type with private fields | Only its own file can build it |
| Features of later milestones | `component`, `async` and the like give error `E0103` |
