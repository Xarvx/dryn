# M1 report: S2 (inject a payload into a Windows `.exe`) and S3 (rebuild an AppImage)

Status: **S2 passed except the antivirus test. S3 passed on logic only: it was never run on Linux.**
Code: `prototypes/s2-exe/` and `prototypes/s3-appimage/` (disposable). Machine: Windows 10.

## S2: `.exe` with overlay, icon and version info

Crate: `editpe` 0.2.4 (BSD-2-Clause, allowed; `cargo deny` licenses ok for the whole tree).
The template is a tiny Rust program that reads the overlay of its own executable. The injector adds the
overlay and rewrites the resources.

| Criterion | Result |
|---|---|
| The executable still runs | Passed. The patched `.exe` starts and prints its payload |
| Reads its overlay through the trailer | Passed. Trailer: `payload`, length (u64), FNV-1a hash (u64), magic `DRYNPAY1`. A wrong hash or magic means "no payload" |
| Icon and version resources | Passed. Windows reports version 1.2.3.4, product, company and description; the extracted icon is the one supplied (blue ring, checked as an image) |
| Deterministic output | Passed. Two injections give identical bytes. Injecting into an already injected `.exe` also gives identical bytes (idempotent) |
| No antivirus flag | **Not tested.** Windows Defender is disabled on this machine (`MpCmdRun` reports "Product/Feature disabled") |
| Size | Template 121 KB, result 143 KB for a 23-byte payload and a 256 px icon |

Notes:

- The overlay sits after the last section, so the Windows loader ignores it. The cost is that **Authenticode signing must happen
  after injection** (signing covers the file and an appended overlay changes it). This matches the rule in `CLAUDE.md`.
- `editpe` parsed and rebuilt the resource directory without breaking the file. It resizes an icon image to several resolutions
  (the `images` feature pulls the `image` crate; check size and licenses when this goes into `dryn-pack`).
- Only a template compiled by Rust MSVC was tried. Real Dryn runtimes will be larger and may be built differently (for example with a
  manifest of their own); retest then. UPX-packed executables are not supported by `editpe`.
- A real antivirus test and a test of the SmartScreen warning for an unsigned exe remain to be done on a machine with Defender enabled.

## S3: rebuild an AppImage without `mksquashfs`

Crate: `backhand` 0.25.5 (MIT/Apache-2.0). The test builds a stand-in "AppImage": a minimal ELF header (as runtime) followed by a
SquashFS image. The rebuild finds the SquashFS start from the ELF section table end (the AppImage type 2 rule), reads the
image, replaces `payload.dpk`, and writes a new image after the same runtime.

| Criterion | Result |
|---|---|
| Replace content and read it back | Passed (also a 5 MB random payload) |
| Reproducible bytes | Passed. Same input gives the same output, and rebuilding an already rebuilt image changes nothing (timestamps fixed to 0, one owner) |
| Invalid or truncated input | Returns an error, with no panic |
| Works with the official runtime | Passed. With the official `runtime-x86_64` (type2-runtime, 944,632 bytes, downloaded with Xarvox's permission, kept out of the repo), the SquashFS offset computed from the ELF section table is exactly the runtime size, and the rebuild keeps the runtime bytes unchanged |
| Runs on a clean Linux | **Not tested.** There is no Linux machine or WSL here, so a rebuilt AppImage was never executed |

Findings:

- **License:** `backhand` pulls `xxhash-rust` 0.8.21 under **BSL-1.0** (Boost Software License). Xarvox approved BSL-1.0
  (record 0005), so `cargo deny` now accepts it.
- By default `backhand` builds C compression libraries (`liblzma`/xz and `zstd`) from source, so it needs a C compiler. Real AppImages
  use zstd or xz, so some of them are needed. Pure Rust choices (gzip only) could not read most images.
- Rewriting reads the whole image, so exporting a large app costs memory and time proportional to the app size. It was not measured on a large image.
- A real AppImage may have extra data after the SquashFS (a signature section or an update-info section). The stand-in does not have it.

## Conclusion

Both ideas work in principle with allowed or nearly allowed crates. Before closing S2 and S3: antivirus test and a Linux run of a rebuilt real AppImage
(clean VM). Plan B for S3 (`mksquashfs` as an optional tool) is not needed so far.
