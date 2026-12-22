# 0020 — `label` and `placeholder` of a text field

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

Every widget must have a name for screen readers (`docs/render-spec.md`, section 10). A `Button` uses its text, but a `TextField` had no way to say what it is for.

## Decision

```
TextField value = name label = "Name" placeholder = "Your name":
    on change new: name = new
```

- `label`: the name a screen reader says. It does not show on the screen.
- `placeholder`: a hint in gray that shows while the field is empty.
- A field without `label` compiles, with the warning `W0002`.

## Consequences

- The compiler can now give warnings, which `dryn check` and `dryn run` print. They do not make a command fail.
- `placeholder` does not count as a name: it disappears when writing.
- The same rule can serve `TextArea` and other widgets without a text of their own.
