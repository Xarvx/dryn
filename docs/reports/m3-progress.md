# M3 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-render`: draw list of rounded rectangles, GPU backend (`wgpu`) and CPU backend (`tiny-skia`). Tests compare both.
- `dryn-text`: shaping, line breaking and measuring with the bundled Noto Sans (OFL, license next to the font). Both backends draw the glyphs; the GPU keeps them in a texture.
- `dryn-layout`: rows and columns over `taffy`, with `start` and `end`, mirrored for right-to-left.
- `dryn-ui`: `text`, `button`, `row` and `column`; state and messages; clicks, hover, keyboard focus (Tab, Shift+Tab, Enter, Space) and a semantic tree with `lang`.
- DScript: `component`, `prop`, `state`, components inside others, component functions, `view`, `if` and `for` in the view, and `on click`. Widgets: `Text`, `Button`, `Row`, `Column`. Properties: `gap`, `padding`, `width`, `height`, `grow`, `align`, `justify`, `lang`.
- `dryn-runtime`: runs a compiled component in a window. `dryn run` uses it when there is a component. In a project it reads `entry` and `name` from `dryn.toml`.
- `dryn-platform`: a window that draws only when asked, shows GPU frames, and falls back to the CPU if the GPU fails.

```powershell
cargo run --release -p dryn-cli -- run examples/counter.ds
```

Several counters, each one a component with its own state: `cargo run --release -p dryn-cli -- run examples/counters`.

The same demo written in Rust is `cargo run --release -p dryn-ui --example counter`; add `-- --cpu` to draw on the CPU.

## Provisional rules

`docs/dscript-spec.md` does not say these; they wait for approval:

- Without a component in `entry`, the app is the only `pub component` of the file. Two are an error (`E0405`).
- `entry = "main"`, without a component, is still valid for a console program.
- The app cannot have a `prop` (`E0409`): nobody would give it a value.
- A component cannot change its `prop`.
- A component keeps its state while it is shown in the same place. In a `for`, the place is its position: removing the first element moves the states. A way to give each one a key is **[Open]**.
- If `name` has several languages, the title uses `default` of `[i18n]`.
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

## Memory

`docs/render-spec.md` asked for less than **40 MB** for an empty app on desktop. With the GPU it is about three times that. With the CPU it is well within. Decided in record 0018: the GPU stays as the default and its goal is 150 MB. The setting to choose the CPU does not exist yet.

## Not done

`let`, `watch` and `view on` in components; a way for a component to tell its parent that something happened, which `docs/dscript-spec.md` does not define; `t"..."` texts; a font size, which `docs/render-spec.md` does not define; `fill` and `fit`. After each event the **whole** view is described again, instead of only what changed as the specification asks. `TextField`, `Stack`, `Box` and `Scroll`; the screen-reader bridge; image tests of the widgets; startup time. Text uses one font only: other scripts (Japanese, Arabic...) show as boxes, color emoji are not drawn, and there is no text editing or IME yet. `dryn export` will have to include the font license. The fallback when the GPU fails **while running** is written but has not been exercised.
