# 0021 — Tasks and the module `files`

- Status: **Proposal**
- Date: 2026-12-22
- Proposed by: development agent. Xarvox approved starting this part before M7 and that the window must not freeze while it reads or saves. The details below wait for approval.

## Context

The Notepad (M4) needs to open and save files, but `async`, `await`, `spawn` and `files` were planned for M7. The specification also contradicted itself:

- Section 12 says that files are waited for with `await`. The Notepad example read and wrote them without it, which would freeze the window.
- The example used `try` in functions that do not declare `fails`. The language rejects that.

## Decision

- Part of M7 moves to M3: `async fn`, `await`, `spawn call()`, `spawn:` and four functions of `files`.

| Function | Gives |
|---|---|
| `await files.pick_open()` | `Text?`: a path, or `none` if the user cancels |
| `await files.pick_save()` | `Text?`: a path, or `none` if the user cancels |
| `await files.read_text(path)` | `Text`, or fails with `files.FileError` |
| `await files.write_text(path, text)` | Nothing, or fails with `files.FileError` |

- The four need `await`. `FileError` has a `message`.
- A task starts when the event that launched it ends, before the view is described again.
- A task gets a copy of the variables around it. It uses the `state` directly.
- A task has nobody to give an error to: it must handle it inside with `try:` and `catch`, or with `or`. Otherwise the program does not compile.
- `files` is a name of the language: a file `files.ds` of the project cannot be imported.
- Files are read and written one by one, in order, on a thread of their own. Closing the window waits for what is being saved.
- The dialogs are those of the system, through `rfd` (MIT). `pollster` (MIT or Apache-2.0), which `wgpu` already used, waits for them.

## Alternatives

- `files.read_text()` without `await`, as in the old example: simpler to write, but a slow disk or a network folder freezes the window.
- Our own code for the dialogs of each system: no dependency, but much more code, with `unsafe`.

## Consequences

- The Notepad example of the specification handles its errors with `try:` and `catch`.
- `Task[T]`, `.cancel()`, `offload`, channels and `shared` stay in M7.
- A console program cannot wait for `files` yet (`R0008`).
- Only UTF-8 text is read.
