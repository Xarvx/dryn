# 0019 — A component tells its parent with `event` and `emit`

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

A component receives data with `prop`, but `docs/dscript-spec.md` gave no way to tell whoever uses it that something happened.

## Options

1. `event` and `emit`, answered with the same `on` as a button.
2. A function passed as a `prop`. No new words, but there would be two ways to answer an event.

## Decision

Option 1.

```
pub component Tally:
    pub prop title: Text
    pub event removed

    view:
        Button "Remove {title}":
            on click: emit removed

# whoever uses it, in its own view
Tally title = "Apples":
    on removed: count -= 1
```

## Consequences

- It reads like `on click` and becomes the same kind of block.
- An event is private by default, like everything else. `pub event` lets other components listen.
- `event` and `emit` are only special right before a name. They still work as names of variables.

## Details chosen when implementing

- The answer runs right where `emit` is, and then the component continues.
- An event nobody listens to is ignored.
- A view cannot emit, not even through a function (`E0406`).
- An event carries no value yet. The syntax to send one is **[Open]**.
