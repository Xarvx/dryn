# M1 report: M-3, H.264 video as a GPU texture on desktop

Status: **passed on Windows with a synthetic video. A/V sync, real footage, 4K, seeking and presenting to a window are not tested.**
Code: `prototypes/m3-video/` (disposable). Machine: Windows 10, Intel i7 7th gen, Intel HD 630 and NVIDIA GTX 1060, release build.
Crates: `windows` 0.62.2 (MIT/Apache-2.0; the same version `wgpu-hal` 31.0.1 uses, so the types are shared), `wgpu` 31.0.1, `image` (only to save a PNG for checking).
No FFmpeg, no GStreamer and no software H.264 library: the decoder is the one that ships with Windows (Media Foundation).

## Key finding

**`wgpu` can use a hardware-decoded video frame without any CPU copy**, through its Direct3D 12 backend and a shared texture. Nothing in `wgpu` is missing:
`wgpu::hal::dx12::Device::texture_from_raw` plus `Device::create_texture_from_hal` wrap an existing `ID3D12Resource`. The failure criterion
("`wgpu` cannot import external textures") did not occur on Windows.

Per frame, everything stays on the GPU:

1. Media Foundation Source Reader decodes with DXVA and returns a Direct3D 11 texture (`IMFDXGIBuffer`). No frame is ever in system memory (600 of 600 frames).
2. The decoder texture is NV12 and is not bindable as a shader resource (bind flags `0x600`: decoder and video encoder). A Direct3D 11 **video processor** converts it to BGRA on the GPU into a shared texture.
3. That texture is shared with the `wgpu` Direct3D 12 device (NT handle, `OpenSharedHandle`) and wrapped as a `wgpu::Texture`. It is created once, not per frame.
4. A **shared fence** orders the two APIs on the GPU: Direct3D 11 signals after the blit, and `ID3D12CommandQueue::Wait` on `wgpu`'s own queue waits for it. The CPU never blocks.
5. A normal `wgpu` shader samples the texture. Readback happened only on four frames, to verify the content.

The extra GPU step (NV12 to BGRA) is a cost, but it also does the colour conversion, so a custom NV12 shader is not needed.

## Results (1920x1080, 30 fps, 600 frames, 8 Mbps H.264 generated with the system encoder)

| Run | Frames | CPU use (paced at 30 fps, 20 s) | Notes |
|---|---|---|---|
| Decode only, Intel HD 630 (default adapter), frames kept as textures | 600 of 600 textures | **0.3% of one core** | CPU frames: 0 |
| Decode only, GTX 1060 | 600 of 600 textures | 0.8% of one core | |
| Full path into `wgpu` and shader, GTX 1060 | 600 | **1.3% of one core (0.2% of the whole CPU)** | 0.27 ms CPU per frame to record and submit |
| Full path into `wgpu` and shader, Intel HD 630 | 600 | 4.6% of one core (0.6% of the whole CPU) | 0.26 ms CPU per frame |
| Software decode (control: DXVA disabled) | 600 in system memory | 40.8% of one core (5.1% of the whole CPU) | 8.1 s of CPU for 20 s of video |

The criterion was "CPU below 15%". Every hardware run is far below it. Software decoding of this clip also stays below 15% of the whole CPU, but it
costs 30 times more than the hardware path and needs frames in system memory; it would grow quickly with 4K or higher bitrates.

Unpaced throughput (how fast the pipeline can go): about 270 frames per second into `wgpu` on either GPU (decode only: about 1,040 fps on the Intel GPU and 266 on the NVIDIA one),
so one decoder has plenty of headroom for a feed that preloads the next video (M-6).

Correctness: the imported texture changed from frame to frame (sampled pixel sums 892,051, 898,423, 896,625 and 883,477 on frames 1, 100, 101 and 300) and a saved frame shows
the generated diagonal gradient and bars with correct chroma. It was also correct on both GPUs. The saved PNG is in the scratchpad, not in the repository.

Pacing: frames are timed against the container timestamps with a sleep. Two frames were more than 8 ms late (worst 49 ms), which matches the frames where the test
paused to read pixels back plus startup; steady state was on time. That was not isolated further.

## Not tested (important)

- **A/V sync.** There is no audio in the test file or in the player. Media Foundation gives timestamps, so the plan is to slave video to the audio clock (M-1's device), but it was not built.
- **Real footage.** The clip is synthetic (gradient and bars), which is easy to decode. Real video with fast motion and B-frames will use more of the decoder. The user's own videos were not used.
- **4K, HEVC, VP9 and AV1.** Support depends on the GPU and on Windows codec packages (HEVC and AV1 are often not installed).
- Seeking, looping, pausing, variable frame rate, rotation metadata, and videos whose size changes.
- Showing frames in a window with a swapchain (the test rendered offscreen). That path is the normal `wgpu` presenting, expected to work.
- Several videos at once (a feed with preload) and decoder leaks over many open and close cycles.
- Hardware decoder limits: the number of simultaneous DXVA sessions differs per GPU, and some drivers fall back to software silently.
- The default Vulkan backend of `wgpu`: this path needs the Direct3D 12 backend. A Vulkan engine on Windows would not use it (Vulkan has its own external-memory import).
- Linux (GStreamer with VA-API or DMA-BUF), macOS (VideoToolbox with IOSurface), Android (MediaCodec with `SurfaceTexture` or `AHardwareBuffer`) and iOS: only the Windows path was built. There is no Linux machine here.

## Findings for the engine

- Use the **Direct3D 12 backend of `wgpu` on Windows** when a video is present. Using `texture_from_raw` is `unsafe` and ties `dryn-media` to the same `windows` crate version as `wgpu-hal`.
  This must be pinned and checked at every `wgpu` upgrade.
- `dryn-media` needs an external-texture interface owned by the renderer (as the services spec already says): `dryn-media` produces a platform texture and a fence, `dryn-render` wraps it.
- Decode with the system decoder first. No codec library was needed, which also avoids the H.264 patent and licence questions of bundling one (see `docs/services-spec.md` section on codecs).
- The hardware decoder is on whichever GPU was chosen for the Direct3D 11 device. It must be the same adapter as `wgpu`'s, found by the adapter LUID; otherwise the shared texture does not open.
- `wgpu` picks the Intel GPU by default on this machine (see the P1 report). Video worked on both, but power use and speed will differ.

## Conclusion

No change to a **[Decided]** item. The external-texture **[Risk]** is reduced for Windows: it works, with zero CPU frame copies and about 1% of one core at 1080p30.
Still open: A/V sync, real footage and the other four platforms. Update `docs/services-spec.md` section 6 with the Windows path above when Xarvox approves the report.
