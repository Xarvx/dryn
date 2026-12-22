# M1 report: P4, semantic tree read by assistive technology

Status: **passed on Windows, except language switching (inconclusive).** The tree is read correctly through Windows UI Automation (the API Narrator and NVDA use).
Narrator was also checked by ear (below). Code: `prototypes/p4-access/` (disposable).
Crates: `accesskit` 0.25.2 (MIT/Apache-2.0), `accesskit_winit` 0.34.3 (Apache-2.0), `winit` 0.30.13, `cosmic-text`, `softbuffer`.

## What was built

A window with a heading, three labels (English, Spanish, Japanese, each with its `lang`), a button with a description, a checkbox, a required text field and a
live status line. Tab moves focus, Space and Enter activate. The tree is built from our own state and pushed with `update_if_active` after every change.
The adapter is created while the window is hidden, as the crate requires.

## Results (read with a UI Automation client from PowerShell)

| Check | Result |
|---|---|
| Roles | Window, Text (heading and labels), Button, CheckBox, Edit: all correct |
| Names and bounds | Correct, including the Japanese and Spanish text |
| Language (`lang`) | **Works**: culture `en`, `es`, `ja` on each label |
| Checkbox state | Off, then On after a toggle through UI Automation |
| Required field | `IsRequiredForForm` true |
| Text field value | Typing `Ana` with real key presses is visible as the Edit value |
| Actions from the reader | Invoke on the button twice changed the label to "Saved 2 times"; Toggle flipped the checkbox |
| Focus, from the app (Tab key) | Focus moved Save, then checkbox, then field; UI Automation reported each change |
| Focus, from the reader (`SetFocus`) | The app moved its own focus; the focus-changed events arrived in order |
| Cost | Window with the adapter: 22 MB working set (P2 had the same, no visible overhead). No separate measurement made |

## Narrator test (by ear)

Done by Xarvox on 2026-12-22 with Windows Narrator.

| Check | Result |
|---|---|
| Button, checkbox, field, live status | Announced normally ("Saved" count announced on its own) |
| Language switching between Spanish and English labels | **No audible change** in pronunciation |
| Japanese label | Narrator said something like "Escribir en japonés" instead of reading it (the exact announcement was not captured) |

The machine has OneCore voices for `es-MX` only (no `ja-JP`, and no English OneCore voice), so Narrator has nothing to switch to.
The language result is **inconclusive**: it does not show a fault in AccessKit, and UI Automation does report `en`, `es` and `ja`.
Repeating it needs English and Japanese speech voices installed (a system change).

## Not verified

- The button description and live region were not read back through UI Automation; by ear the announcements were normal.
- Text selection and caret exposed to readers (needed for P2's text field), custom actions, tables and lists (P5 list), and IME composition announcements.
- NVDA, and the Linux, macOS, Android and iOS adapters.
- Bidirectional and mixed-language reading order.

## Findings for the engine

- AccessKit expressed every role needed so far. The failure criterion ("cannot express a needed role") did not occur.
- The tree must be rebuilt on every state change. With `update_if_active` that is cheap here (8 nodes); for large lists the incremental update (only changed nodes)
  must be used, which fits the virtualized list of P5.
- `accesskit_winit` needs the window created hidden, and its event comes through an event loop proxy. The `dryn-platform` crate must own this.
- `lang` per node maps to UI Automation culture directly, which supports the render-spec rule that every widget declares its language.

## Conclusion

No change to a **[Decided]** item. AccessKit is viable as the bridge on Windows. Language switching stays open until the voices are installed.
