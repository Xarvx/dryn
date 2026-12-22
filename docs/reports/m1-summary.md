# M1 summary: prototype results and pending decisions

Date: 2026-12-22. Status: **M1 is not finished.** Everything that can run on the development machine (Windows 10) has run.
The rest needs hardware or accounts that are not available. Details are in each report in `docs/reports/`.

## 1. Results

| Id | What was tested | Result | Main number or limit |
|---|---|---|---|
| V2 | Indentation lexer | **Passed** | 74 hard cases, fuzzing without panics |
| V1 | Register VM | **Passed** | `fib(32)` 0.30 s. Lua comparison is an estimate (Lua not installed) |
| I1 | Plurals and formats (`icu4x`) | **Passed**, currency not tested | 235 KB of data for `en`, `es`, `ar`, `ja` |
| P1 | Rectangles and text, GPU and CPU | **Partly** | Linux determinism and presenting GPU frames in a window not tested |
| P6 | Idle cost | **Passed** | 0 frames idle, 36 MB (budget 40 MB), about 130 ms to first frame |
| P2 | Text field with IME | **Partly** | Japanese works; cursor fails with right-to-left text; no Chinese or Linux IME |
| P4 | Screen reader | **Passed on Windows** | Language switching inconclusive (no voices installed) |
| P5 | 100,000 item list | **Passed** | p99 1.6 ms per frame; about 12 bytes of memory per row |
| S2 | Payload in `.exe` | **Passed**, no antivirus test | Deterministic, icon and version info work |
| S3 | Rebuild AppImage | **Logic only** | Never run on Linux |
| M-1 | Audio playback | **Passed** | 0 underruns in 10 minutes, latency about 30 ms |
| M-2 | Large image, reduced | **Passed for baseline JPEG** | 11 MB peak instead of 225 MB |
| M-3 | H.264 video as GPU texture | **Passed on Windows, partly** | No CPU copies, about 1% of a core; A/V sync not tested |

No result changes a **[Decided]** item. None of the plan's failure criteria stopped a line of work. The P2 cursor problem comes from the
prototype's own logical-order movement; the cursor movement that `cosmic-text` offers was not tried.

## 2. Not run yet

| Item | Needs |
|---|---|
| P3 (Android rendering and keyboard), S1 (APK), M-4, M-5 (Android part), M-6 | An Android phone with USB debugging |
| S3 run, P1 determinism, P2 Linux IME | A Linux machine or virtual machine |
| S4 (MSI), S2 antivirus test | A clean Windows machine with Defender on |
| M-5 iOS part, macOS checks | A Mac, an iPhone and an Apple developer account |

The highest remaining risk is **P3** (keyboard and composition on Android).

## 3. Decisions for Xarvox

Xarvox accepted recommendations 1 to 7 on 2026-12-22 (records 0007 to 0010) and approved starting M2. Item 8 stays open.

| # | Question | Recommendation and reason | Needed before |
|---|---|---|---|
| 1 | Accept the 8 lexer rules in the V2 report? | **Accept.** They are tested and contradict nothing | M2 |
| 2 | Allow non-ASCII identifiers (for example `año`)? | **Allow**, following the Unicode identifier standard (UAX #31). Dryn targets several languages | M2 |
| 3 | Allow the SIL OFL license for fonts only? | **Allow**, for bundled fonts only. Needed for a test font and identical text on every platform | M3 |
| 4 | Accept about 12 bytes of memory per list row? | **Accept.** 1.2 MB for 100,000 rows; a sparse structure can come later | M3 |
| 5 | Which GPU by default? | **The low-power one**, with a project setting for high performance. It matches principle 2 | M3 |
| 6 | Use Direct3D 12 as the default `wgpu` backend on Windows? | **Yes.** The video path needs it, and one backend is less to test | M3 |
| 7 | Use `symphonia` (MPL-2.0) in the product? | **Decide at M10**, after trying the system decoders | M10 |
| 8 | Contact address for the code of conduct and security reports | No recommendation beyond: not your personal email. A project alias or GitHub private reporting would work | Publishing the repository |

## 4. Specification updates that follow from the results

To be recorded through rule R-CAMBIOS once approved:

- `docs/dscript-spec.md`: the lexer rules (decisions 1 and 2).
- `docs/render-spec.md`: scroll anchoring in virtual lists, visual cursor movement in bidirectional text, highlight of the IME segment being converted.
- `docs/services-spec.md`: decode images at display size with a budgeted cache; the audio callback never locks or allocates; the Windows video path.

## 5. Suggested next step

M2 (minimal language) depends only on V1 and V2, which passed, and needs no new hardware. It could start while M1 stays open for the phone
and Linux items. This changes the milestone order in `docs/roadmap.md`, so it needs your approval.
