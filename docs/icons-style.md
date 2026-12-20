# Dryn Studio icon style guide (draft 0.1)

Repository path: `docs/icons-style.md`.

> Status: draft. **Xarvox reviews each batch of icons and this guide changes with the feedback.**
> The icon agent works for the lead agent and follows this guide. If the guide and a request
> disagree, the agent asks the lead agent. It does not choose silently.

## 1. Goal

One coherent icon set for the whole of Dryn Studio and the CLI docs.
Icons must read well at 16 px, look sharp at 24 px and stay calm next to dense code.
Dryn is performance-first and "no hidden magic": icons are simple, geometric and predictable.

## 2. Format and files

- Plain SVG 1.1, hand-written. No raster images, no embedded fonts, no `<style>`, no scripts, no filters.
- Location: `assets/icons/studio/<name>.svg`. Names are `kebab-case`, in English, by meaning
  (`view-blocks.svg`, not `puzzle.svg`).
- Each file starts with a comment `<!-- SPDX-License-Identifier: Zlib -->`.
- `viewBox="0 0 24 24"`, no fixed `width` or `height`.
- Color: `stroke="currentColor"` and `fill="none"`. The UI paints icons with its theme color.
  Never hardcode a color. A filled accent shape uses `fill="currentColor"`.
- `role="img"` is not needed in files; the UI sets accessibility labels. Add a `<title>` with the English name.
- Keep paths short. Prefer primitives (`rect`, `circle`, `line`, `path`) over long paths.
  No transforms; bake coordinates into the shapes.

## 3. Grid and geometry

- Live area: 20 x 20 inside the 24 x 24 box (2 px padding). Keep the visual center at (12, 12).
- Stroke width: **1.75**. The same width in every icon.
- `stroke-linecap="round"` and `stroke-linejoin="round"` on the root group.
- Corner radius for rectangles: 2 (small controls) or 3 (large containers).
- Align strokes to the half pixel grid when possible so 24 px renders sharply.
- Minimum gap between two strokes: 2 px.
- Angles: multiples of 45 degrees whenever possible.
- Detail limit: at most 4 distinct shapes per icon. If it needs more, simplify the idea.

## 4. Visual language

- **Outline first.** Default is outline only. One small filled shape per icon is allowed as an accent
  (a dot, a play triangle) to give a focal point.
- **Metaphors:** use universal metaphors (folder, magnifier, gear). For Dryn concepts:
  - Blocks: a stack of two or three rounded rectangles with one offset (a block snapping in).
  - Code: angle brackets `< >` with a slash.
  - Design: a rectangle frame with a small cursor or corner handles.
  - Translations: two overlapping speech shapes or a simple letter pair; never a flag.
  - Hot reload: a circular arrow with a bolt-free tip. No lightning (avoid "magic").
  - Export: a box with an arrow leaving it.
  - Platforms: neutral device shapes (phone, monitor). No brand logos.
- **No flags** for languages. No brand or trademark shapes. No text or letters inside icons, except the
  translation icon, which may use a simple glyph pair drawn with strokes.
- **Direction:** icons with direction (back, forward, undo, redo, send) get a mirrored variant
  with the suffix `-rtl` only if mirroring is semantically needed. List them in the sheet.
- **States:** the UI changes color for hover, pressed and disabled. Do not draw state variants.
- **Status icons** (info, warning, error, success): same outline style, different glyph; color comes
  from the theme, never from the file.

## 5. Quality checklist (the agent runs this before delivering)

1. Valid XML. Opens in a browser without errors.
2. Same stroke width, caps and joins as every other icon.
3. Nothing outside the live area, except round caps touching the edge of the 24 box.
4. Readable when rendered at 16 px and at 24 px (render both and look at them).
5. Distinct from every other icon in the set at 16 px (no two icons that look alike).
6. No hardcoded colors, no transforms, no unused elements.
7. Name matches meaning. Listed in the sheet with its purpose.

## 6. Delivery

Each batch comes with:

- the SVG files in `assets/icons/studio/`;
- a preview sheet `assets/icons/studio/_preview.html`, a static page that shows every icon at 16, 24 and 48 px,
  on a light and a dark background, with its name (this file is a dev aid, not a product file);
- a short note listing the icons, their meanings and any doubt about a metaphor.

Xarvox reviews the batch and gives feedback. The lead agent folds the feedback into this guide
(section 7) before the next batch.

## 7. Feedback log

- Batch 1 (2026-12-20): Xarvox likes the set. No changes requested. The current rules stay as they are.

## 8. First batch (requested)

Views and sections: `view-code`, `view-blocks`, `view-design`, `view-translations`, `view-split`.
Actions: `run`, `stop`, `hot-reload`, `export`, `save`, `undo`, `redo`, `search`, `settings`, `add`, `close`.
Panels: `files`, `preview`, `console`, `network`, `debugger`, `performance`, `inspector`.
Status: `info`, `warning`, `error`, `success`.
