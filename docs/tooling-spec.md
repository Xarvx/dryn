# Dryn developer tools (draft 0.2)

Repository path: `docs/tooling-spec.md`.

> Status: draft. Everything can change.
> **[Decided]** = decision made.
> **[Proposal]** = reviewable suggestion.
> **[Open]** = pending question.
> **[Risk]** = hard technical point. Build a prototype before building on it.

---

## 1. Goal

- Create an app without headaches.
- Go from idea to a running app in under a minute.
- See changes instantly.
- Allow code, blocks and visual design over the **same program**.
- Give errors that explain what happened and how to fix it.
- Work with external editors, not only Dryn Studio.
- Translate an app inside Dryn, with no spreadsheets or external tools.

## 2. Pieces **[Decided]**

| Piece | Function |
|---|---|
| `dryn` (CLI) | One command to create, run, test and export |
| Dryn Studio | Graphical editor with code, blocks and visual design |
| `dryn-lsp` | Language server for external editors |
| `dryn-dap` | Debug adapter for external editors |
| `dryn fmt` | Official formatter |
| Package manager | Dependencies and publishing (integrated in the CLI) |

Rules:

- The CLI is the base. Studio and external editors use the same core.
- No feature exists only in Studio. Everything can be done from the CLI.
- Tools share the parser and AST of `dryn-dscript`.
- A single `dryn` binary is installed. Templates are downloaded when needed.

## 3. Project structure **[Decided]**

```
my_app/
├── dryn.toml          # project configuration
├── dryn.lock          # exact dependency versions
├── src/
│   ├── main.ds        # entry component
│   └── notes.ds
├── assets/            # images, fonts, sounds
├── i18n/              # translation catalogs (one file per language)
├── tests/
├── native/            # Rust extensions (optional)
└── .gitignore
```

### `dryn.toml`

```
[app]
id = "com.example.notes"
name = { en = "Notes", es = "Notas" }   # a plain string also works
version = "0.1.0"
entry = "main.Notepad"
icon = "assets/icon.png"               # square PNG, at least 256 pixels (record 0024)

[i18n]
default = "en"                       # source language
languages = ["en", "es", "ar"]       # BCP 47 tags
fallback = { "es-MX" = "es" }        # regional fallbacks
require_complete = ["en", "es"]      # export fails if these are incomplete

[ui]
mode = "unified"            # unified | split | per-platform

[permissions]
network = true
files = "user-picked"

[targets.android]
min_sdk = 24

[targets.windows]
installer = "msi"

[signing.android]
debug = "auto"
release = { keystore = "env:DRYN_ANDROID_KEYSTORE" }

[dependencies]
# name = "version"
```

Rules:

- **Never store keys or passwords in `dryn.toml`.**
- Keys are referenced by environment variable or by the system keychain.
- `dryn.toml` is easy to read and to version.
- The `unified`, `split` or `per-platform` mode matches section 6 of `CLAUDE.md`.
- Permission reasons can be a per-language map or an `i18n` key.

## 4. CLI commands **[Decided]**

| Command | Function |
|---|---|
| `dryn new <name>` | Creates a project from a template |
| `dryn run` | Compiles and runs on the current machine |
| `dryn dev` | Runs with hot reload |
| `dryn check` | Checks types, visibility, concurrency and translations without running |
| `dryn build` | Generates the `.dpk` payload |
| `dryn export <target>` | Generates APK, EXE, MSI, AppImage, etc. |
| `dryn test` | Runs the tests |
| `dryn fmt` | Formats the code |
| `dryn doc` | Generates documentation from `##` comments |
| `dryn add <package>` | Adds a dependency |
| `dryn remove <package>` | Removes a dependency |
| `dryn inspect <file.dpk>` | Shows the content of a payload, also inside an exported `.exe` |
| `dryn explain <code>` | Explains an error code |
| `dryn doctor` | Checks the environment and suggests fixes |
| `dryn keys` | Creates and lists signing keys |
| `dryn templates` | Lists, downloads and cleans templates |
| `dryn plugin` | Creates, links, tests and builds plugins (see `plugins-spec.md`) |
| `dryn i18n …` | Translation commands (see below) |
| `dryn studio` | Opens Dryn Studio |
| `dryn self update` | Updates Dryn |

### `dryn i18n` commands **[Decided]**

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
- Full design in `i18n-spec.md`.

Rules:

- Every command has a clear `--help` with examples.
- Human output is readable. Machine output uses `--json`.
- A command that fails returns a non-zero exit code.
- Commands do not ask for confirmation except for destructive actions.
- All work offline if dependencies and templates are already cached.
- CLI messages use the Dryn translation system (English base, Spanish included).

## 5. Development cycle

### Hot reload **[Decided]**

`dryn dev` uses the `dev` profile template (see `payload-spec.md`).

1. Watches the project files.
2. Recompiles only the modules that changed.
3. Sends the new bytecode chunks to the runtime.
4. The runtime replaces the code without restarting.
5. The app **keeps its state** if the `state` types did not change.
6. If they changed, it restarts that component and says why.

Goals:
- Under 200 ms from save to seeing the change on desktop.
- Compile errors appear over the window, without closing the app.
- Translation file changes also reload without restarting.

### Mobile devices **[Risk]**

How the `dev` template reaches the phone:

- **Android over USB:** requires `adb`. It is an external tool.
- **Android over network:** the CLI shows a QR code. The phone downloads and installs the APK.
- **iOS:** requires an Apple certificate and system tools. It is the hardest case.

Once the `dev` template is installed, changes arrive over the local network.
There is no need to reinstall on every change.

**[Open]** `adb` support as optional versus network-only install.
**[Open]** iOS development flow from Linux and Windows.

## 6. Dryn Studio **[Decided]**

### What it is

- A graphical editor for the whole cycle: write, design, translate, test, debug and export.
- Built with the engine's own crates (`dryn-ui`, `dryn-render`).
- Uses no web or embedded browser.

### Views

| View | Function |
|---|---|
| Code | Text editor with highlighting, completion and errors |
| Blocks | Visual block editor over the AST |
| Design | Visual canvas to assemble the UI |
| Translations | Table to translate the app (see section 6.1) |
| Split | Two views at once (for example code and preview) |

- Code, Blocks and Design edit **the same file**.
- Switching view loses nothing.
- Each file remembers its view.
- **Translations** is a first-level section, at the same level as Code, Blocks and Design.
  It edits the `i18n/` files of the project.

### Panels

- **Files:** project tree.
- **Preview:** the app running with the real runtime, not a simulation.
  - Platform selector (Android, iOS, Windows, Linux, macOS).
  - Screen size and rotation selector.
  - Light and dark theme selector.
  - **Language selector**, with pseudo-localization and right-to-left switches.
  - Safe area and keyboard simulation.
- **Properties:** edits the properties of the selected widget.
- **Inspector:** widget tree, semantic tree and `state` values.
- **Console:** app logs and errors.
- **Network:** HTTP and WebSocket requests of the app, with their content.
- **Debugger:** breakpoints, steps, stack, variables, tasks and threads.
- **Performance:** frame time, CPU, memory, live objects and cycles.
- **Export:** wizard for each target, signing and keys.
- **Help:** documentation and examples, with search.

### 6.1 "Translations" section **[Decided]**

Full design in `i18n-spec.md`, section 7. Summary:

- **Table:** rows = keys, columns = languages. Edit in the cell.
  Keyboard navigation: jump to the next pending translation.
- **Filters:** missing, outdated, drafts, unused, placeholder errors,
  by file, screen or component. Text search.
- **Progress:** bar per language and "ready to publish" status from `require_complete`.
- **Detail panel:** original text, description and context, maximum length,
  typed placeholders, **where it is used** (click to jump to code, block or design),
  plural editor with the categories each language requires, and a preview with sample values.
- **In-context editing:** in the preview, click any translated text and edit its translation.
- **Overflow detection:** warns when a translated text is clipped, with a screenshot.
- **Add-language wizard:** tags, fallback and plural categories.
- **Translation memory and glossary:** suggests translations already used.
- **Review:** states `draft`, `translated`, `approved`, `outdated`. Comments per key. Works with Git.
- **Import and export** (optional): PO, XLIFF 2.x, CSV and JSON.
- **Machine translation:** not built in. Only through a plugin with the user's key.
  Studio never sends text without explicit consent.
- Undo and redo. Accessible by keyboard and screen reader.
- Studio and the CLI use this same system for their own texts.

### Building Studio **[Decided]**

- Initial phase: Studio is written in **Rust**, directly using `dryn-ui`.
- Mature phase: parts of Studio move to **DScript** to test the engine with a real case.
- The code editor is a complex widget. Plan it as its own project. **[Risk]**
- Reuse `dryn-text` for text and editing.

### Project state in Studio

- Saves the panel layout per project and per user.
- Stores no data outside the user's machine.
- **No telemetry by default.** Any data sending asks for clear consent.

## 7. Block editor **[Decided]**

### Central idea

A block is an **AST node** of DScript.
The block editor is a projected view of the AST.
There is no second program in blocks.

### Rules

- Every DScript program can be seen as blocks.
- Every block program can be seen as DScript.
- Conversion loses no comments or order.
- Generated code uses the canonical format of `dryn fmt`.
- The AST keeps comments and blank lines ("trivia") to return to text without unexpected changes.
- An automated test verifies the round trip: text → blocks → text.

### Blocks are for real apps

It is not a toy. It must support large programs.

- **Modules and files:** each file is a canvas, with navigation between them.
- **Folding:** every block folds and expands.
- **Search:** find blocks, names and uses.
- **Go to definition** and **see uses**.
- **Rename** with change across the project.
- **Minimap** and zoom.
- **Comments** as blocks.
- **Unlimited undo and redo.**
- **Keyboard editing:** typing a block name inserts it. Works without a mouse.
- **Accessible:** navigable by keyboard and screen reader.

### Shape and types

- Blocks connect only if the types match.
- Each slot shows the type it expects.
- Type errors show on the block, with the same explanation as in code.
- Private constructs show a padlock.
- Each definition block has a visibility selector: private, package or public.
- The opening `:` is not drawn. The block shape replaces it.
- Indentation shows as visual nesting.

### Palette

- Grouped by categories: State, Control, Functions, Text, Lists, Network, Files, UI, Time, Errors, Concurrency, Translation.
- Has keyboard search.
- Shows the most used blocks first.
- Shows short help and an example for each block.
- The **"Translated text"** block has a key picker and a preview.
  The literal text block has a **"translatable"** switch.

### Blocks generated from signatures **[Decided]**

To avoid maintaining three things at once, blocks are **generated automatically** from:

- Standard library signatures.
- `##` documentation comments.
- User-declared types.
- `pub` functions of packages.
- Rust extension metadata.

A new function appears as a block with no extra work.
Special blocks (for example, `if` or `for`) have a hand-defined shape.

### Embeddable

- The block editor is a reusable widget (`dryn-blocks`).
- Other apps can embed it. For example, to let their users automate tasks.

**[Open]** Visual style of blocks so they do not look like a toy.
**[Open]** Performance with files of thousands of blocks.

## 8. Visual designer **[Decided]**

- The canvas shows the real app running.
- Dragging a widget from the palette adds a node to `view:`.
- Moving, resizing and aligning modify the properties in the code.
- The designer **has no own format**. It edits the AST.
- Guides for alignment, distribution and spacing.
- View per platform: edit `view on android, ios:` and `view on windows:` separately.
- If the designer does not understand a construct (for example, a complex `for`), it shows it as an opaque block editable in code.
- Button to compare platform variants side by side.
- Uses logical properties (`start`, `end`) and can preview right-to-left.

## 9. Debugging and analysis

### Debugger

- Breakpoints, conditional and logging.
- Step by step: into, over, out.
- See variables, `state` and the stack.
- See `spawn` tasks and `offload` jobs.
- See `shared` objects and who holds the lock.
- Works in blocks: the current block is highlighted.
- Uses the DAP protocol for external editors.

### Memory analysis

- Count of live `ref type` objects.
- Detection of possible leaks and real cycles.
- Memory timeline.

### Performance

- Frame time per stage: VM, style, layout, drawing, GPU.
- Redrawn areas ("show partial drawing" mode).
- Cost of each component.
- Alert when an app draws while idle.

### Inspector

- Widget tree with their properties.
- Semantic tree (accessibility), including `lang`.
- Live value editing.
- Selecting a widget by clicking in the preview.

## 10. Error messages **[Decided]**

Every error has:

- A **code** (for example, `E0142`).
- The exact **location**, with the code snippet.
- A short, clear **explanation**.
- A fix **suggestion**.
- A link to `dryn explain E0142`.

Example:

```
error[E0142]: you cannot use `format_amount`, it is private
  --> src/other.ds:5:9
   |
 5 | account.format_amount(5)
   |         ^^^^^^^^^^^^^ declared without `pub` in account.ds:12
   |
help: add `pub` to the function, or use `Balance.show()`
```

Rules:

- Messages use the Dryn translation system. English is the base and Spanish is included.
  The language is chosen from the system language.
- Warning `W-i18n-hardcoded` marks visible untranslated text in multi-language projects.
- Never show an internal error without context.
- A compiler failure is a Dryn bug. Ask for a report with useful data.
- Runtime errors show the stack with DScript names.

## 11. Tests in DScript **[Proposal]**

```
test "add":
    assert add(1, 2) == 3

test "counter goes up":
    let app = mount(Counter)
    app.find(Button "Add").click()
    assert app.find(Text).text == "Count: 1"
```

- `test "name":` declares a test.
- `assert` checks a condition.
- `mount` creates a component in a windowless environment (CPU render).
- UI tests use the semantic tree to find widgets.
- `dryn test` runs everything and shows a report.
- Image tests compare with reference images.
- `mount` can take a language, to test translated and right-to-left views.

**[Open]** Final syntax of `test`, `mount` and `find`.

## 12. Package manager **[Proposal]**

- Dependencies declared in `dryn.toml` and pinned in `dryn.lock`.
- First version: packages from Git repositories and local paths.
- Later: a public registry.
- Only `pub` items are imported. This gives a clear API by design.
- A package with native extensions is visibly marked.
- A package gets no extra permissions. The app declares the permissions.
- `dryn add` shows the license and whether the package includes native code.
- A package can include its own translation catalogs (prefix `package.key`).
  The app can override them in `i18n/overrides/`. **[Proposal]**

**[Open]** Public registry: who maintains it and how it is moderated.
**[Open]** Package signing and protection against malicious packages.
**[Open]** Version resolution.

## 13. External editor integration **[Decided]**

- `dryn-lsp` offers completion, errors, definitions, rename and formatting.
- `dryn-dap` offers debugging.
- A highlighting grammar (for example, `tree-sitter`) for editors and GitHub. **[Proposal]**
- An official extension for the most used editors. **[Open]**

## 14. Documentation and learning

- `dryn doc` generates a reference from `##` comments.
- The reference only includes `pub` items.
- The official book: step-by-step guide, from zero to a published app.
- Official examples runnable in Studio:
  - Notepad.
  - Task list.
  - Chat client.
  - Infinite-list content viewer.
  - App with HTTP requests.
- Each example is tested in CI. A broken example blocks integration.
- Documentation is in English and Spanish (see `CLAUDE.md`, "Project languages").

## 15. Installation and update

- Installers for Windows, macOS and Linux.
- A single `dryn` binary. Studio opens with `dryn studio`.
- For now, each version publishes a ZIP with `dryn.exe` for 64-bit Windows on GitHub (record 0026).
- `dryn doctor` checks the environment: version, templates, keys and optional tools.
- Updates ask for confirmation.
- The project declares its Dryn version. The CLI warns if it does not match.

## 16. Crates **[Proposal]**

| Crate | Responsibility |
|---|---|
| `dryn-cli` | Commands |
| `dryn-fmt` | Formatter |
| `dryn-lsp` | Language server |
| `dryn-dap` | Debug adapter |
| `dryn-pkg` | Package manager |
| `dryn-i18n` | Catalogs, plurals, formats, locale |
| `dryn-blocks` | Block editor (reusable widget) |
| `dryn-studio` | Studio application |
| `xtask` | Repository tasks (`docs-sync`) |

Rules:
- `dryn-cli`, `dryn-lsp` and `dryn-studio` share `dryn-dscript`.
- `dryn-blocks` only depends on the AST and `dryn-ui`.
- Nothing Studio does is left out of the CLI.

## 17. Required tests

- Round trip text ↔ blocks ↔ text, with hundreds of sample programs.
- The formatter is idempotent: formatting twice gives the same result.
- Hot reload: cases with type and state changes.
- Error messages: snapshot tests.
- `dryn-lsp`: tests with a simulated client.
- Official examples compile and pass their tests.
- A test exports each example to each target available in CI.
- i18n tests (see `i18n-spec.md`, section 10):
  - Plurals of each language against CLDR data.
  - Right-to-left layout (image tests).
  - Pseudo-localization: detects clipped text.
  - PO and XLIFF import and export round trip.
  - Git conflict resistance (sorted keys).
  - Errors for wrong placeholders or plural categories.
  - `extract` is idempotent.
  - Language switch at runtime without restart.

## 18. Prototypes before building **[Decided]**

Suggested order for the development agent:

1. **T1:** `dryn new`, `dryn check` and `dryn run` over a minimal program.
2. **T2:** formatter and round trip text ↔ AST with comments.
3. **T3:** `dryn dev` with hot reload on desktop.
4. **T4:** read-only block view for a file.
5. **T5:** block editing with types and undo.
6. **T6:** `dryn-lsp` with basic errors and completion.
7. **T7:** minimal Studio with editor, preview and console.
8. **T8:** visual designer for a `Column` with three widgets.

Each prototype ends with a short report of what worked and what failed.

## 19. Open questions

- [ ] Mobile development flow: optional `adb`, network install, iOS.
- [ ] Visual style of the block editor.
- [ ] Block editor performance with large files.
- [ ] Final test syntax.
- [ ] Public package registry and its security.
- [ ] Official extensions for external editors.
- [ ] When and how to move parts of Studio to DScript.
- [ ] Studio UI languages beyond English and Spanish.
- [ ] Telemetry and crash-report policy.
