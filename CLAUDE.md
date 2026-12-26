# Dryn

Dryn is a Rust engine for building apps of any kind.
It offers Rust performance with the comfort of web development.
It uses no web stack, HTML, CSS or embedded browser.
Apps support multiple languages natively, with a Translations section in Studio.

> Status: initial design. This file is a living document.
> Sections marked **[Open]** wait for a decision.
> Sections marked **[Proposal]** are a reviewable suggestion.

---

## Project documents

Read the matching document before touching that area.
Every document has a Spanish mirror in `docs/es/` (same file name).

| Document | Content |
|---|---|
| `docs/dscript-spec.md` | DScript language: syntax, types, memory, visibility, threads, translatable text |
| `docs/payload-spec.md` | `.dpk` format, templates and export |
| `docs/render-spec.md` | Render, text, layout, animation, input, accessibility |
| `docs/tooling-spec.md` | CLI, Studio, blocks, debugger, packages |
| `docs/plugins-spec.md` | Native Rust extensions: ABI, SDK, distribution |
| `docs/services-spec.md` | Multimedia, permissions, notifications, sensors |
| `docs/i18n-spec.md` | Native multi-language support: catalogs, plurals, Studio section, CLI |
| `docs/glossary.md` | Terms in English and Spanish |
| `docs/roadmap.md` | Milestones, risks, Plan B and way of working |
| `docs/m1-plan.md` | Plan of the M1 risk prototypes (approved) |
| `docs/icons-style.md` | Style guide for Studio icons (draft, reviewed by Xarvox per batch) |
| `docs/reports/` | Reports of the M1 prototypes |
| `docs/decisions/` | Decision records (one per important decision) |
| `docs/es/` | Spanish mirror of every document above |

If two documents contradict each other, raise it. Do not choose silently.

---

## Owner and license **[Decided]**

Record: `docs/decisions/0001-license-zlib.md`.

- Owner: **Xarvox**. Copyright: "Xarvox and the Dryn contributors".
- License: **zlib** (SPDX: `Zlib`).
- "Dryn", "DScript" and "Xarvox" are reserved names. zlib grants no trademark rights.
- Every source file starts with `// SPDX-License-Identifier: Zlib`.
- Every `Cargo.toml` declares `license = "Zlib"`.
- Allowed dependency licenses:
  Zlib, MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, CC0-1.0, BSL-1.0.
- Font files only may also use OFL-1.1 (record 0008).
- Ask Xarvox for approval before accepting MPL-2.0, LGPL, GPL, AGPL or licenses without SPDX.
- Many dependencies require a notice in binaries. `dryn export` must include a
  third-party licenses file in every app (candidate: `cargo-about`).
- Audit licenses in CI with `cargo-deny`.
- Contributions are accepted under zlib. Every commit carries `Signed-off-by` (DCO).
- Checklist: "License: zlib. Owner: Xarvox (record 0001)".

## Project languages **[Decided]**

Record: `docs/decisions/0003-project-languages.md`.

- **Code** is in English: identifiers, comments and commit messages.
- **Documentation** is in English (canonical).
- Every document also has a **Spanish version** in `docs/es/`.
- Code examples are the same in both versions, written in English. Only prose changes.
- A change to an English document updates its Spanish mirror **in the same change**.
- Each file in `docs/es/` starts with `<!-- source: <original path> | hash: <short hash> -->`.
- `cargo xtask docs-sync` fails if a mirror is missing and warns if its hash is stale.
- Markers translate as: `[Decided]`→`[Decidido]`, `[Proposal]`→`[Propuesta]`,
  `[Open]`→`[Abierto]`, `[Risk]`→`[Riesgo]`. The Spanish mirror keeps the Spanish markers.
- Use `docs/glossary.md` to keep terms consistent.
- Product texts (CLI, compiler and Studio messages) use the Dryn translation system
  (see `docs/i18n-spec.md`). Initial languages: English (base) and Spanish.

## Rule R-CAMBIOS (change prompts)

Xarvox reports changes with a **change prompt**. You record them. Steps:

1. Read the whole change prompt.
2. Check whether it contradicts an earlier decision. If so, point it out and ask once.
3. Create a new decision record in `docs/decisions/` with the next number.
   Use status `Accepted`, `Proposal` or `Superseded`, as the prompt says.
4. Update the affected documents **in English and Spanish**.
5. Update `CLAUDE.md` (summary, table and checklist).
6. Update `docs/roadmap.md` if scope or order changes.
7. Run `cargo xtask docs-sync` and the repository checks.
8. Commit with the `docs:` prefix and sign with `-s`.
9. Do not write product code unless the prompt asks for it.
10. Report which files changed and which doubts remain.

A change prompt uses this format:
`Summary`, `Decisions`, `Affected documents`, `Roadmap impact`, `Questions`.

---

## 1. Vision

- Build anything from a notepad to a Discord- or TikTok-style app.
- Offer a comfortable, simple and powerful tool.
- Spare the developer headaches.
- Allow basic and advanced use in the same engine.
- Apps support multiple languages natively, with a Translations section in Studio.

## 2. What Dryn is NOT

- It is not a web engine. It is not a Tauri or Electron clone.
- It is not a game engine.
- It is not Scratch. Blocks are for real apps.
- It is not a security solution.
- It is not server infrastructure.

## 3. Design principles

1. Performance first. Measure before optimizing.
2. Low memory and CPU use. Avoid unnecessary layers.
3. Easy by default. Power available on demand.
4. One single source of truth per concept.
5. No hidden magic. Behavior must be predictable.
6. The developer keeps freedom. Nothing is mandatory.
7. Keep only two languages: Rust and DScript.

## 4. Languages

Dryn has two official languages and one visual view.

| Layer | Role | Status |
|---|---|---|
| Rust | Language of the engine and native extensions | Optional for the user |
| DScript | Dryn's own language | Optional for the user |
| Blocks | Visual view of DScript | Optional for the user |

### Naming **[Decided]**

Record: `docs/decisions/0002-naming.md`.

- **Dryn** is the engine and the toolset.
- **DScript** is the programming language.
- **Blocks** are the visual view of DScript. They are not a third language.
- **Dryn Studio** is the graphical editor.

### Central rule of blocks

- A block is the same as writing DScript.
- Blocks have no semantics of their own.
- Blocks and DScript share the same AST.
- Every block program converts to DScript without loss.
- Every DScript program shows as blocks.
- Do not maintain a third language.

### DScript execution **[Decided]**

Claude makes this decision. The project owner delegated the technical Rust decisions.

- DScript compiles to **bytecode**.
- The VM is register-based (record 0011).
- A **custom VM** runs the bytecode inside the Dryn runtime.
- The VM ships in the precompiled templates (see section 6.1).
- The DScript user never invokes the Rust compiler.
- Do not use a JIT. iOS forbids it and it complicates security.
- Typing is **static with type inference**.
  - The user rarely writes types.
  - Errors appear before running.
  - Typed bytecode is faster.
- UI state is **reactive** by default.
- Concurrency uses simple **async/await**. Do not expose threads to the basic user.

Reasons:

- Compiling is fast: only bytecode is generated.
- The same bytecode runs on every platform.
- It fits template packaging.
- Hot reload is direct.

### Rust interoperability **[Decided]**

- **Fast path (default):** DScript and blocks. No Rust compiling.
- **Native path (optional):** the user writes extensions in Rust.
  - They compile as plugins.
  - Only this path requires the Rust compiler.
  - Cache dependencies to speed up compilation.
- **[Decided]** Native plugins with a stable C ABI and an SDK with macros. See `docs/plugins-spec.md`.
  - Version 1: native plugins only. After 1.0: portable WASM plugins (explore).
  - A native plugin is fully trusted code. There is no isolation.
  - iOS does not allow dynamic native plugins. It requires full compilation.
- **[Decided]** Thread model (details in section 12 of `docs/dscript-spec.md`):
  - The UI runs on a single thread. `state` is only touched there.
  - `spawn` creates cooperative tasks. It does not create threads.
  - `offload` runs heavy work in a thread pool and returns to the UI.
  - Threads do not share memory. They send values (`Sendable`) or messages over channels.
  - `shared type` allows shared memory with automatic locking.
  - No `await` inside `shared` methods and no nested calls between `shared` types.
- **[Decided]** Suggested implementation of the thread model:
  - One VM with its own heap (isolate) per thread. Non-atomic counting inside the thread.
  - Atomic counting only on `shared` objects and sent buffers.
  - UI thread with a local executor. `tokio` thread pool for `offload`.
  - The VM verifier checks that only sendable values cross threads.
- **[Decided]** A DScript draft exists in `docs/dscript-spec.md`.
  - Indentation-based syntax. Every block opens with `:`.
  - Identifiers may use Unicode (UAX #31) (record 0007).
  - No `;` and no block braces.
  - Real visibility: private by default, `pub(pkg)` and `pub`.
  - The compiler and the VM verifier enforce visibility.
  - Visibility is not full security. See section 8.
  - Memory without a collector: release by scope and reference counting.
  - `type` is a value. `ref type` is an object. `weak` breaks cycles.
  - Read the draft before touching the language.

## 5. UI and rendering

- Dryn uses its own renderer. It does not use a webview.
- The renderer gives the same result on every platform.
- The UI is described declaratively.
- The engine computes layout without relying on CSS.
- It supports complex text, text input and accessibility.

The full design is in `docs/render-spec.md`. Read it before touching rendering.
Summary:

- **[Decided]** Draw only when something changes. No continuous loop.
- **[Decided]** Separate UI thread and render thread. The draw list is immutable.
- **[Decided]** GPU backend (`wgpu`) and CPU fallback backend from the start.
- **[Decided]** Flex and grid layout on our own interface (candidate `taffy`).
- **[Decided]** Layout uses logical properties (`start`, `end`) and mirrors for right-to-left.
- **[Decided]** Animations are interpolated in the engine, with no VM per frame.
- **[Decided]** Accessibility by design: every widget declares its semantics.
- **[Decided]** Low-power GPU by default and Direct3D 12 on Windows (records 0009 and 0018).
- **[Risk]** Text, IME and mobile keyboard. Build prototypes P1 to P6 before building on top.
- Crate names are candidates. Compare them before choosing.

### Critical points not to forget **[Open]**

- Accessibility (screen readers). Evaluate `AccessKit`.
- Text input with IME (Chinese, Japanese, Korean, emoji).
- Text rendering: shaping, bidirectional, system fonts.
- Selection, copy and paste, drag and drop.
- Windows, native menus and notifications per platform.
- File dialogs and system permissions.

## 6. Multiplatform

Target platforms: Windows, Linux, macOS, Android, iOS.

### UI modes

1. **Unified (default):** one UI for every platform.
2. **Desktop and mobile:** one UI for desktop and another for mobile.
3. **Per platform:** up to 5 independent UIs.
   - Android, iOS, Windows, Linux, macOS.

### Rules

- App logic is shared across all UIs.
- Only the view layer changes between platforms.
- The developer chooses the mode per project.
- Changing mode must not force rewriting logic.
- A platform without its own UI uses the default UI.

**[Open]** Define how UI variants are declared.
**[Open]** Define export: binary, installer, AAB/APK, IPA.

## 6.1 Template packaging **[Decided]**

Dryn does not compile a full app per platform.
Dryn uses **precompiled templates** and **injects** the app content.

### Central idea

- The Dryn project publishes a precompiled **runtime** per platform.
- The runtime includes the renderer, the VM and libraries.
- The user's app is a **payload**: bytecode, resources and configuration.
- `dryn export` injects the payload into the template.
- The result is a package usable on its platform.
- The template does not change between apps. Only the payload changes.

### Payload format

The full detail is in `docs/payload-spec.md`. Read it before touching `dryn-pack`.
Summary:

- A `.dpk` file with header, sections, index and trailer.
- Templates in `release` profile and `dev` profile (with hot reload).
- Injection modes: `asset`, `bundle`, `overlay`, `sidecar`.
- Deterministic output. A test exports twice and compares bytes.
- Technical risk points are marked **[Risk]**. Validate them with small prototypes first.
- Language catalogs and trimmed regional data travel in the payload (see `docs/i18n-spec.md`).

- Use our own container with version, index and checksum.
- Compress resources.
- The runtime reads the payload from a fixed, documented location.
- Separate the payload from the code. So the template is reused without recompiling.

### Flow per platform

| Target | Template | `dryn export` steps |
|---|---|---|
| Android `.apk` | Base APK with native runtime | Inject payload and resources, align, sign |
| Android `.aab` | Base AAB | Inject, package, sign |
| Windows `.exe` | Base executable | Inject payload, customize icon and metadata, sign (optional) |
| Windows `.msi` | Base MSI | Inject files, generate installer, sign (optional) |
| Linux AppImage | Base executable | Inject payload, add an image with the icon and the app data |
| macOS `.app` / `.dmg` | Base bundle | Inject, sign, notarize (optional) |
| iOS `.ipa` | Base IPA | Inject, sign with the user's certificate |

### Rules

- Sign **after** injecting. Injecting invalidates earlier signatures.
- Support **debug** and **release** signing.
  - Debug: generates a local key automatically.
  - Release: uses the developer's key.
- Never store private keys inside the payload or in logs.
- Implement alignment and signing in **pure Rust** when possible.
  - So the user does not install Java, the Android SDK or extra tools.
  - Evaluate existing crates before writing our own code.
- Every step must be **deterministic**. The same input produces the same package.
- Exporting must take seconds. Measure and watch this time.
- Every template carries a version. `dryn export` validates compatibility.
- If a template is missing, `dryn export` downloads and caches it.
- Verify the checksum of downloaded templates.
- Every export includes a third-party licenses file.

### Known limits

- **iOS and macOS:** signing requires the developer's Apple certificates.
  Dryn automates the process, but cannot avoid that requirement.
- **Native Rust extensions:** force compiling. It is the slow path.
- **App stores:** may ask for their own reviews. Dryn does not control them.
- The runtime is compiled once per Dryn version, in CI, for all platforms.

**[Open]** Define which crates to use for ZIP, APK signing and MSI.
**[Decided]** Templates are published in GitHub releases (record 0024).
**[Decided]** One Ed25519 key, kept in GitHub, signs the templates. `dryn export` checks it (record 0025).
**[Open]** Define whether templates are versioned with the engine or separately.

## 7. Network and data

- Support HTTP and HTTPS requests.
- Support WebSocket and real-time streams.
- Support JSON and common binary formats.
- Support local storage (files and embedded database).
- Offer a simple asynchronous API to the user.
- Use community-proven TLS. Do not implement our own cryptography.

**[Decided]** Async runtime: `tokio`.
**[Decided]** HTTP client: `reqwest` with `rustls`. Avoid depending on OpenSSL.
**[Open]** Review the resulting binary size and trim if it weighs too much.
**[Decided]** Multimedia and system services: see `docs/services-spec.md`.
- Use the system decoders and APIs first.
- Each module is a `feature`. An app without video does not pay its cost.
- Permissions are declared with a reason in `dryn.toml` and requested at the moment of use.
- **[Risk]** Video as a GPU texture, multiplatform camera and video feeds.
**[Decided]** Languages and translation: see `docs/i18n-spec.md`.

## 8. Security: scope and limits

- Dryn does NOT replace encryption.
- Dryn does NOT promise fully secure data.
- Dryn does NOT offer security infrastructure.
- Each developer brings their own encryption and infrastructure.
- Dryn offers comfortable tools to integrate them.
- Use only audited cryptographic libraries. Never write our own cryptography.
- Document this limit clearly for users.
- A native plugin has full trust. Dryn does not isolate it.
- `secure` only wraps the system keychain. It is not our own encryption.

This does not remove the engine's basic security:

- Write safe Rust. Justify every `unsafe` block.
- Validate all external input.
- Do not log secrets.
- Keep dependencies updated and reviewed.

## 9. Architecture **[Proposal]**

A Cargo workspace with small, separate crates.

```
dryn/
├── crates/
│   ├── dryn-core/       # Base types, events, reactive state
│   ├── dryn-render/     # Own renderer
│   ├── dryn-layout/     # Layout engine
│   ├── dryn-text/       # Fonts, text shaping, editing, IME
│   ├── dryn-anim/       # Native animations
│   ├── dryn-ui/         # Widgets and UI tree
│   ├── dryn-platform/   # Windows, input, system (per platform)
│   ├── dryn-net/        # HTTP, WebSocket
│   ├── dryn-dscript/    # Lexer, parser, AST, bytecode compiler
│   ├── dryn-vm/         # Bytecode virtual machine
│   ├── dryn-runtime/    # Runtime precompiled as a template
│   ├── dryn-pack/       # Payload, injection, alignment and signing
│   ├── dryn-plugin-abi/ # C ABI of plugins
│   ├── dryn-plugin-sdk/ # SDK for plugin authors
│   ├── dryn-plugin-host/# Plugin loader of the runtime
│   ├── dryn-media/      # Images, audio and video
│   ├── dryn-camera/     # Camera and microphone
│   ├── dryn-services/   # Permissions, notifications, sensors
│   ├── dryn-i18n/       # Catalogs, plurals, formatting, locale
│   ├── dryn-blocks/     # Visual editor over the AST
│   ├── dryn-cli/        # Commands: new, run, export
│   ├── dryn-fmt/        # Official formatter
│   ├── dryn-lsp/        # Language server
│   ├── dryn-dap/        # Debug adapter
│   ├── dryn-pkg/        # Package manager
│   └── dryn-studio/     # Graphical engine editor
├── xtask/               # Repository tasks (docs-sync)
├── docs/
├── examples/
└── CLAUDE.md
```

Dependency rules:

- `dryn-core` does not depend on any other Dryn crate.
- `dryn-dscript` does not depend on `dryn-render`.
- `dryn-blocks` only depends on the AST of `dryn-dscript`.
- Platform-specific code lives only in `dryn-platform`.

## 10. Developer tools

- **CLI:** create, run, package and export projects.
- **Dryn Studio:** graphical editor with design, code and blocks views.
- **Hot reload:** changes visible without restarting the app.
- **Debugger and profiler:** visible in the editor.
- **Clear error messages:** state cause and solution.
- **Translations:** a first-level Studio section and `dryn i18n` commands.

The full design is in `docs/tooling-spec.md`. Read it before touching the CLI, Studio or blocks.
Summary:

- **[Decided]** Everything Studio does can be done from the CLI.
- **[Decided]** Code, blocks and visual design edit the same AST. No own format.
- **[Decided]** Blocks are generated from signatures and `##` comments.
- **[Decided]** Studio is written first in Rust with `dryn-ui`. Then parts migrate to DScript.
- **[Decided]** No telemetry by default.
- **[Decided]** `dryn-lsp` and `dryn-dap` allow using external editors.
- **[Risk]** Mobile development (adb, iOS) and the code editor as an own widget.

## 11. Code conventions (Rust)

- Use stable Rust. Pin the version in `rust-toolchain.toml`.
- Use edition 2021 or later.
- Run `cargo fmt` before every commit.
- Run `cargo clippy -- -D warnings` before every commit.
- Run `cargo test --workspace` before every commit.
- Avoid `unwrap()` and `expect()` in library code.
- Use `Result` with typed errors (`thiserror`).
- Document every public API with `///`.
- Write tests next to the code you change.
- Measure performance with `criterion` on critical paths.
- Name types and write code, comments and commits in English.
  Documentation is English with a Spanish mirror (see Project languages).

## 12. Roles and working rules

### Roles

- **Design:** defines the architecture, DScript and decisions. Does not write the engine.
- **Development:** another agent implements the engine according to this file and `docs/`.
- **Project owner:** sets the vision and approves decisions.

Rules between roles:

- The development agent treats this file as the source of truth.
- The development agent does not change a **[Decided]** decision on its own.
- If a decision proves unviable, the agent documents the problem and proposes an alternative.
- The development agent does not invent DScript syntax. Consult `docs/dscript-spec.md`.
- Every approved deviation is recorded in this file.
- If code and specification differ, raise a notice. Do not choose silently.

### Rules for any agent

- Respect section 2 (what Dryn is not).
- Do not add web dependencies (webview, HTML, CSS, JS).
- Ask before deciding a point marked **[Open]**.
- Propose several options with advantages and costs.
- Prefer small, verifiable changes.
- Update this file when a decision is made.
- Do not invent DScript APIs. Ask for the specification.
- Keep a single semantics between blocks and DScript.
- The project owner knows little Rust. They delegated technical details.
- Explain every technical decision in simple language with its reason.
- Record every decision in this file as **[Decided]**.
- The project is public and open source. Write with external contributors in mind.
- Do not depend on private tools or paid services.
- Protect the fast path. No new feature may require the basic user to compile Rust.
- Keep templates and payload decoupled.
- Do not add security features that promise full protection.

## 13. Roadmap **[Proposal]**

The full detail is in `docs/roadmap.md`. Read it before starting a milestone.

Strategy:

- Test the hard parts with prototypes before building on top.
- Make a vertical slice (end to end) before widening.
- Desktop first. Mobile later.
- Every milestone ends with a runnable demo and a short report.
- Formats are unstable until version 1.0.

Milestones:

| Milestone | Result |
|---|---|
| M0 | Repository, CI and rules |
| M1 | Risk prototypes and reports |
| M2 | Minimal language: `dryn run hello.ds` |
| M3 | Minimal desktop UI: "Counter" app |
| M4 | Desktop packaging: "Notepad" as `.exe` and AppImage |
| M5 | Hot reload and language server |
| M6 | Blocks and minimal Studio |
| M7 | Network, data, concurrency and i18n |
| M8 | Android |
| M9 | macOS, iOS and installers |
| M10 | Variants, full accessibility and multimedia |
| M11 | Version 1.0 |

First product milestone: a notepad-style app in DScript, exported as an executable (M4).

## 14. Open decisions (summary)

- [x] License: zlib. Owner: Xarvox (record 0001).
- [x] Naming: Dryn (engine) and DScript (language) (record 0002).
- [x] Project languages: English canonical, Spanish mirror (record 0003).
- [x] Native i18n with a Translations section in Studio (record 0004).
- [x] BSL-1.0 added to the allowed dependency licenses (record 0005).
- [x] `symphonia` (MPL-2.0) allowed in experiments only (record 0006).
- [x] DScript lexical rules and Unicode identifiers (record 0007).
- [x] OFL-1.1 for fonts only (record 0008).
- [x] Render defaults: low-power GPU, Direct3D 12 on Windows (record 0009).
- [x] M2 starts while M1 stays open (record 0010).
- [x] `not`, `print` and a register VM (record 0011).
- [x] The length of a list is `len()` (record 0012).
- [x] A one-field type may omit the field name (record 0013).
- [x] Cycle leaks are reported at run time (record 0014).
- [x] `Map` operations: `m[key]` is `V?`, `remove`, `len`, ordered keys (record 0015).
- [x] M2 (minimal language) is closed (record 0016).
- [ ] Compile-time cycle analysis.
- [x] DScript execution: bytecode and own VM.
- [x] Typing: static with inference.
- [x] Async runtime and HTTP client: `tokio` and `reqwest`.
- [x] Template packaging with injected payload.
- [x] Thread model: isolated, with messages, and `shared` with automatic locking.
- [ ] DScript syntax and specification (draft 0.3 exists).
- [x] Payload format `.dpk` and injection modes (draft in `docs/payload-spec.md`).
- [x] Plugin ABI (draft in `docs/plugins-spec.md`).
- [x] Tools: CLI, Studio, blocks, LSP and debugger (draft in `docs/tooling-spec.md`).
- [ ] Mobile development flow (adb, network install, iOS).
- [ ] Public package registry and its security.
- [ ] ZIP, APK signing and MSI crates.
- [x] Template CI: publishes signed templates in GitHub releases (records 0024 and 0025).
- [x] First preview: `0.1.0-alpha.1`, with `dryn.exe` and the template (record 0026).
- [x] Render, layout and animation architecture (draft in `docs/render-spec.md`).
- [x] Accessibility by design (bridge: AccessKit, record 0017).
- [x] Drawing, text and window libraries for desktop (record 0017).
- [x] The GPU draws by default; memory goal of 150 MB (record 0018).
- [x] A component tells its parent with `event` and `emit` (record 0019).
- [x] `label` and `placeholder` of a text field (record 0020).
- [x] Tasks and the module `files` before M7 (record 0021).
- [x] M3 (minimal desktop UI) is closed, with its UI rules and `arboard` (record 0022).
- [x] Libraries and first rules for packaging (record 0023).
- [x] `icon` of an app: one square PNG (record 0024).
- [x] Dryn starts its own AppImages, without the official program (record 0027).
- [ ] Where native plugins go in an AppImage (record 0027).
- [ ] How an event of a component carries a value.
- [ ] Name of the project setting that chooses the CPU.
- [ ] Real IME and mobile keyboard support (high risk).
- [x] Multimedia and services design (draft in `docs/services-spec.md`).
- [ ] Final video, camera and external texture libraries (decide after prototypes M-1 to M-6).
- [ ] Syntax of per-platform UI variants.
- [ ] Export formats per platform.
- [ ] Trademark usage policy (logo and name in forks).
- [ ] Open i18n questions (see `docs/i18n-spec.md`, section 11).

## 15. Glossary

See also `docs/glossary.md` (English and Spanish terms).

- **Dryn:** the whole engine and toolset.
- **DScript:** Dryn's programming language.
- **Block:** visual representation of a DScript construct.
- **AST:** syntax tree shared by DScript and blocks.
- **Dryn Studio:** the engine's graphical editor.
- **UI variant:** a platform-specific view.
