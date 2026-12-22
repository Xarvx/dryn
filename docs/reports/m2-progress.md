# M2 progress: lexer and parser

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-dscript`: lexer (74 cases, Unicode identifiers) and parser with AST that keeps comments.
- Errors have a code, line, column and, when useful, a suggestion.
- `dryn check <file.ds>` checks **syntax only**.
- The parser rejects overly deep or long code instead of crashing (64 nested levels, 256 links in one chain).

## Not done

Name resolution, visibility checks, types, bytecode, the VM, `dryn run`, `dryn new` and `dryn fmt`.

## Provisional choices (not in the specification)

| Choice | What the parser does now |
|---|---|
| Escapes in text | `\n`, `\t`, `\r`, `\"`, `\\`, `\{`, `\}` |
| Matching a `choice` case | `name(a, b):` |
| Features of later milestones | `component`, `async` and the like give error `E0102` |

## Questions for Xarvox

1. **Negation.** The specification has no way to say "not". Proposal: the word `not`, like `and` and `or`.
2. **Console output.** The examples use `show(...)` without defining it. Proposal: `print(...)` for the console and keep `show` out of the core.
3. **Virtual machine.** It is still marked **[Open]** in the specification. Proposal: register-based, as measured in V1.
