# 0017 — Libraries for the desktop UI (M3)

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/render-spec.md` listed candidates. The M1 prototypes P1, P2, P4, P5 and P6 tried most of them.

## Decision

| Part | Library | Tried in M1 |
|---|---|---|
| Window and input | `winit` 0.30 | Yes |
| GPU drawing | `wgpu` (already decided) | Yes, off screen |
| CPU fallback | `tiny-skia`, presented with `softbuffer` | Yes |
| Shapes on the GPU | Own simple shaders | Yes |
| Text | `cosmic-text` | Yes |
| Layout | `taffy`, behind our own interface | Yes |
| Screen readers | `accesskit` | Yes, Windows |
| Bundled font | Noto Sans, Latin | No |

## Consequences

- `vello` and `lyon` are not used. Free curves stay **[Open]** until a widget needs them.
- Not yet proven: showing a GPU frame in a window, the memory budget with a GPU, and the cursor in right-to-left text.
- Mobile keyboard support in `winit` stays **[Open]**.
