# M3 progress

Date: 2026-12-22. Status: **in progress.**

## Done

- `dryn-render`: draw list of rounded rectangles, GPU backend (`wgpu`) and CPU backend (`tiny-skia`). Tests compare both.
- `dryn-text`: shaping, line breaking and measuring with the bundled Noto Sans (OFL, license next to the font). Both backends draw the glyphs; the GPU keeps them in a texture.
- `dryn-layout`: rows and columns over `taffy`, with `start` and `end`, mirrored for right-to-left.
- `dryn-ui`: `text`, `button`, `row` and `column`; state and messages; clicks, hover, keyboard focus (Tab, Shift+Tab, Enter, Space) and a semantic tree with `lang`.
- `dryn-platform`: a window that draws only when asked, shows GPU frames, and falls back to the CPU if the GPU fails.

```powershell
cargo run --release -p dryn-ui --example counter
```

Add `-- --cpu` to draw on the CPU.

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

## Problem: memory

`docs/render-spec.md` asks for less than **40 MB** for an empty app on desktop. With the GPU it is about three times that. With the CPU it is well within. **[Open]** The project owner postponed the choice until the Counter app exists.

## Not done

The `component`, `state`, `view` and `on` syntax of DScript; `TextField`, `Stack`, `Box` and `Scroll`; the screen-reader bridge; image tests of the widgets; startup time. Text uses one font only: other scripts (Japanese, Arabic...) show as boxes, color emoji are not drawn, and there is no text editing or IME yet. `dryn export` will have to include the font license. The fallback when the GPU fails **while running** is written but has not been exercised.
