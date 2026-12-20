# M1 report: P5, virtualized list of 100,000 items

Status: **passed on compute time; memory is nearly flat but not exactly flat** (see findings).
Code: `prototypes/p5-list/` (disposable). Crates: `taffy` 0.17.0 (MIT), `fontdue`, and `p1-render` for the CPU backend.
Machine: Windows 10, Intel i7 7th gen. Release build. A window was not used: this measures the work per frame
(layout, scene building, CPU drawing), not presentation or vsync.

## What was built

- Rows of different heights: avatar, title, a body that wraps to 1 to several lines, and a time label.
  Each visible row is laid out with a flex tree in `taffy` (row containing a column, fixed and growing children).
- A Fenwick tree stores row heights, so "offset of row i" and "row at offset y" cost `O(log n)`.
- Unseen rows use an estimated height of 64 px. A row is measured by `taffy` the first time it becomes visible and its
  real height replaces the estimate. Row content comes from a function, so no item data is stored.
- Glyph bitmaps are cached by character and size.

## Results (3,000 scrolled frames of a 480 x 640 viewport, then 200 jumps)

| Rows | Layout and scene, p50 / p99 / max | With CPU drawing, p50 / p99 / max | Jump to a row and draw one frame, p50 / max | Layout nodes per frame |
|---|---|---|---|---|
| 1,000 | 0.24 / 0.45 / 0.65 ms | 0.98 / 1.56 / 3.2 ms | 0.26 / 0.54 ms | 72 |
| 100,000 | 0.24 / 0.44 / 0.65 ms | 0.97 / 1.56 / 10.8 ms | 0.45 / 0.90 ms | 120 |
| 1,000,000 | 0.24 / 0.45 / 1.14 ms | 0.98 / 1.51 / 5.7 ms | 0.43 / 0.87 ms | 120 |

Pure structure speed: 1 million height updates in 12 ms; 1 million "row at offset" lookups in 112 ms (about 0.11 us each).

Memory (bytes the list adds, counted with an allocator wrapper; this includes about 17 MB for the parsed font):

| Rows | Growth from 1,000 rows |
|---|---|
| 100,000 | +1.2 MB |
| 1,000,000 | +12.6 MB |

## Against the criteria

- **60 fps:** the frame work stays far below 16 ms (p99 1.6 ms with CPU drawing). One outlier of 10.8 ms appeared once
  in 3,000 frames with 100,000 rows (first-time glyph rasterization or a measurement burst). It still fits the budget.
- **Memory grows with visible items, not total:** the layout nodes and scene depend only on the visible rows (72 to 120 nodes
  per frame, whatever the total). But the height tree and flags cost **about 12 bytes per row**, so memory does grow linearly with
  the count, only very slowly (12 MB for a million rows). A sparse structure (store only measured rows, estimate the rest)
  would make it flat. Decide whether 12 bytes per row is acceptable. The criterion's wording ("not proportional") is not met strictly.
- **Jump to an index is instant:** under 1 ms, including drawing a frame.
- **Layout recalculates only the affected range:** only visible rows are laid out; a row is measured once.

## Findings

- **Scrollbar jumping:** since unmeasured rows use an estimate, the total height changes as rows get measured
  (6.45 million px at 100,000 rows after 2,114 measurements). The scroll thumb and the content under it can shift.
  This prototype does not anchor the first visible row when heights above it change; that is a known problem of virtual lists and needs
  a rule in `docs/render-spec.md` (scroll anchoring).
- Building a new `taffy` tree for every row on every frame was fast enough (0.24 ms for about 10 rows). Reusing nodes is
  not needed now.
- Text measurement here is a greedy word wrap with the same simple glyph widths as P1. Real shaping (P2) will cost more per
  row; re-measure then.
- Not covered: variable-size images, selection across rows, keyboard focus and accessibility of virtualized rows (P4 must
  handle "item 5,000 of 100,000" for screen readers), reordering and animated insertions.

## Conclusion

No change to a **[Decided]** item. A virtualized list over `taffy` meets the frame budget with a large margin.
Add to the render spec: a scroll anchoring rule and the memory-per-row choice.
