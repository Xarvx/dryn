# M1 report: M-2, decode and show a large image, reduced, off the UI thread

Status: **passed for baseline JPEG. Progressive JPEG, PNG, GIF and EXIF orientation are not tested.**
Code: `prototypes/m2-image/` (disposable). Machine: Windows 10, Intel i7 7th gen (4 cores, 8 threads). Release build.
Crates: `zune-jpeg` 0.5.17 (MIT/Apache-2.0/Zlib) with `zune-core` 0.5, `image` 0.25.10 (only to generate the test file). Licenses: `cargo deny` ok.

## Key finding

`zune-jpeg` 0.5.17 decodes JPEG with a **reduced IDCT** (`JpegDecoder::decode_scaled_into` with a `JpegScale` of 1/8 up to 7/8 of the size).
The decoder produces the small image directly instead of decoding the full image and shrinking it. This is what the failure criterion
asked about ("cannot downscale while decoding"), and it can. The scale is chosen as the smallest ratio that still covers the wanted width.

## Results

Test file: a generated 10,000 x 7,500 JPEG (75 megapixels, 12.1 MB, quality 85). Fully decoded it is 225 MB.
Memory is the peak of bytes allocated during the decode, counted with an allocator wrapper (the 12 MB file read is not included).

| Wanted width | Decoded size | Time | Peak extra memory |
|---|---|---|---|
| full decode (baseline) | 10000 x 7500 | 0.32 s | 225.5 MB |
| 800 px (scale 1/8) | 1250 x 938 | 0.29 s | **11.1 MB** |
| 1600 px (scale 1/4) | 2500 x 1875 | 0.37 s | 42.7 MB |
| 5000 px (scale 1/2) | 5000 x 3750 | 0.72 s | 169.4 MB |

- At 1/8 the peak is **5% of the full decode**, as the criterion needs ("far below the full decoded size"). Peak memory is about three times the result
  (internal planes plus the converted output). At 1/2 the saving is small, so very large targets still cost memory.
- The decode time barely drops at 1/8 (0.29 s against 0.32 s): entropy decoding of the whole file is the cost, so reduction saves memory, not much time.
- `zune-jpeg` documents that scaled output is frame-buffered, not a bounded-memory scanline API. A true low-memory streaming decode would need the scanline API with
  our own downscaling; not tried.

### UI thread

A simulated UI thread ticks every millisecond, drains finished images and sleeps, while worker threads decode 400 to 700 px versions of the big file.
This measures how much the decoding disturbs the UI thread, not real UI work.

| Workers | Decodes | UI tick gap p50 / p99 / max | Ticks over 5 ms |
|---|---|---|---|
| 1 | 1 | 1.53 / 2.25 / 2.30 ms | 0 |
| 2 | 40 | 1.53 / 2.09 / 2.71 ms | 0 |
| 6 | 60 | 1.87 / 2.40 / 3.55 ms | 0 |

The 1 ms sleep has about 0.5 ms of operating system overhead, so a gap of about 1.5 ms is the baseline. Even with 6 workers on an 8-thread CPU the
largest gap was 3.55 ms, under the 4 ms target. Handing a finished image to the UI is a move of a buffer (no copy), and uploading it to the GPU is a separate cost
that was not measured.

### Cache with a memory budget

An LRU cache keyed by string holds decoded images up to a byte budget (8 MB in the test) and evicts the least recently used ones; an image larger
than the whole budget is not stored. After 100 decodes it held 2 images and 7.0 MB, never more than the budget.

## Not tested

- **Progressive JPEG** (the reduced path may reject or handle it differently), CMYK, 12-bit and arithmetic-coded JPEG; corrupt files (the decoder has a cancel hook that was not used).
- **PNG, GIF, WebP and other formats**, which have no reduced decoding: a large PNG needs full decoding or a streaming row decoder. Open item for the services spec.
- EXIF orientation (phone photos) and color profiles.
- Cancelling a decode when the image scrolls out of view (the cancel hook exists), priorities, and de-duplicating identical requests.
- Real GPU upload and the quality of reduced-IDCT images next to a proper resampling filter.
- The decode speed (240 MP/s here) depends on the content; a generated gradient is easy to decode. Photos will be slower.
- Android and iOS: system decoders (`BitmapFactory` with `inSampleSize`, ImageIO thumbnails) are the usual way there.

## Conclusion

No change to a **[Decided]** item. The reduced decoder gives a 20 times smaller peak at 1/8 and keeps a simulated UI thread within the 4 ms target. Add to `docs/services-spec.md`:
decode images at the size they are shown, in a worker pool, with a byte-budgeted cache and a cancel hook.
