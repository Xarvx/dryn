# Dryn payload and templates (draft 0.2)

Repository path: `docs/payload-spec.md`.

> Status: draft. Everything can change.
> **[Decided]** = decision made.
> **[Open]** = pending question.
> **[Risk]** = hard technical point. Validate before building on it.

This document develops section 6.1 of `CLAUDE.md`.

---

## 1. Goal

- Export an app without compiling Rust.
- Export in seconds.
- Use the same template for all apps of a platform.
- Get the same result byte for byte with the same inputs.
- Keep the **runtime** (template) and the **payload** (the app) separate.

## 2. Vocabulary

| Term | Meaning |
|---|---|
| Runtime | Native Dryn code: render, VM, network, system |
| Template | Runtime packaged for a target (base APK, base EXE, etc.) |
| Payload | `.dpk` file with the app: bytecode, resources, manifest |
| Packager | `dryn-pack`: injects the payload and signs |
| Target | Platform and output format |
| Slot | Fixed point of the template where something is injected or patched |

## 3. Export flow **[Decided]**

`dryn export <target>` runs these stages in order:

1. **Validate** the project and its configuration (including `require_complete` languages).
2. **Compile** DScript to bytecode.
3. **Build** the `.dpk` payload (including translation catalogs).
4. **Obtain** the template. Use the local cache or download it.
5. **Verify** the template (hash and signature).
6. **Inject** the payload into its slot.
7. **Patch** metadata (name per language, icon, version, permissions).
8. **Process**: align, compress, package.
9. **Sign** (debug or release).
10. **Verify** the final result.
11. **Write** the output file, plus a third-party licenses file.

Rules:

- Each stage is a pure function of its inputs, except network and disk.
- A stage that fails stops the process and leaves no half-written files.
- The final file is written to a temporary file and renamed at the end.
- Output is deterministic. See section 9.

## 4. `.dpk` payload format **[Decided]**

### Structure

```
┌──────────────────────────┐
│ Header (64 bytes)        │
├──────────────────────────┤
│ Section: manifest        │
│ Section: bytecode        │
│ Section: ui_variants     │
│ Section: i18n            │
│ Section: assets          │
│ Section: plugins         │
│ Section: debug (optional)│
│ Section: signature (opt.)│
├──────────────────────────┤
│ Index (TOC)              │
├──────────────────────────┤
│ Trailer (32 bytes)       │
└──────────────────────────┘
```

### Header (64 bytes)

| Field | Size | Content |
|---|---|---|
| `magic` | 8 | `DRYNPAK\0` |
| `format_major` | 2 | Format version. Incompatible change |
| `format_minor` | 2 | Format version. Compatible change |
| `bytecode_version` | 2 | Bytecode version |
| `flags` | 4 | Bits: `DEBUG`, `HAS_SIGNATURE`, `HAS_PLUGINS` |
| `min_runtime` | 6 | Minimum runtime version (major, minor, patch) |
| `toc_offset` | 8 | Position of the index |
| `toc_len` | 8 | Size of the index |
| `toc_hash` | 16 | Truncated BLAKE3 hash of the index |
| `reserved` | 8 | Zeros |

- Integers are little-endian.
- The rest of the header is reserved for growth.

### Trailer (32 bytes)

| Field | Size | Content |
|---|---|---|
| `magic_end` | 8 | `DRYNEND\0` |
| `payload_len` | 8 | Total payload size |
| `header_offset_from_end` | 8 | Distance from the end to the header |
| `crc32` | 4 | CRC of the trailer |
| `reserved` | 4 | Zeros |

The trailer allows finding the payload when it is at the end of a file (overlay mode).

### Index (TOC)

- Ordered list of entries, in CBOR.
- Each entry: `name`, `kind`, `offset`, `stored_len`, `raw_len`, `codec`, `hash`.
- `codec`: `none` or `zstd`.
- `hash`: full BLAKE3 of the uncompressed content.
- Order is alphabetical by `name`. This guarantees determinism.
- The runtime rejects entries whose `raw_len` is larger than the manifest limit.

### Sections

**`manifest`**
- Format: CBOR. `dryn inspect` shows it as readable text.
- Minimum fields:
  - `app_id`, `name`, `version`, `build`.
  - `name` can be a per-language map: `{ en = "Notes", es = "Notas" }`.
  - `entry`: entry component.
  - `platforms`: supported platforms.
  - `permissions`: requested permissions. Each reason can be a per-language map
    or an `i18n` key.
  - `languages`: app languages (BCP 47 tags).
  - `default_language`: source language.
  - `fallback`: regional fallbacks (`es-MX` → `es`).
  - `window`: size, title, resizable.
  - `icons`: references to resources.
  - `limits`: maximum uncompressed size per entry.
  - `plugins`: required native extensions.
  - `min_runtime`.

**`bytecode`**
- One chunk per DScript module. **For now, one for the whole program**, `bytecode/app`, in `postcard` (record 0023).
- A runtime only runs its same bytecode version.
- Each chunk contains: constants, functions, types and visibility metadata.
- It includes the information the VM verifier needs.
- Compression: `zstd`.

**`ui_variants`**
- Index of the views: default and per platform.
- Each variant points to a bytecode chunk.
- The runtime picks the variant for its platform at startup.
- Supports up to 5 variants plus the `mobile` and `desktop` groups.

**`i18n`**
- One binary catalog per language (`i18n/<tag>.cat`). TOML is never parsed at runtime.
- Keys are stored as **numeric identifiers**. The key-to-id table is built at compile time.
- Catalogs load **lazily**, per language.
- Each catalog stores texts, plural forms by CLDR category, and typed placeholders.
- Regional formatting data (CLDR) is stored here, **trimmed to the app languages**.
  It does not go in the template, so the runtime does not grow.
- See `i18n-spec.md`.

**`assets`**
- One file per entry.
- Already compressed formats (PNG, JPEG, MP3, MP4) are stored with `codec = none`.
- Uncompressed entries are aligned to 4096 bytes. So they can be memory-mapped.
- Names use `/` and contain no `..`.

**`plugins`**
- List of native extensions and their target. See `plugins-spec.md`.
- The real binary lives in the native place of the platform. See section 7.

**`debug`** (debug profile only)
- Source map, variable names and lines.
- Removed in release.

**`signature`** (optional)
- Ed25519 signature of the index with a developer key.
- Detects unauthorized changes.
- It hides nothing. See section 10.

### Compatibility

- Different `format_major`: the runtime rejects the payload.
- Greater `format_minor`: the runtime accepts it and ignores unknown fields.
- `min_runtime` greater than the runtime: the runtime rejects the payload.
- `bytecode_version` outside the runtime range: the runtime rejects the payload.
- Every rejection shows a clear message with the cause and the fix.
- `dryn export` picks the template compatible with the payload.

## 5. Where the payload lives **[Decided]**

Each template declares a **payload mode**.

| Mode | Where it is | Platforms |
|---|---|---|
| `asset` | File inside the package (`assets/dryn/app.dpk`) | Android |
| `bundle` | File inside the bundle (`Resources/app.dpk`) | macOS, iOS |
| `overlay` | Inside the executable, after its code, with trailer | Windows `.exe`, AppImage |
| `sidecar` | File next to the executable | Windows `.msi` and Linux without AppImage |

### Interface in the runtime

The runtime does not know the mode. It uses a common interface:

```rust
pub trait PayloadSource {
    /// Returns a reader with random access to the payload.
    fn open(&self) -> Result<Box<dyn ReadAt + Send + Sync>, PayloadError>;
}
```

- Each platform implements `PayloadSource` in `dryn-platform`.
- The rest of the runtime only sees `ReadAt`.
- This keeps the runtime identical across modes.

**[Open]** Windows: overlay or PE resource?
- Overlay is simple to inject.
- Some antivirus products distrust overlays.
- A PE resource requires rewriting the executable.

## 6. Templates

### Template contents

```
template-<version>-<target>-<profile>/
├── template.toml       # descriptor
├── base/               # template files (APK, EXE, etc.)
└── SHA256SUMS
```

### `template.toml` descriptor

```
dryn_runtime = "0.1.0"
target = "android-arm64"
profile = "release"            # release or dev
payload_mode = "asset"
payload_path = "assets/dryn/app.dpk"
bytecode_versions = [1]
format_major = 1

[slots]
app_id = "AndroidManifest.xml"
label = "AndroidManifest.xml"
version = "AndroidManifest.xml"
permissions = "AndroidManifest.xml"
icons = "res/mipmap-*/ic_launcher.png"
```

- The descriptor lists the **patch points** (slots).
- `dryn-pack` does not guess. It only touches what the descriptor declares.

### Profiles

| Profile | Content |
|---|---|
| `release` | Minimal runtime. No development server. No debugger |
| `dev` | Runtime with hot reload, inspector and debug messages |

- The `dev` profile opens a local connection to receive new bytecode.
- The `release` profile opens no development port.
- They are two different templates. It is not a runtime option.

### Distribution

- A CI pipeline builds the templates of each version.
- Each template is one file: `dryn-template-<version>-<target>-<profile>.tar.zst`.
- Each version publishes a signed `SHA256SUMS` list.
- The signature is `SHA256SUMS.sig` (Ed25519). The CLI carries the public key to verify it (record 0025).
- The local cache is at `~/.dryn/templates/`. The variable `DRYN_HOME` changes `~/.dryn`.
- `cargo xtask template` makes the template of this computer and puts it there, for whoever develops Dryn. With `--archive <folder>` it also writes the file to publish.
- Without a connection, `dryn export` uses the cache.
- If a template is missing and there is no network, the CLI says so and explains how to get it.

**[Decided]** Templates are published in the GitHub releases of the repository of Dryn (record 0024).
**[Open]** Maximum acceptable size per template.

## 7. Detail per target

### Android (`.apk`, `.aab`)

Injection:
- Adds `assets/dryn/app.dpk` to the APK ZIP file.
- Adds plugin libraries in `lib/<abi>/`.
- Replaces the icons.

Manifest patch:
- `AndroidManifest.xml` is in binary format (AXML).
- The packager **generates** a new AXML from the manifest template.
- It uses literal strings for the app name. This avoids editing `resources.arsc`.
- Patches: package, name, `versionCode`, `versionName`, permissions.
- Localized app name and supported languages: **[Risk]** they need per-language
  resources in the package (`resources.arsc`). See `i18n-spec.md`, section 6.

Processing and signing:
- Aligns files to 4 bytes. Uncompressed `.so` files align to 16 KB.
- Signs with scheme v2 or v3.
- Debug: local key generated automatically.
- Release: developer key.

**[Risk]** Writing AXML and the v2/v3 signature in pure Rust.
- Look for existing crates before implementing.
- If there is no reliable option, evaluate external tools as an optional fallback.
- Do not drop the "no Java or SDK" goal.

### Windows (`.exe`)

- `overlay` mode: appends the payload to the end of the executable.
- Patches icon and version metadata.
- Authenticode signing is optional.
- **Sign after injecting.** The runtime skips the signature to find the payload.

Precise rules **[Decided]** (record 0023):

- `dryn export windows [project]` gives an `.exe` for 64-bit processors, in `build/windows/` inside the project.
- `dryn build [project]` leaves the `.dpk` in `build/`.
- Only a project can be exported. Its `dryn.toml` needs `id` and `version`, of one to four numbers.
- `id` is like `com.example.notes`: two or more parts joined with `.`. Each one starts with a letter and has letters without accents, digits, `-` or `_` (record 0027).
- The window starts at 800 x 600. `dryn.toml` cannot change it yet.
- `icon` in `dryn.toml` is a square PNG of 256 to 2048 pixels on each side, inside the project. The `.exe` carries it in 16, 20, 24, 32, 40, 48, 64 and 256 pixels. Without it, the app has the icon of Dryn (record 0024).
- The icon goes in the `.exe` or in the `.AppImage`, not in the `.dpk`, for now.

**[Risk]** Patching icons and metadata of the Windows executable in pure Rust.

### Windows (`.msi`)

- The template contains the executable and the installer structure.
- The packager adds the executable with the payload and the files.
- It generates tables, identifiers and version.
- Optional signing.
- Installer languages: **[Open]**.

**[Risk]** Generating MSI without Windows tools.

### Linux (AppImage)

Precise rules **[Decided]** (record 0027):

- `dryn export linux [project]` gives an `.AppImage` for 64-bit processors, in `build/linux/` inside the project. Windows can make it too, but its files cannot say that they may run. In Linux, `chmod +x` allows it.
- The program starts the app itself. Nothing has to be installed, not even FUSE.
- The payload goes in `overlay` mode, before the list of sections that closes the program. A tool that copies only the program takes the app with it.
- After the program there is an image, so that the tools of Linux recognize the app. It is a SquashFS 4.0 that is not compressed, with these files:
  - `<id>.desktop`: the name in each language, the version, and whether it is a console program.
  - `<id>.png` and `.DirIcon`: the icon, in 256 pixels.
  - `AppRun`: starts the `.AppImage` that the variable `APPIMAGE` names, for the tools that take out the image.
- The window tells the system the `id` of the app, and Linux finds the icon with it. It shows once the app is in the menu, which is done by tools such as Gear Lever or AppImageLauncher.
- Options that start with `--appimage-` are for the official program. Here they end with code 127, without opening the app.
- It needs glibc 2.35 or newer: Ubuntu 22.04, Debian 12 and later ones.

### macOS (`.app`, `.dmg`)

- Adds `app.dpk` to `Contents/Resources/`.
- Patches `Info.plist`, including `CFBundleLocalizations`.
- Generates `InfoPlist.strings` per language.
- Signs with the developer certificate.
- Notarization: optional, requires an Apple account.

### iOS (`.ipa`)

- Adds `app.dpk` to the bundle.
- Patches `Info.plist`, including `CFBundleLocalizations`, and generates `InfoPlist.strings` per language.
- Signs with the developer's certificate and provisioning profile.
- **iOS does not allow loading external native code.** Native plugins must be linked.
  - An iOS app with native plugins requires a full compilation.
  - Without native plugins, the template is enough.

### Native plugins (summary)

| Target | Injected into the template? |
|---|---|
| Android, Windows, Linux, macOS | Yes, as a dynamic library |
| iOS | No. Requires compiling |

## 8. Runtime startup **[Decided]**

1. Find the payload with `PayloadSource`.
2. Read the trailer and the header.
3. Check `magic`, versions and `min_runtime`.
4. Verify the index hash.
5. Read the index and the manifest.
6. Apply the manifest limits.
7. Select the UI variant for the platform.
8. Choose the language: saved app preference → system language list → default language.
9. Load the bytecode chunks needed for startup, and the catalog of the chosen language.
10. Verify each chunk: hash, types, visibility and concurrency.
11. Load the declared plugins.
12. Create the UI thread and its VM.
13. Run the entry component.

Rules:

- Resources load on demand.
- Unused bytecode loads lazily.
- Other language catalogs load only when the language changes.
- A startup error shows a clear error screen, not a silent exit.
- Startup time is a project metric. Measure it.

## 9. Determinism **[Decided]**

Same inputs produce the same file.

- The index is sorted.
- Stored times are fixed (`SOURCE_DATE_EPOCH` or zero).
- The developer machine paths are not stored.
- The username and the machine are not stored.
- ZIP files are written in order and with fixed times.
- Signatures use deterministic algorithms whenever possible.
- Catalog key identifiers are assigned in sorted key order.
- An automated test exports twice and compares the bytes.

## 10. Security: scope and limits

This follows section 8 of `CLAUDE.md`.

The payload **does** offer:
- Corruption detection by hashes.
- Change detection with the developer's Ed25519 signature.
- Limits against malicious compressed files (zip bombs).
- Bytecode verification before running it.
- A parser robust against damaged input.

The payload does **not** offer:
- Hidden secrets. Anyone with the file can read it.
- Encryption of code or resources.
- Protection against reverse engineering.
- Protection against an attacker with control of the device.

If the developer needs encryption, they add it with their own methods.
Do not store keys inside the payload.

## 11. Required tests for the development agent

- Round trip: building a payload and reading it gives the same result.
- Determinism: two exports produce identical bytes.
- Fuzzing of the `.dpk` reader with `cargo-fuzz`.
- Tests with truncated payloads, bad hashes and exceeded limits.
- Version compatibility tests (`format_major`, `format_minor`).
- Check that every final package opens on its platform (in CI).
- Measurement of export time. Goal: seconds.
- Measurement of the size of each template.
- Catalog tests: lazy load, missing key fallback, trimmed regional data.

## 12. Suggested `dryn-pack` API **[Proposal]**

```rust
pub struct Template { /* descriptor and base files */ }
pub struct Payload  { /* manifest, bytecode, resources */ }
pub struct AppMeta  { /* name per language, id, version, icons, permissions */ }
pub struct Signing  { /* debug or release, keys */ }

pub trait Packager {
    fn target(&self) -> Target;
    fn export(
        &self,
        template: &Template,
        payload: &Payload,
        meta: &AppMeta,
        signing: &Signing,
        out: &mut dyn std::io::Write,
    ) -> Result<(), PackError>;
}
```

- One packager per target. All share the `.dpk` reader and writer.
- ZIP, AXML, signature and squashfs operations live in separate modules.
- Each module has its own tests.

## 13. Open questions

- [ ] Windows: overlay or PE resource?
- [ ] Crates for ZIP, AXML, APK signing and MSI. Dryn writes the image of an AppImage itself (record 0027).
- [x] Where templates are published: GitHub releases (record 0024).
- [ ] Maximum template and runtime size.
- [ ] Format of developer signing keys and their storage.
- [ ] Payload update without reinstalling (in-app updates).
- [ ] `.aab` support for stores.
- [ ] An iOS app with native plugins: full compilation flow.
- [ ] Content and format of the already-verified bytecode cache.
- [ ] Localized app name on Android (`resources.arsc`) and MSI installer languages.
