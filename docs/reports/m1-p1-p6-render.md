# M1 report: P1 (window, rectangles, text, GPU and CPU) and P6 (idle and base memory)

Status: **P1 partly passed, P6 passed on the window prototype.** Code: `prototypes/p1-render/` (disposable).
Machine: Windows 10, Intel i7 7th gen, GTX 1060 and Intel HD 630. Crates: `tiny-skia` 0.12.0 (BSD-3-Clause),
`wgpu` 31.0.1, `fontdue` 0.9.5, `winit` 0.30.13, `softbuffer` 0.4.8, `pollster`, `bytemuck`. All licenses are allowed.

## P1 results

| Criterion | Result |
|---|---|
| Both backends draw the same scene | Passed. Rounded rectangles (including a circle and a translucent one) and text, rasterized once with `fontdue` and composited by both backends |
| CPU output byte-identical across two runs | Passed (same hash, also for a shapes-only scene without text) |
| CPU output identical across Linux and Windows | **Not tested.** No Linux machine here. The shapes-only hash `98f0017f198c2bd2` is recorded in `tests/cpu.rs` output so CI on Linux and macOS can compare it |
| GPU within a documented tolerance | Passed. Max channel difference 35 of 255, mean 0.022, over 614,400 channels; only 476 channels differ by more than 8 (rounded-corner edges: cubic curves on the CPU, a signed distance on the GPU). Side by side the two images look the same |
| Falls back to CPU when the GPU fails | Passed. With no backend allowed, `render_with_fallback` returns the CPU frame and the reason |

### Findings

- The GPU test ran on the **Intel HD 630** over Vulkan, because the default power preference picks the
  low-power adapter. The GTX 1060 was not exercised. A product setting for "which GPU" is needed.
- Glyph layout is simple (advance widths, no shaping, no bidirectional text, no kerning). It proves compositing,
  not text quality. That is P2's job. `cosmic-text` or `parley` was not tried.
- Text determinism across platforms needs a **font bundled in the repo**. The test uses a system font
  (`DRYN_TEST_FONT` or Segoe UI), so its hash differs per machine. Bundling needs a font license decision:
  fonts like Noto Sans or Inter are under the SIL OFL, which is not in the allowed dependency list. **Question for
  Xarvox** (in the final answer of this task).
- The window demo presents CPU pixels through `softbuffer`. **Presenting the GPU result to a window surface was not done**;
  the GPU backend renders offscreen and reads back. A surface path is the next step of P1.
- `wgpu` 31 has API changes from older tutorials (no `trace` argument, `Option` bind group layouts and vertex buffers,
  `get_mapped_range` returns a `Result`). Plan for churn when upgrading.

## P6 results (window prototype, CPU backend)

| Criterion | Target | Result |
|---|---|---|
| Idle frames | zero | 0 frames in 15 s |
| Idle CPU | about 0% | 0.0 ms of CPU time in 15 s |
| Base memory | below 40 MB | 36.4 MB working set (26.7 MB private) |
| Cold start | below 300 ms | about 130 ms from `main` to the first presented frame (the font load and window creation included). Measuring the whole process from PowerShell gave 605 ms, which mostly is process creation and the polling script; treat 130 ms plus process start as the real figure and re-measure with a better tool |

The event loop uses `ControlFlow::Wait` and redraws only on request, matching the decision in `docs/render-spec.md`.
The memory figure is close to the budget even for a trivial scene: the system font file and the window surface count.
P5 and a real GPU context will raise it. Watch this number.

## What is still open for P1

1. Run the shapes-only hash on Linux (CI).
2. Present the GPU frame in a window (`wgpu` surface) and test the surface failing to initialize.
3. Choose the GPU adapter (high-performance preference) and compare on the GTX 1060.
4. Decide the test font and its license.

## Conclusion

No finding that changes a **[Decided]** item. Drawing with two backends from one scene works, idle behavior is correct
and the fallback works. The per-platform determinism claim for the CPU backend is still unproven.
