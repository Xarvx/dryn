# 0024 — The icon of an app, and templates on GitHub (M4)

- Status: **Accepted**
- Date: 2026-12-23
- Decided by: Xarvox (project owner)

## Context

Nothing said how an app names its icon, and where the templates are published was open.

## Decision

- `icon` in the section `[app]` of `dryn.toml` names a PNG inside the project:

```toml
icon = "assets/icon.png"
```

- The PNG is square, of at least 256 pixels on each side. Dryn makes the other sizes.
- Without `icon`, the app has a simple icon of Dryn.
- Templates are published in the releases of the repository of Dryn on GitHub.

Technical details, chosen by the development agent:

- The PNG has at most 2048 pixels on each side and 8 MB. Its path uses `/` and cannot leave the project.
- `png` reads and writes the images and `tar` packs a template into one file. Both are MIT or Apache-2.0.
- The CI leaves each release as a draft. A person looks at it and publishes it.

## Alternatives

- An `.ico` made by the author: more control over the small sizes, but it only serves Windows.

## Consequences

- One image serves every platform.
- An icon with fine details may look blurred at 16 pixels.
- The key that signs the templates and the download from `dryn export` are still to be done.
