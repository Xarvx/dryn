# Dryn roadmap (draft 0.2)

Repository path: `docs/roadmap.md`.

> Status: draft. Reviewed at the end of every milestone.
> **[Decided]** = decision made.
> **[Proposal]** = reviewable suggestion.
> **[Open]** = pending question.
>
> This document **gives no dates**. The team's speed is unknown.
> Sizes are relative: **S** (small), **M** (medium), **L** (large), **XL** (very large).

---

## 1. Strategy **[Decided]**

1. **Risk first.** Test the hard parts with small prototypes before building on top.
2. **Vertical slice first.** Make a minimal app run end to end before widening.
3. **Desktop first, mobile later.** Linux and Windows before Android, iOS and macOS.
4. **One demo per milestone.** Every milestone ends with something that can be run and shown.
5. **Unstable formats until 1.0.** Payload, bytecode and syntax may change before 1.0.
6. **Fewer features, better finished.** Cut scope before lowering quality.
7. **Always measure.** Every milestone reports performance, size and consumption.

## 2. Milestone map

| Milestone | Name | Size | Result |
|---|---|---|---|
| M0 | Repository foundations | S | Repository, CI and rules ready |
| M1 | Risk prototypes | L | Feasibility reports |
| M2 | Minimal language | L | `dryn run hello.ds` in the terminal |
| M3 | Minimal desktop UI | XL | "Counter" app with a window |
| M4 | Desktop packaging | L | "Notepad" exported as `.exe` and AppImage |
| M5 | Development loop | L | Hot reload and language server |
| M6 | Blocks and minimal Studio | XL | Edit the same file as code and blocks |
| M7 | Network, data, concurrency and i18n | L | "Task list" app with HTTP, in several languages |
| M8 | Android | XL | Signed APK of a real app |
| M9 | macOS, iOS and installers | XL | `.dmg`, `.ipa`, `.msi` |
| M10 | Variants, accessibility and multimedia | XL | Chat-style app and feed |
| M11 | Version 1.0 | L | Stable formats and complete documentation |

Main dependencies:

```
M0 → M1 → M2 → M3 → M4 → M5 → M6
                  │         └→ M7 → M8 → M9 → M10 → M11
                  └──────────────→ M7
```

- M6 and M7 can progress in parallel if there is more than one agent.
- M8 depends on M4 (templates) and M7 (network).
- M10 depends on M8 and M9.

## 3. Milestone detail

### M0 — Repository foundations **[S]**

Tasks:
- Cargo workspace with the empty crates of `CLAUDE.md`.
- `rust-toolchain.toml` with a pinned version.
- CI for Linux, Windows and macOS: `fmt`, `clippy`, `test`, `cargo-deny`, `docs-sync`.
- License, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, issue templates.
- `docs/` folder with the specifications and their Spanish mirror in `docs/es/`.
- `docs/decisions/` folder with decision records (see section 6).
- `deny.toml` file to audit licenses and dependencies.
- `xtask` crate with `cargo xtask docs-sync`.

Output:
- CI passes on the three platforms with a nearly empty repository.

### M1 — Risk prototypes **[L]**

Goal: discover what fails **before** building. Every prototype ends with a report.

**Render and text** (from `render-spec.md`):
- P1: window with rectangles and text, GPU and CPU.
- P2: text field with IME.
- P3: the same scene on Android.
- P4: semantic tree read by a screen reader.
- P5: virtualized list of 100,000 items.
- P6: idle CPU and base memory.

**Packaging** (from `payload-spec.md`):
- S1: generate a binary Android manifest and sign an APK in pure Rust.
- S2: inject a payload at the end of an `.exe` and patch icon and metadata.
- S3: rebuild an AppImage with a new payload.
- S4: generate an MSI without Windows tools.

**Language and VM**:
- V1: minimal register VM with integers, functions and reference counting. Measure speed.
- V2: lexer with `INDENT` and `DEDENT` and blocks with `:`. Test hard cases.

**Languages (i18n)**:
- I1: plurals and formats with `icu4x`, measuring data size and comparing with alternatives.

Output:
- One report per prototype: works, fails or works with changes.
- Update `CLAUDE.md` with the resolved **[Risk]** decisions.
- Plan B chosen for each failure (see section 5).

### M2 — Minimal language **[L]**

Tasks:
- `dryn-dscript`: lexer, parser, AST with comments, name resolution.
- Static typing with inference for the basic subset.
- Visibility: private, `pub(pkg)`, `pub`, with clear errors.
- Bytecode generation and verifier.
- `dryn-vm`: execution, reference counting, `type` and `ref type`, `weak`.
- `dryn-fmt`: idempotent formatter.
- Errors with code, location and suggestion.
- `dryn new`, `dryn check`, `dryn run`, `dryn fmt`.

Language subset:
- Variables, functions, `if`, `for`, `while`, `match`, `type`, `enum`, `Text`, `List`, `Map`.
- Errors with `try` and `catch`.
- **Outside this milestone:** `component`, `view`, `async`, `offload`, `shared`.

Output:
- Round-trip tests text ↔ AST.
- Leak tests: no `ref type` stays alive without reason.
- Demo: a console program of about 100 lines.

Order change (record 0010): M2 started while M1 stays open for the prototypes that need hardware.

M2 is closed (record 0016).

### M3 — Minimal desktop UI **[XL]**

Tasks:
- `dryn-platform`: window, events, input (Linux and Windows first).
- `dryn-render`: draw list, GPU backend and CPU backend.
- `dryn-text`: text shaping, bundled font, measurement.
- `dryn-layout`: basic flex on the chosen interface. **Uses logical properties
  `start` and `end` from the beginning.**
- `dryn-ui`: widget tree, reactive state, events, focus. **Text has the `lang` property.**
- Phase 1 widgets: `Text`, `Button`, `TextField`, `Row`, `Column`, `Stack`, `Box`, `Scroll`.
- Language: `component`, `state`, `view`, `prop`, `on event`.
- Semantic tree (even if there is no screen-reader bridge yet).
- Draw only when something changes.

Why logical properties and `lang` now: they are cheap at the start and expensive to fix later.

Output:
- Demo: "Counter" app.
- Idle test: a still app generates no frames.
- Image tests with the CPU backend.
- Memory and startup measurement compared with the goals in `render-spec.md`.

Order change (record 0021): `async`, `await`, `spawn` and opening and saving text files come from M7, because the Notepad needs them.

M3 is closed (record 0022).

### M4 — Desktop packaging **[L]**

Tasks:
- `dryn-runtime`: runtime that reads the payload.
- `dryn-pack`: `.dpk` reader and writer, templates, `dryn export`.
- Targets: Windows `.exe` (overlay), Linux AppImage.
- CI that builds and signs templates.
- Template download, verification and cache.
- Determinism test: two exports, same bytes.
- Third-party licenses file included in every export.
- `dryn inspect`.

Output:
- Demo: "Notepad" exported to `.exe` and AppImage that open on a clean machine.
- Export time in seconds, measured.
- Runtime size compared with the goal.

### M5 — Development loop **[L]**

Tasks:
- `dev` profile template with hot reload.
- `dryn dev`: watcher, incremental compilation, chunk delivery.
- State preservation between reloads.
- `dryn-lsp`: errors, completion, definitions, rename.
- Better error messages and `dryn explain`.
- `dryn doctor`.

Output:
- Demo: edit a file and see the change in under 200 ms.
- An external editor with basic support.

### M6 — Blocks and minimal Studio **[XL]**

Tasks:
- `dryn-blocks`: read-only block view, then typed editing.
- Block generation from signatures.
- Minimal `dryn-studio`: files, editor, preview, console.
- Switching between code and blocks on the same file.
- Undo and redo.
- Minimal Studio **prepares the "Translations" section** (structure only).

Output:
- Demo: build the "Counter" with blocks only and see the equivalent DScript.
- Round-trip test with hundreds of programs.

Notes:
- The code editor as an own widget is a large project. Start simple.
- The full visual designer does **not** belong here.

### M7 — Network, data, concurrency and i18n **[L]**

Tasks:
- `async`, `await`, `spawn`, cancellable tasks.
- `offload`, channels, `shared type`, `Sendable` rules.
- Concurrency verifier in the compiler and the VM.
- `dryn-net`: HTTP, HTTPS, WebSocket with `tokio` and `reqwest`.
- `json`, `files`, `store`, `time`, `os`.
- Permissions declared in `dryn.toml`.
- Phase 2 widgets: virtualized `List`, `Dialog`, `Tabs`, `Navigation`.
- `dryn-i18n`: runtime, `t`, plurals, formats.
- CLI `dryn i18n`.
- Basic "Translations" section in Studio (table, filters, add language).

Output:
- Demo: "Task list" with HTTP sync, virtualized list and at least two languages.
- Concurrency tests: no data races, no deadlocks.

### M8 — Android **[XL]**

Tasks:
- Window, input and on-screen keyboard on Android.
- IME and text selection on mobile.
- Export `.apk` with generated manifest, alignment and debug and release signing.
- Network install of the `dev` template.
- Safe areas, rotation and lifecycle.
- Accessibility with TalkBack.

Output:
- Demo: the "Task list" running on a real phone, installed from a signed APK.
- Performance and consumption measured on a low-end device.

### M9 — macOS, iOS and installers **[XL]**

Tasks:
- macOS: window, `.app`, `.dmg`, signing and optional notarization.
- iOS: window, `.ipa`, signing with the developer's certificate.
- Windows: `.msi`.
- Linux: additional options if needed.
- Accessibility with VoiceOver.

Output:
- Demo: the same app on five platforms.
- A clear document of what each platform requires from the developer.

Notes:
- iOS depends on Apple tools and requirements. It may keep limitations.
- An iOS app with native plugins requires full compilation.

### M10 — Variants, accessibility and multimedia **[XL]**

Tasks:
- Full `view on <platform>:` with up to 5 variants.
- `split` and `per-platform` modes in `dryn.toml`.
- Full accessibility on every platform.
- Native animations, themes and visual states.
- Phase 3 widgets: `Canvas`, `Video`, `Audio`, `Camera`.
- Visual designer in Studio.
- Debugger, inspector, memory and performance analysis.
- Native plugin ABI, SDK and `dryn plugin` (see `plugins-spec.md`).
- Multimedia and system services (see `services-spec.md`).
- Before starting: prototypes M-1 to M-6 of `services-spec.md`.
- i18n: in-context editing, overflow detection, screenshots, translation memory,
  glossary, import and export in the UI, full pseudo-localization.

Output:
- Demo: a "Chat" and an "Infinite feed" with video.
- Accessibility audit with real screen readers.

### M11 — Version 1.0 **[L]**

Tasks:
- Freeze and document the formats: syntax, bytecode, `.dpk`, `dryn.toml`.
- Official book and tested examples.
- Security review of the payload reader, the VM and the package manager.
- Dependency and license audit.
- Performance tests against the goals.
- Version and compatibility policy.
- Public package registry, if there is capacity to maintain it.

Output:
- Version 1.0 published with signed installers.

## 4. What NOT to do soon **[Decided]**

These features wait until the above is solid:

- Public package registry.
- Full visual designer.
- iOS support with native plugins.
- Blur and costly effects.
- Several windows and several screens.
- Animations shared between screens.
- Payload update inside the app.
- Migrating Studio to DScript.

## 5. Risk register and Plan B

| Risk | Warning sign | Plan B |
|---|---|---|
| IME and mobile keyboard insufficient | P2 or P3 fail | Own layer per platform, with fewer features at first |
| APK signing and manifest in pure Rust | S1 fails | Optional external tool (not mandatory) |
| MSI without Windows | S4 fails | Simple own installer, or MSI only from Windows |
| AppImage in pure Rust | S3 fails | Use `mksquashfs` if available, as optional |
| iOS requires macOS and Apple | M9 | Document that iOS is exported from macOS |
| VM too slow | V1 measures badly | Superinstructions, specialized types, and later native compilation |
| Runtime too large | M4 exceeds the goal | Trimmable features via `feature`, compression, `strip` and LTO |
| Own code editor too costly | M6 slips | Simple editor at first, and use external editors with LSP |
| Abandoned dependencies | Warning in `cargo deny` | Replacement or fork with a decision record |
| `icu4x` data too large | I1 measures badly | Trim data per app language, or lighter alternatives |
| Scope too large | Milestones that stretch | Cut according to section 4 and prioritize the vertical slice |

## 6. How the development agent works **[Decided]**

### Cycle of every milestone

1. Read `CLAUDE.md` and the related specifications.
2. Split the milestone into small tasks.
3. Do the milestone's prototypes and risk tests first.
4. Implement in small, verifiable changes.
5. Write tests together with the code.
6. Measure performance and size.
7. Write a short milestone report.
8. Update the documents if something changed.

### Decision records

- Every important decision is stored in `docs/decisions/NNNN-title.md`.
- Content: context, options, decision, consequences.
- A deviation from a **[Decided]** decision requires a new record.
- The project owner approves changes to language, formats and scope.

### Definition of done

A change is done when:
- It compiles without warnings.
- `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test --workspace` pass.
- It has new tests.
- It documents its public API.
- It does not break the determinism or idle tests.
- It updates the documentation if behavior changed.
- It updates the Spanish mirror of any changed document.
- It adds no dependencies without justification.
- It adds no `unsafe` without a safety comment.
- Every commit is signed off (`git commit -s`).

### Language changes

- A change to DScript syntax or semantics goes through a written proposal.
- The proposal includes examples, impact on blocks and implementation cost.
- It is recorded in `docs/dscript-spec.md` and in a decision record.

## 7. Continuous integration **[Proposal]**

- Matrix: Linux, Windows and macOS.
- Image tests with the CPU backend.
- Export determinism tests.
- Idle tests and memory measurement.
- Scheduled fuzzing of the `.dpk` reader and the parser.
- Android emulator from M8.
- Template size report in every integration.
- Publication of signed templates in every release.
- License audit with `cargo-deny` and `cargo xtask docs-sync`.

## 8. Project governance

- **[Decided]** License: zlib. Owner: Xarvox (record `0001-license-zlib.md`).
- **[Decided]** Naming: Dryn, DScript, Blocks, Dryn Studio (record `0002-naming.md`).
- **[Decided]** Contributions: accepted under zlib with DCO (`Signed-off-by`).
- **[Open]** Trademark usage policy (logo and name in forks).
- **[Open]** Security: a private channel to report vulnerabilities (contact pending).
- **[Open]** Versions: release calendar after 1.0.
- **[Open]** Funding and maintenance: how the project is sustained long term.

## 9. Open questions

- [x] License and owner.
- [ ] Trademark usage policy.
- [ ] Platforms of the first public demo (Linux and Windows first).
- [ ] Team: one or several parallel agents, and how milestones are split.
- [ ] Which milestones require owner approval before moving to the next.
- [ ] Hosting of the documentation. The repository and the templates go on GitHub (record 0024).
- [x] First public release: the preview `0.1.0-alpha.1` (record 0026).
- [ ] Scope of 0.1.0.
