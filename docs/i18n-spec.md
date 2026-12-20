# Dryn internationalization (i18n) spec (draft 0.1)

Repository path: `docs/i18n-spec.md`.

> Status: draft. **[Decided]** = decision made. **[Proposal]** = reviewable suggestion.
> **[Open]** = pending question. **[Risk]** = needs a prototype first.

---

## 1. Goals **[Decided]**

- Any Dryn app supports several languages from day one.
- The translation flow lives inside Dryn Studio. It does not require spreadsheets.
- Files are text, sorted, and easy to use with Git.
- Everything Studio does can be done from the CLI.
- Importing and exporting standard formats is **optional**, for external translators.

## 2. Project data **[Decided]**

Configuration in `dryn.toml`:

```
[i18n]
default = "en"                       # source language
languages = ["en", "es", "ar"]       # BCP 47 tags
fallback = { "es-MX" = "es" }        # regional fallbacks
require_complete = ["en", "es"]      # export fails if these are incomplete
```

Files: one file per language at `i18n/<tag>.toml`.

- The file of the **default** language is the source. It stores the original text and metadata.
- The other files store translations.
- Keys are stored **sorted**. This makes Git conflicts rare.

Source file `i18n/en.toml`:

```
[save_button]
text = "Save"
description = "Button that saves the current note"
max_length = 12

[greeting]
text = "Hello, {name}"
placeholders = { name = "text" }

[notes_count]
one = "{n} note"
other = "{n} notes"
placeholders = { n = "number" }
```

Translation file `i18n/es.toml`:

```
[save_button]
text = "Guardar"
state = "approved"            # draft | translated | approved | outdated
source_hash = "a1b2c3"        # hash of the source text when translated

[notes_count]
one = "{n} nota"
many = "{n} de notas"
other = "{n} notas"
state = "translated"
```

Rules:

- `source_hash` detects when the original text changed. The translation becomes `outdated`.
- Short form allowed: `save_button = "Guardar"` equals `state = "translated"`.
- Plural categories use CLDR names: `zero`, `one`, `two`, `few`, `many`, `other`.
- Each language must have **the categories CLDR requires for that language**.
  Example: Arabic requires six. Spanish requires `one`, `many` and `other`.
- Placeholders such as `{name}` must match the source. Otherwise it is an error.
- `{n:number}`, `{when:date.short}` and `{price:currency}` apply per-language formatting.

## 3. Use in DScript **[Decided]**

```
Text t("greeting", name = user.name)
Text t"Save"                                  # translatable literal
Text t.plural("notes_count", n = total)
Text t.select("invite", who = gender)         # select by value (proposal)
Text t("title", lang = "ar")                  # force a language
```

Rules:

- `t("key", ...)`: explicit key. The compiler checks that it exists in the source.
- `t"Text"`: translatable literal. The key is derived from the text, for example `save_3f2a`.
  `dryn i18n extract` adds it to the source file. Studio can **rename the key
  and keep the translations** if the original text is edited.
- A normal text literal (`Text "Save"`) is **not** translated.
  If the project has more than one language, the compiler emits a **warning**
  for each visible untranslated text (`W-i18n-hardcoded`).
- Dynamic keys (`t(variable)`) are allowed, but `extract` cannot see them.
  `check` emits a warning. **[Open]** syntax to declare key families.
- Placeholders are type-checked at compile time.
- The `i18n` module provides:
  - `i18n.locale`: active language (reactive).
  - `i18n.set_locale("es")`.
  - `i18n.available`: list of app languages.
  - Formatters: numbers, currencies, dates, times, relative time, lists and units.
- **[Proposal]** `t.select` is a proposal. Do not implement it before approval.

## 4. Runtime **[Decided]**

- Language selection order: language saved by the app → system language list → default language.
- Fallback chain: `es-MX` → `es` → default language.
- Changing language updates the UI **without restarting**.
- A missing key uses the default language. In debug it is visibly marked and logged.
  In release it never fails.
- Catalogs compile to a compact binary format inside the payload.
  TOML is not parsed at runtime. Keys become numeric identifiers.
- Catalogs load lazily per language.
- Regional formatting data (CLDR) goes in the payload, **trimmed to the app languages**.
  It does not go in the template, so the runtime does not grow.
  Candidate: `icu4x` (license Unicode-3.0, allowed). Verify size and maturity.

## 5. Text, layout and accessibility

- **[Decided]** Layout uses **logical properties**: `start` and `end`, not `left` and `right`
  (`padding_start`, `margin_end`, `align = start`).
  Physical properties exist, but are marked as non-mirrorable.
- **[Decided]** In right-to-left languages, `Row` and directional icons mirror automatically.
  This can be disabled per widget.
- Text grows 30% to 40% when translated. Layout must handle it.
- **[Decided]** A **pseudo-localization** mode (accented and lengthened text) finds
  clipped and untranslated texts.
- Each text can carry `lang`. Screen readers use the right voice.
- The default font does not cover every script.
  Define a fallback chain per script (CJK, Arabic, Devanagari, etc.).
  **[Open]** optional font packs versus system fonts.
- Correct line breaking for Thai and CJK scripts. Per-language list order and sorting.

## 6. Platform metadata on export

- App name per language in `dryn.toml`:
  `name = { en = "Notes", es = "Notas" }`.
- Permission reasons (see `services-spec.md`) can be a per-language map or an `i18n` key.
- Android: supported languages and localized name.
  **[Risk]** needs per-language resources in the package (`resources.arsc`).
- iOS and macOS: `CFBundleLocalizations` and `InfoPlist.strings` per language.
- Linux: `Name[es]=` in the `.desktop` file.
- Windows MSI: installer languages. **[Open]**

## 7. Studio "Translations" section **[Decided]**

A first-level section, at the same level as Code, Blocks and Design.

- **Table:** rows = keys, columns = languages. Edit in the cell.
  Keyboard navigation: jump to the next pending translation.
- **Filters:** missing, outdated, drafts, unused, placeholder errors,
  by file, screen or component. Text search.
- **Progress:** bar per language and "ready to publish" status from `require_complete`.
- **Detail panel:** original text, description and context, maximum length,
  typed placeholders, **where it is used** (click to jump to code, block or design),
  plural editor with the categories each language requires,
  and a preview with sample values.
- **In-context editing:** in the preview, a mode lets you click any translated text
  and edit its translation. It is saved to the file.
- **Language selector** in the preview, with pseudo-localization and right-to-left switches.
- **Overflow detection:** Studio warns when a translated text is clipped or leaves
  its space, with a screenshot of the problem.
- **Add-language wizard:** pick tags, fallback, and create the plural categories.
- **Translation memory and glossary:** suggests translations already used.
  `i18n/glossary.toml` defines terms that are not translated (for example brand names).
- **Review:** states `draft`, `translated`, `approved`, `outdated`. Comments per key.
  Works with Git. No server needed.
- **Import and export** (optional): PO (gettext), XLIFF 2.x, CSV and JSON.
  Export only what is pending. Import with column mapping.
- **Machine translation:** **not** built in (privacy, offline use and cost).
  It can only be added through a plugin with the user's own key.
  Studio **never** sends text without explicit consent.
- Undo and redo. Accessible by keyboard and screen reader.
- Studio and the CLI use this same system for their own texts.
- Blocks include a "Translated text" block with a key picker and preview.
  The literal text block has a "translatable" switch.

## 8. CLI **[Decided]**

| Command | Function |
|---|---|
| `dryn i18n extract` | Finds `t"..."` and `t("...")` and updates the source file. Marks unused keys |
| `dryn i18n check` | Missing, outdated, placeholders and plurals. Non-zero exit code. `--strict` |
| `dryn i18n add-lang <tag>` | Adds a language |
| `dryn i18n remove-lang <tag>` | Removes a language |
| `dryn i18n stats` | Progress per language |
| `dryn i18n export --format po\|xliff\|csv\|json [--missing-only]` | Exports |
| `dryn i18n import <file>` | Imports |
| `dryn i18n pseudo` | Generates the pseudo-localization language |
| `dryn i18n sort` | Sorts the keys |

- `dryn check` includes the i18n checks.
- `dryn export` fails if any language in `require_complete` is incomplete.

## 9. Packages and plugins

- A package can ship its own catalogs, prefixed with its name (`package.key`).
- The app can **override** those translations in `i18n/overrides/`. **[Proposal]**
- A Rust plugin uses the host `i18n` API for visible texts.

## 10. Required tests

- Plurals of each language against CLDR data.
- Right-to-left layout (image tests).
- Pseudo-localization: detects clipped text.
- PO and XLIFF import and export round trip.
- Git conflict resistance (sorted keys).
- Errors for wrong placeholders or plural categories.
- `extract` is idempotent.
- Language switch at runtime without restart.

## 11. Open questions

- [ ] Rich text inside translations (bold, links).
- [ ] Syntax for dynamic key families.
- [ ] Fonts per script: optional packs or system fonts.
- [ ] Machine-translation provider through a plugin.
- [ ] Localized app name on Android (`resources.arsc`).
- [ ] MSI installer languages.
- [ ] Per-language text sorting and comparison.
- [ ] Size of `icu4x` data and alternatives.
