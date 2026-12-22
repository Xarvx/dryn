# M1 report: P2, text field with IME (partly passed)

Status: **tested by hand: composition and kanji conversion pass; bidirectional cursor movement fails.** Code: `prototypes/p2-ime/` (disposable).
Crates: `cosmic-text` 0.19.0 (shaping, bidirectional layout, color emoji), `winit` 0.30.13 (window, IME events),
`softbuffer` 0.4.8, `unicode-segmentation`. All licenses are on the allowed list (to confirm with `cargo deny` before closing).

## What the prototype is

A single-line text field. It handles cursor, selection (shift plus arrows, mouse drag, Ctrl+A), Backspace and Delete by grapheme
cluster, Home and End, and IME composition: the preedit text is drawn inline with an underline, the IME caret inside it is drawn,
and the system candidate window is placed at the caret with `set_ime_cursor_area`. Every key and IME event is written to
`ime-events.log` in the folder where the program runs, and shown on screen.

## How to run it

```powershell
cd prototypes\p2-ime
.\target\release\p2-ime.exe
```

`Esc` closes it. If the file is missing, run `cargo build --release` in that folder first.

## Manual test (about 5 minutes)

Japanese IME is installed (record in the conversation): switch with `Win` + `Space` until the taskbar shows "あ".
If it shows "A", press `Alt` + `` ` `` to turn on hiragana. Click inside the white field first.

| # | Do this | Expected | Note what you see |
|---|---|---|---|
| 1 | Type `nihongo` (do not press Enter) | Underlined hiragana "にほんご" in the field; a candidate window next to the caret | Is the candidate window right under the text? |
| 2 | Press `Space` twice, then `Enter` | Candidates change, then 日本語 is committed with no underline | |
| 3 | Type `watashi`, press `Left` or `Right` arrows while composing | Caret moves inside the composition, or the IME handles it | |
| 4 | Type `kyou`, then `Esc` would close the app, so press `Backspace` until empty instead | The composition clears, nothing is committed | |
| 5 | Press `F1` (sample: Hebrew, Arabic, Japanese, emoji) | Everything shows with the right shapes; Hebrew and Arabic read right to left | Do the letters look joined (Arabic) and in the right order? |
| 6 | Click in the middle of the sample, then press `Left` and `Right` | Caret moves; note what happens next to the right-to-left words | Does the caret jump or move in the wrong direction? |
| 7 | Select part with `Shift` + arrows, then type `kana` and look at the underline | Selection is replaced when composition starts | |
| 8 | Switch the layout to English (`Win` + `Space`) and type `abc` | Letters appear, log shows `KEY` events with text | |
| 9 | Windows emoji panel: press `Win` + `.` and pick an emoji | Emoji is inserted, in color | |
| 10 | Move the window to the second monitor or change its size, then compose again | Candidate window still follows the caret | |

Then send me nothing more than "listo": the file `ime-events.log` is read by me from disk, and I will fill in the results below.

## Results

Manual test by Xarvox on 2026-12-22, Windows 10, Microsoft Japanese IME, plus the event log.

| Check | Result |
|---|---|
| Composition events (Japanese) | Correct: `Enabled`, `Preedit` with cursor, `Commit`, `Disabled`, in order. Kana composed and committed (にほんご, かな). Nothing lost or duplicated in the log |
| Candidate window position | Below the text (seen by Xarvox) |
| Kana to kanji conversion (`Space`) | Works: にほんご became 日本語 in the preedit and was committed (second run) |
| Emoji (Windows panel) | Arrives through the IME as `Preedit` and `Commit`, including zero-width-joiner sequences |
| Arabic shaping | Letters joined (seen by Xarvox) |
| Cursor with right-to-left text | **Fails as expected**: arrows move in the opposite direction in Arabic, and the cursor sometimes jumps at the Japanese to Arabic boundary |
| Duplicates or flicker | None seen |

## Findings for the engine

- The IME reports the segment being converted as a preedit range (`cursor=(0, 9)`). The prototype draws only a caret at its start; `dryn-text` must **highlight that segment**.
- `dryn-text` needs **visual cursor movement** for bidirectional text. Logical (grapheme) order, as used here, is not acceptable.
- In Japanese mode, `Space` with no composition commits an ideographic space (U+3000). Widgets must not treat `Space` key events as the only source of spaces.

## Known limits of this prototype (not findings)

- Left and Right move by logical order (grapheme clusters), not visual order, so with Hebrew or Arabic the caret may move against the arrows.
  Visual movement with bidirectional text is part of what P2 has to measure.
- No clipboard, no undo, no multi-line, no scrolling of long text.
- The caret x is computed from the first glyph covering the byte index; clusters made of several glyphs may place it slightly off.
- Linux IME, Chinese IME and mobile keyboards are not covered (the plan asks for one Linux IME; there is no Linux machine here).
