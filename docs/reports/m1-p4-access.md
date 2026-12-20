# M1 report: P4, semantic tree read by assistive technology

Status: **partly verified.** The tree is read correctly through Windows UI Automation (the API Narrator and NVDA use).
Narrator itself was **not** run: nobody listened to the speech. Code: `prototypes/p4-access/` (disposable).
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

## Not verified

- **Narrator or NVDA speech.** Everything above is the tree the readers consume; whether Narrator announces role, label, state and language well was not heard.
  Xarvox can check in two minutes: `Win` + `Ctrl` + `Enter` starts Narrator, then run `p4-access.exe` and press `Tab`.
- **Button description and live region.** The description was set (`set_description`) and the status line is `Live::Polite`, but the .NET UI Automation client
  has no property for either, so they were not read back. They need Narrator, Accessibility Insights or a COM client.
- Text selection and caret exposed to readers (needed for P2's text field), custom actions, tables and lists (P5 list), and IME composition announcements.
- Linux, macOS, Android and iOS adapters (the same crate family has them; none was run).
- Bidirectional and mixed-language reading order.

## Findings for the engine

- AccessKit expressed every role needed so far. The failure criterion ("cannot express a needed role") did not occur.
- The tree must be rebuilt on every state change. With `update_if_active` that is cheap here (8 nodes); for large lists the incremental update (only changed nodes)
  must be used, which fits the virtualized list of P5.
- `accesskit_winit` needs the window created hidden, and its event comes through an event loop proxy. The `dryn-platform` crate must own this.
- `lang` per node maps to UI Automation culture directly, which supports the render-spec rule that every widget declares its language.

## Conclusion

No change to a **[Decided]** item. AccessKit is viable as the bridge on Windows. P4 stays open until someone listens with Narrator.
