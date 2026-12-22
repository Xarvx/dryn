# 0015 — How a `Map` is used

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/dscript-spec.md` shows how to write a `Map[K, V]` but defines no operation on it.

## Decision

| Use | Effect |
|---|---|
| `m[key]` | Reads a `V?`: `none` if the key is missing |
| `m[key] = value` | Adds or changes |
| `m.remove(key)` | Removes the key, if present |
| `m.len()` | Number of entries, as for lists |
| `for key in m:` | Visits the keys in the order they were added |

Keys are `Int`, `Text`, `Bool` or an `enum`. A `Map` copies on write, like a list.

## Consequences

- A value type cannot be optional, so `none` always means "missing".
- To change a value, read it with `if let` and assign it again: `m[key] += 1` and `m[key].push(x)` do not compile.
- A removed key added again goes to the end.
- Two maps are equal when they have the same entries, in any order.
