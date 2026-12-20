# M1 report: M-1, play MP3 and WAV on desktop with low latency

Status: **passed** (a real MP3 was added afterwards; low-latency mode and other platforms are not tested).
Code: `prototypes/m1-audio/` (disposable). Machine: Windows 10, default output device, WASAPI shared mode.
Crates: `cpal` 0.18.2 (Apache-2.0) for output; `symphonia` 0.6.1 (**MPL-2.0**) for decoding, used under record 0006
(experiments only).

## Results

| Criterion | Target | Result |
|---|---|---|
| Two formats play through one cross-platform output | WAV and MP3 | WAV (16-bit stereo, 44.1 kHz, a sine tone) played and was resampled to the device rate (48 kHz). MP3 decoded and played, first with a synthetic file and then with a real 192 kbps song (see below) |
| Output latency documented | documented | Callback to playback: **24 to 32 ms** (average 24.0 ms in the final run, maximum 32.4 ms). The device reports a fixed buffer of 480 frames (10 ms at 48 kHz); the latency is about three buffers. `cpal`'s fixed-buffer request of 128 frames was accepted without effect: the buffer stayed 480 |
| No underruns in 10 minutes | 0 | **0 underruns** in 600 s (60,009 callbacks, longest callback 0.11 ms) with a lock-free ring buffer between the decoder thread and the audio callback |
| Failure: latency above about 50 ms with no way to tune | | Not triggered (about 30 ms), but the tuning knob did not work in shared mode |

### The first 10-minute run had 2 underruns

With a `Mutex<VecDeque>` between the decoder thread and the audio callback, the callback used `try_lock` and gave
2 underruns in 10 minutes. The cause is lock contention, not missing data (the queue held 0.5 s). Replacing it with a lock-free
single-producer ring (atomics) gave 0 in a second 10-minute run. **Rule for the engine: the audio callback must never lock or allocate.**

## Real MP3 (added after Xarvox supplied a file)

A 3 min 36 s song, 5.2 MB (about 192 kbps), read from Xarvox's disk and not copied into the repository.

- Probed and decoded without errors: 48 kHz, stereo, 10,369,289 frames = 216.03 s, which matches the bit rate and size.
- Whole file decoded in **0.38 s, 564 times faster than real time**. No non-finite sample. Peak 1.069 (100 samples above 1.0,
  normal for lossy decoding; the output stage must clamp), RMS 0.18.
- Played for 20 s through the same output: 0 underruns, average latency 31.7 ms, longest callback 0.12 ms. The listening quality was
  not judged by a person here.
- ID3 tags were skipped without trouble. Not covered: seeking, VBR variants and gapless playback.

## What was not tested

- The synthetic MP3 stays as a regression test file: 192 valid MPEG-1 Layer III frames of silence made by hand.
- **Low-latency mode.** WASAPI exclusive mode (and ASIO) can give a few milliseconds, but `cpal` 0.18 did not offer it here and the default device
  reported a single buffer size. Latency below about 20 ms on Windows may need a different path. Linux (ALSA, PulseAudio, PipeWire),
  macOS, Android and iOS were not tested.
- Seeking, pause, volume, several sounds at once (mixing) and sound effects with short start-up time.
- Resampling is linear interpolation, good enough for a test, not for music. A proper resampler is needed.
- Only `f32` output devices are handled.

## `symphonia` license and size

- All 12 `symphonia-*` crates are MPL-2.0; every other crate in the tree (including `cpal`) is on the allowed list.
- MPL-2.0 is file-level copyleft: if Dryn only uses the crates unmodified, it must keep the notice and offer the source of those files
  (satisfied by listing them in the third-party licenses file that `dryn export` already adds). Modifying a `symphonia` file would require publishing that file.
  Static linking into a closed binary is allowed, which fits Dryn's own zlib license. This is a summary, not legal advice.
- The player binary is 2.7 MB in release without size tuning (cpal, symphonia WAV and MP3 and PCM). A real size budget is for later.
- Alternatives named in `docs/services-spec.md`: system decoders first (Media Foundation, AVFoundation, MediaCodec). They were not tried.

## Conclusion

No change to a **[Decided]** item. A pure-Rust path (`cpal` plus `symphonia`) works with very low CPU use (longest callback 0.11 ms).
Open decision for Xarvox, before M10: use `symphonia` in the product (accepting MPL-2.0 per file), or system decoders only.
The measurements for that decision still need a lossy format on mobile and one Linux and one macOS run.
