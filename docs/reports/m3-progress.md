# M3 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-render`: draw list of rounded rectangles, GPU backend (`wgpu`) and CPU backend (`tiny-skia`). Tests compare both.
- `dryn-text`: shaping, line breaking and measuring with the bundled Noto Sans (OFL, license next to the font). Both backends draw the glyphs; the GPU keeps them in a texture.
- `dryn-layout`: rows, columns and stacks over `taffy`, with `start` and `end`, mirrored for right-to-left.
- `dryn-ui`: `text`, `button`, `row` and `column`; state and messages; clicks, hover, keyboard focus (Tab, Shift+Tab, Enter, Space) and a semantic tree with `lang`.
- DScript: `component`, `prop`, `event` and `emit` (record 0019), `state`, components inside others, component functions, `view`, `if` and `for` in the view, `on click` and `on change`. Widgets: `Text`, `Button`, `TextField`, `TextArea`, `Row`, `Column`, `Stack`, `Box`, `Scroll`. Properties: `fill`, `color` and `radius`, `value`, `label` and `placeholder` (record 0020), `gap`, `padding`, `width`, `height`, `grow`, `align`, `justify`, `lang`.
- `dryn-runtime`: runs a compiled component in a window. `dryn run` uses it when there is a component. In a project it reads `entry` and `name` from `dryn.toml`.
- Text editing, of one line or several: cursor and selection with the keyboard and the pointer, whole characters and words, undo and redo, scrolling of long text (also with the wheel), and text being composed by an input method, with the part being converted underlined thicker.
- Tasks (record 0021): `async fn`, `await`, `spawn`, and the module `files` with the dialogs of the system. The window goes on while a task waits.
- `Scroll`: moves with the wheel and with the arrows, page keys, Home and End. The keyboard brings into sight what it reaches. What is hidden is not drawn and cannot be pressed.
- Screen readers, through `AccessKit` (`accesskit` and `accesskit_winit`, record 0017): roles, names, language, focus, and the text of the fields with its cursor and selection. A reader can press, focus, select, write, and bring into sight what a `Scroll` hides. It costs nothing until one asks; then only what changed is sent.
- Image tests: 11 pictures of the widgets, drawn on the CPU, in `crates/dryn-ui/tests/images`. A test fails if they look different. `DRYN_UPDATE_IMAGES=1` writes them again after a change made on purpose.
- Start: the CPU draws the first frames while the GPU gets ready in another thread.
- `dryn-render`: clipping to a rectangle, on both backends.
- `dryn-platform`: a window that draws only when asked, shows GPU frames, and falls back to the CPU if the GPU fails.

```powershell
cargo run --release -p dryn-cli -- run examples/counter.ds
```

Several counters, each one a component with its own state: `cargo run --release -p dryn-cli -- run examples/counters`.

A list of tasks, with a text field and a list that scrolls: `cargo run --release -p dryn-cli -- run examples/tasks.ds`.

A notepad that opens and saves text files: `cargo run --release -p dryn-cli -- run examples/notes.ds`.

The same counter written in Rust is `cargo run --release -p dryn-ui --example counter`; add `-- --cpu` to draw on the CPU.

## Provisional rules

`docs/dscript-spec.md` does not say these; they wait for approval:

- Without a component in `entry`, the app is the only `pub component` of the file. Two are an error (`E0405`).
- `entry = "main"`, without a component, is still valid for a console program.
- The app cannot have a `prop` (`E0409`): nobody would give it a value.
- A component cannot change its `prop`.
- A component keeps its state while it is shown in the same place. In a `for`, the place is its position: removing the first element moves the states. A way to give each one a key is **[Open]**.
- If `name` has several languages, the title uses `default` of `[i18n]`.
- `TextField value = text:` always shows `value`. Each edit runs `on change new:`, and the text only stays if the app keeps it, as in the Notepad example of the specification. `value` is required.
- `on change:` may leave out the name of the new value.
- In a `TextField`, pasted line breaks become spaces, Tab selects the whole text, and Enter does nothing yet.
- In a `TextArea`, Enter starts a line. Tab moves to the next widget instead of writing a tab, so the keyboard can always leave.
- `fill = true` takes the space left along the parent and all of it across. It exists in `TextArea` and in the widgets that hold others. Without it or a `height`, a `TextArea` shows four rows.
- `Color("#2563EB")` is a color: `#` and six digits, written in the program (`E0232` otherwise). Only `Box` has `color` and `radius` for now. `Color.blue`, which the specification uses, waits for a list of names and their values.
- `Box` places its children like a `Column`.
- `Stack` places all its children with `align` (across) and `justify` (from top to bottom). The last one is on top, and a color hides what is behind from the pointer.
- `Scroll` moves only up and down. It is as tall as its content, up to the space it has. If it is at its end, the wheel moves the `Scroll` around it.
- Each step of the wheel moves 60 logical pixels.
- The text cursor does not blink, so an idle app draws nothing.
- Left and Right follow the order of the text, not the visual one, in bidirectional text (`docs/render-spec.md` has the visual order as a proposal).
- The label of a button never breaks inside a word: next to it, a long text gives way.
- A view has one widget at the top (`E0404`).
- A view cannot change the state, not even through a function (`E0406`).
- A component does not write `self`: it uses its states and functions by name.
- A run-time error closes the app and prints the error.

## Measurements

Windows 10, Intel HD 630, release build, 480 x 320 window with four shapes and no text. One run of each, except Direct3D 12 (two).

| Backend | Working set | Private memory | CPU time in 15 s idle | Frames in 15 s idle |
|---|---|---|---|---|
| GPU, Direct3D 12 (the default) | 128 to 138 MB | 114 to 115 MB | 0 ms | 0 |
| GPU, Vulkan (temporary change) | 112 MB | 62 MB | 47 ms | 0 |
| CPU | 16 MB | 6 MB | 0 ms | 0 |

Time to draw 100 rectangles on the CPU, without showing them: 1.4 ms at 480 x 320, 7.9 ms at 1920 x 1080.

Program size with both backends: 7.4 MB.

With text (a title, a number and two labels), one run of each: GPU with Direct3D 12 140 MB (116 private), CPU 18 MB (7 private). Program size: 10.1 MB of the 15 MB goal.

The Counter, written in Rust, works in a real window: clicks and keys sent to the window gave the expected count. Memory and size are about the same (GPU 141 MB, CPU 18 MB, 10.3 MB program). One run of each.

The Counter in DScript, also driven with clicks and keys in a real 800 x 600 window, uses 135 to 144 MB with the GPU (two runs, right after the clicks). `dryn.exe`, which includes the compiler, is 11.2 MB.

The list of tasks, in a real 800 x 600 window with keys and clicks sent to it: 136 MB with the GPU (118 private) and 0 ms of CPU in 5 s with the cursor in the field. One run. `dryn.exe` is 11.6 MB (11.0 MiB).

Writing in a `TextArea` with 5,000 lines (270 KB), 100 keys: 1.1 and 7.2 ms of CPU for each key, in two runs. Only the paragraph that changes is laid out again. That window uses 158 to 159 MB, over the goal of 150 MB for an empty app. `dryn.exe` is still 11.6 MB.

The notepad with files, in a real window: cancelling, saving to a new file, opening another and opening one that is not text, with the dialogs of Windows. After four dialogs it used 166 to 167 MB (131 to 132 private), probably because the dialogs load parts of Windows, and 0 ms of CPU in 3 s idle. Two runs. `dryn.exe` is 11.8 MB.

The list of tasks inside a `Scroll`, in a real window: 3 to 6 ms of CPU for each step of the wheel with 30 tasks, and 2.6 ms with 1,000 (69 ms before keeping the layout while the state does not change). 135 to 137 MB (118 to 120 private) and 0 ms in 3 s idle. After a change of the state, the whole list is still laid out again.

Screen readers, with a program that uses UI Automation, the interface of Windows that Narrator uses, on a real window: it read the tree of the list of tasks and of the notepad, moved the focus, wrote in a field, selected two words and pressed a button, and the app answered each time. 138 MB (118 private) and 0 ms in 3 s idle with the reader connected. `dryn.exe` is 12.6 MB. **Not** tried by ear with Narrator, nor on Linux and macOS.

Start, from the creation of the process to the first frame, for the Counter and the notepad: **175 to 221 ms** in eight runs, under the goal of 300 ms. Before, waiting for the GPU, it was 528 to 568 ms. The first run after each build takes about 400 ms (one run; 820 ms before), and a start right after turning the computer on has not been measured. The GPU takes over at 550 to 650 ms (once, 1.35 s). Looking at the screen every 18 ms, the change does not flicker. The working set is now 143 to 148 MB (117 to 120 private), some 8 MB more than before, close to the goal of 150 MB. Only tried on Windows.

## Clipboard library

Copy and paste use `arboard` (MIT or Apache-2.0) without its image support. It is not in record 0017 and waits for approval. The alternative is our own code for each system, with `unsafe`. On Windows it adds two small libraries (`clipboard-win` and `error-code`, BSL-1.0).

## Memory

`docs/render-spec.md` asked for less than **40 MB** for an empty app on desktop. With the GPU it is about three times that. With the CPU it is well within. Decided in record 0018: the GPU stays as the default and its goal is 150 MB. The setting to choose the CPU does not exist yet.

## Not done

`let`, `watch` and `view on` in components; values in the events of a component; `t"..."` texts; a font size, which `docs/render-spec.md` does not define; `fill` and `fit`. After each event the **whole** view is described again, instead of only what changed as the specification asks. Dragging the bar of a `Scroll`, and moving it with inertia; trying Linux and macOS. Text uses one font only: other scripts (Japanese, Arabic...) show as boxes, also when an input method writes them, and color emoji are not drawn.

The notepad does not ask before losing changes that are not saved, and the save dialog does not add `.txt`.

For screen readers: the general language of the app, when a widget has no `lang`; announcing messages that appear on their own, such as an error; and the name of a `Scroll`.

In a text field: dragging the scroll bar, which only shows the position; double click, Shift and click, and the context menu. The system clipboard, the shortcuts with Control and a real input method have **not** been tried in the new window: tests cover them only without the system.

`dryn export` will have to include the font license. The fallback when the GPU fails **while running** is written but has not been exercised.
