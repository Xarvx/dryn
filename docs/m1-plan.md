# M1 plan: risk prototypes (draft 0.1)

Repository path: `docs/m1-plan.md`.

> Status: **proposal, waiting for approval from Xarvox.** No prototype has started.
> Sizes are relative: **S** (small), **M** (medium), **L** (large).
> Crate data was read from the crates.io API on 2026-12-20 (version, last update, license).
> It is a snapshot. Re-check docs.rs and the repository of each crate before depending on it.
> Candidates are not decisions. Final choices come from the prototype reports.

---

## 1. How prototypes work

- Each prototype lives in `prototypes/<id>/` (outside the main workspace) and is disposable.
- Each one ends with a report in `docs/reports/m1-<id>.md`: **works**, **fails** or **works with changes**.
- Success and failure criteria below are measurable. A prototype that misses a criterion
  triggers the Plan B in `docs/roadmap.md`, section 5.
- A prototype may use dependencies freely **for the experiment**, but the license policy
  (`CLAUDE.md`, "Owner and license") applies to anything that could reach the product.

## 2. License findings to review first

| Crate | License | Issue |
|---|---|---|
| `symphonia` (audio decoding, M-1) | MPL-2.0 | Not in the allowed list. Needs approval from Xarvox |
| `ffmpeg-next` (video, M-3) | WTFPL | Not in the allowed list, and wraps FFmpeg (LGPL or GPL by build). Avoid |
| `zstd` | BSD-3-Clause | Allowed. Links C `libzstd` (check) |
| `blake3` | CC0-1.0 or Apache-2.0 | Allowed |
| `wgpu`, `winit`, `taffy`, `fontdb` | MIT, Apache-2.0 | Allowed |
| `ciborium` | Apache-2.0 | Allowed, but last update 2024-01 (stale). Check alternatives |
| `rustybuzz` | MIT | Allowed, but last update 2024-11. `parley` and `cosmic-text` may replace it |

Decision needed from Xarvox: may a prototype use `symphonia` (MPL-2.0) for the experiment only?
The product would use system decoders first (`services-spec.md`, principle 1).

## 3. Render and text (P1 to P6)

### P1: window with rectangles and text, GPU and CPU **[M]**

- **Goal:** one scene with rounded rectangles and text, drawn by the GPU backend and by the CPU backend.
- **Success:** both backends draw the same scene; the CPU output is byte-identical across two runs
  and across Linux and Windows; GPU output is visually within a documented tolerance;
  falls back to CPU when the GPU fails to initialize.
- **Failure:** CPU output differs between runs or platforms; no usable fallback.
- **Candidates:** window `winit` 0.30.13 (Apache-2.0); GPU `wgpu` 31.0.1 (MIT/Apache-2.0);
  CPU `tiny-skia` 0.12.0 (BSD-3-Clause, updated 2026-02); text `cosmic-text` 0.19.0
  (MIT/Apache-2.0) or `parley` 0.14.0 (Apache-2.0/MIT) with `swash` 0.2.11 or `fontdue` 0.9.5.
- **Needs from Xarvox:** the development machine (OS and GPU). Confirm Windows and Linux are the first targets.

### P2: text field with IME **[L]**

- **Goal:** cursor, selection and IME composition in a text field built over `dryn-text` candidates.
- **Success:** composition works for Japanese and Chinese on Windows (and one Linux IME);
  emoji input works; cursor and selection stay correct with bidirectional text.
- **Failure:** composition events are lost or misplaced; candidate window appears in a wrong position.
- **Candidates:** `winit` 0.30.13 IME events; `cosmic-text` or `parley` for editing and layout.
- **Needs from Xarvox:** a Windows machine with Japanese or Chinese IME installed (can be added in settings).

### P3: the same scene on Android with on-screen keyboard **[L]**

- **Goal:** P1 and a text field running on Android, with the on-screen keyboard.
- **Success:** scene renders at 60 fps on a mid-range device; keyboard opens and closes; typed and
  composed text arrives; rotation keeps state.
- **Failure:** keyboard input or composition unusable through the window library.
- **Candidates:** `android-activity` 0.6.2 (MIT/Apache-2.0) with `winit`; `jni` 0.22.5 for glue.
- **Needs from Xarvox:** an Android phone (ideally mid or low end) and USB debugging.
  Android NDK and SDK are needed on the development machine for this prototype only.

### P4: semantic tree read by a screen reader **[M]**

- **Goal:** expose a small semantic tree (button, text, text field) to a real screen reader.
- **Success:** Narrator or NVDA on Windows announces role, label, state and `lang`; focus changes are announced.
- **Failure:** the bridge cannot express a needed role or the reader ignores the tree.
- **Candidates:** `accesskit` 0.25.2 (MIT/Apache-2.0) with `accesskit_winit` 0.34.3 (Apache-2.0).
- **Needs from Xarvox:** Windows (Narrator is built in). NVDA is free and optional.

### P5: virtualized list of 100,000 items **[M]**

- **Goal:** a list where only visible items exist, scrolling at 60 fps.
- **Success:** stable 60 fps in release; memory grows with visible items, not total items;
  jump-to-index is instant; layout recalculates only the affected range.
- **Failure:** frame time above 16 ms during scrolling, or memory proportional to the item count.
- **Candidates:** `taffy` 0.17.0 (MIT) behind an own interface, or an own simple list layout.

### P6: idle CPU and base memory **[S]**

- **Goal:** measure an idle app built from P1 and P5.
- **Success:** zero frames and ~0% CPU while idle (see `render-spec.md`, section 13);
  base memory below 40 MB on desktop; cold start below 300 ms.
- **Failure:** any continuous redraw loop or timer wakeups while idle.
- **Candidates:** none (measurement). Use `criterion` 0.8.2 (Apache-2.0/MIT) for repeatable timings.

## 4. Packaging (S1 to S4)

### S1: Android manifest and APK signing in pure Rust **[L]**

- **Goal:** generate a binary `AndroidManifest.xml`, inject a file, align and sign an APK without Java or the Android SDK.
- **Success:** an APK built this way installs and starts on a real device; signature scheme v2 or v3 verifies
  (checked once with Google's verifier, an external tool, only to confirm correctness);
  output is byte-identical across two runs.
- **Failure:** device rejects the package, or signing needs an external tool.
- **Candidates:** `zip` 9.10.0 (MIT); `apksig` 0.4.0 (MIT, 2025-12, only ~16k downloads: immature);
  `axmldecoder` 0.5.0 (reads AXML, last update 2023); `rcgen` 0.14.12 for a debug certificate;
  `sha2` 0.11.3. AXML writing probably needs own code. Verify before relying on any of them.
- **Needs from Xarvox:** the same Android phone as P3.

### S2: inject a payload into a `.exe`, patch icon and metadata **[M]**

- **Goal:** append a `.dpk` overlay and patch icon and version info of a Windows executable.
- **Success:** the executable still runs; reads its overlay through the trailer; icon and version resources
  show in Explorer; output is deterministic.
- **Failure:** antivirus flags the result in a basic test, or resource patching corrupts the file.
- **Candidates:** `editpe` 0.2.4 (BSD-2-Clause, 2026-08); `goblin` 0.10.7 (MIT);
  `pelite` 0.10.0 (MIT, last update 2022: stale).
- **Needs from Xarvox:** a Windows machine (the development machine is enough).

### S3: rebuild an AppImage with a new payload **[M]**

- **Goal:** replace the contents of an AppImage squashfs image with a new payload, without `mksquashfs`.
- **Success:** the rebuilt AppImage runs on a clean Linux; reproducible bytes.
- **Failure:** the squashfs writer cannot produce a valid image; then use `mksquashfs` as an optional tool.
- **Candidates:** `backhand` 0.25.5 (MIT/Apache-2.0, 2026-09).
- **Needs from Xarvox:** a Linux machine or WSL2 and a clean Linux VM for the run test.

### S4: generate an MSI without Windows tools **[L]**

- **Goal:** build a working installer from a template on a non-Windows machine.
- **Success:** the MSI installs and uninstalls cleanly on Windows 10 and 11.
- **Failure:** tables or cabinet cannot be produced correctly; then use Plan B (simple own installer).
- **Candidates:** `msi` 0.11.1 (MIT, 2026-10); `cab` 0.6.0 (MIT, 2024-04).
- **Needs from Xarvox:** a clean Windows machine or VM to test install and uninstall.

## 5. Language and VM (V1, V2)

### V1: minimal register VM **[M]**

- **Goal:** a register VM with integers, functions and reference counting; measure speed.
- **Success:** a recursive `fib(32)` and a 10-million-iteration loop run within a documented factor of a
  reference interpreter (target: not slower than 3x a Lua-class interpreter); no leaks in a
  reference-count stress test.
- **Failure:** more than 10x slower than the reference; then apply Plan B (superinstructions, typed ops).
- **Candidates:** none (own code). Use `criterion` for measurements.

### V2: lexer with `INDENT`, `DEDENT` and `:` blocks **[S]**

- **Goal:** lex and parse indentation blocks, including hard cases.
- **Success:** passes a list of at least 50 hard cases (continuation lines, nested blocks, one-line blocks,
  `t"..."` literals, tabs as errors, mixed endings) and a fuzzing run without panics.
- **Failure:** ambiguity that needs a spec change; report it and propose a fix.
- **Candidates:** none (own code). `cargo-fuzz` 0.13.2 (MIT/Apache-2.0) for fuzzing.

## 6. Multimedia (M-1 to M-6)

### M-1: play MP3 and WAV on desktop with low latency **[S]**

- **Goal:** play two formats through a cross-platform output.
- **Success:** round-trip output latency documented; no underruns in 10 minutes of playback.
- **Failure:** latency above ~50 ms with no way to tune it.
- **Candidates:** `cpal` 0.18.2 (Apache-2.0) for output; decoders: system first, or `symphonia` 0.6.1
  (**MPL-2.0, needs approval**); `rodio` 0.23.0 (MIT/Apache-2.0) as a reference; `kira` 0.12.6 (MIT/Apache-2.0).
- **Needs from Xarvox:** answer on the `symphonia` license question (section 2).

### M-2: decode and show a large image, reduced, off the UI thread **[S]**

- **Goal:** decode a very large JPEG to a reduced size without freezing the UI.
- **Success:** UI thread never blocked more than 4 ms; peak memory far below full decoded size
  (reduced decoding); results cached with a memory budget.
- **Failure:** the decoder cannot downscale while decoding and memory spikes.
- **Candidates:** `image` 0.25.10 (MIT/Apache-2.0), `zune-jpeg` 0.5.17 (MIT/Apache-2.0/Zlib),
  `png` 0.18.1, `gif` 0.14.2; system decoders.

### M-3: play an H.264 video as a GPU texture on desktop **[L]**

- **Goal:** a system-decoded video frame imported into `wgpu` as an external texture, without CPU copies.
- **Success:** 1080p30 plays with zero CPU copies of frames and CPU below 15% on the dev machine; A/V sync holds.
- **Failure:** `wgpu` cannot import external textures; then use the copy fallback path and measure its cost.
- **Candidates:** Windows Media Foundation through bindings (to be selected); `gstreamer` 0.25.4
  (MIT/Apache-2.0) on Linux; **avoid** `ffmpeg-next` 9.1.0 (WTFPL, FFmpeg licensing).
  `openh264` 0.9.10 (BSD-2-Clause) is a software fallback to evaluate (check codec patent terms first).
- **Needs from Xarvox:** Windows machine with a GPU; a Linux machine for the GStreamer path (optional).

### M-4: camera preview on Android **[M]**

- **Goal:** camera preview and photo capture on Android.
- **Success:** preview at 30 fps on a mid-range phone; capture saves an image; permission flow works.
- **Failure:** no workable path through JNI without a large Java or Kotlin shim.
- **Candidates:** `jni` 0.22.5 with CameraX; `nokhwa` 0.10.11 (Apache-2.0) for desktop cameras (Android support to verify).
- **Needs from Xarvox:** the Android phone.

### M-5: camera permission request on Android and iOS, with reasons **[M]**

- **Goal:** declare a permission reason in `dryn.toml` and show the real system prompt.
- **Success:** Android manifest and iOS `Info.plist` (and per-language `InfoPlist.strings`) are generated
  correctly; granted, denied and blocked states are all handled.
- **Failure:** iOS rejects the build for missing keys, or localized reasons do not appear.
- **Candidates:** none (depends on S1 for Android and on Apple tools for iOS).
- **Needs from Xarvox:** an Android phone, **and for iOS: a Mac, an iPhone and an Apple developer account**
  (free account is enough for device testing). iOS part is optional until those exist.

### M-6: vertical video feed with preload **[L]**

- **Goal:** a TikTok-style feed with a small player pool, preloading and release.
- **Success:** smooth scroll on a mid-range phone; no more than the device decoder limit alive at once;
  zero decoder leaks after 100 items; pause on hide.
- **Failure:** dropped frames during swipe, or decoders exhausted.
- **Candidates:** system players (MediaCodec, AVFoundation); depends on M-3 and M-4 results.
- **Needs from Xarvox:** a mid-range Android phone.

## 7. Languages (I1)

### I1: plurals and formats with `icu4x`, data size **[M]**

- **Goal:** plural selection and number, currency and date formatting for at least `en`, `es`, `ar`, `ja`,
  and measure the size of trimmed data.
- **Success:** plural categories match CLDR for all test languages (Arabic uses six);
  trimmed data for four languages adds less than 2 MB to a payload (proposed budget, to confirm);
  compiled data can be loaded lazily from the payload.
- **Failure:** data too large or cannot be trimmed per app language; then evaluate lighter alternatives
  or an own CLDR subset.
- **Candidates:** `icu` 2.4.0 (Unicode-3.0, allowed), with `icu_provider` 2.4.0 and `fixed_decimal` 0.7.3
  (Unicode-3.0). Compare with a minimal own plural-rules table generated from CLDR.
- **Needs from Xarvox:** none.

## 8. Proposed execution order and reasons

| Order | Prototypes | Reason |
|---|---|---|
| 1 | V2, V1 | Cheapest and no hardware. They validate the language core that M2 depends on |
| 2 | I1 | Cheap. Settles the `icu4x` size question early, before payload format decisions |
| 3 | P1, P6 | Window, GPU and CPU backends and idle behavior. The base of everything visual |
| 4 | P5 | Reuses P1. Validates layout and virtualization |
| 5 | P2, P4 | The highest-risk text and accessibility items. Better to learn early on desktop |
| 6 | S2, S3 | Desktop packaging for M4. No phone needed |
| 7 | P3, S1 | Need the Android phone. P3 is the highest mobile risk, S1 is the highest packaging risk |
| 8 | S4 | Needs a clean Windows VM. Plan B exists, so it can wait |
| 9 | M-1, M-2 | Low risk. Needed only before M10 |
| 10 | M-3, M-4, M-5, M-6 | The most hardware-dependent. They gate M10, so they can run last |

Notes:

- V1, V2 and I1 can run in parallel with the P series if more than one agent works.
- If P2 or P3 fail, stop and review the window-library decision before S1 and later prototypes.
- Items 1 to 6 need only the desktop development machine.

## 9. What is needed from Xarvox (summary)

| Need | Used by |
|---|---|
| Approval (or not) to use `symphonia` (MPL-2.0) in an experiment | M-1 |
| Development machine details: OS, GPU | P1, P6, M-3 |
| Android phone (mid or low end), USB debugging | P3, S1, M-4, M-5, M-6 |
| Windows with Japanese or Chinese IME added | P2 |
| Clean Windows VM or machine | S2, S4 |
| Linux machine, WSL2 or VM | S3, M-3 (optional) |
| Mac, iPhone and Apple developer account (free is enough to test on a device) | M-5 iOS part, M9 later |
| Signing certificates | Not needed in M1 (debug keys are generated automatically) |

## 10. Open points

- [ ] Exact success thresholds for V1 (reference interpreter choice).
- [ ] Size budget for trimmed `icu4x` data (2 MB is a proposal).
- [ ] Which Windows video API binding to use in M-3.
- [ ] Whether prototypes live in this repository (`prototypes/`) or in a separate one.
