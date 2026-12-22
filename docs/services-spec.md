# Multimedia and system services (draft 0.2)

Repository path: `docs/services-spec.md`.

> Status: draft. Everything can change.
> **[Decided]** = decision made.
> **[Proposal]** = reviewable suggestion.
> **[Open]** = pending question.
> **[Risk]** = hard technical point. Build a prototype before building on it.
>
> Crate names and system API names are **candidates**.
> The development agent must verify maturity, license and support before choosing.

---

## 1. Goal

- Allow rich apps: chat, social network, player, camera, notes with attachments.
- Use the native system services when they exist.
- Give DScript a simple API, the same on every platform.
- Keep the runtime size and battery consumption low.
- Ask for permissions in a clear and consistent way.

## 2. Principles **[Decided]**

1. **Use the system first.** System decoders and encoders use hardware and add no size or licenses.
2. **One API for all platforms.** Differences are documented.
3. **Everything heavy goes off the UI thread.** Decoding and encoding do not freeze the app.
4. **Every permission is requested with a reason.** The user sees why.
5. **Optional features by `feature`.** An app without video does not pay the cost of video.
6. **No own cryptography.** Dryn only wraps what the system offers.

## 3. DScript module map

| Module | Function |
|---|---|
| `media.image` | Load, decode and transform images |
| `media.audio` | Play, record and mix audio |
| `media.video` | Play video |
| `media.camera` | Camera and microphone |
| `perm` | Permissions |
| `notify` | Notifications |
| `sys` | Clipboard, share, links, battery, network, folders |
| `sensors` | Accelerometer, gyroscope, location |
| `secure` | System secure storage (keychain) |
| `i18n` | Languages, formats and translations (see `i18n-spec.md`) |

Each module is a runtime `feature`. The template profile includes the most common ones.

**[Open]** Which modules go in the base template and which require an extended template.

## 4. Images **[Decided]**

### Formats

- Required: PNG, JPEG, WebP, GIF (with animation).
- Recommended: AVIF, HEIC (if the system offers it).
- SVG: as vector, drawn by the engine. **[Open]** Library (for example `resvg`).

### Rules

- Decoding happens **off the UI thread**.
- Large images are **reduced to the size of use** when decoding.
- There is a **cache with a memory budget**. The least used are released.
- Remote images are downloaded, stored in a disk cache and decoded on demand.
- While loading, the widget shows a placeholder. If it fails, it shows an error state.
- Long lists cancel the loads of items that left the screen.

### API

```
Image source = "assets/logo.png" fit = cover
Image source = url "https://example.com/photo.jpg" placeholder = Spinner

let img = await media.image.load(bytes)
let small = img.resize(256, 256)
let data = small.encode(Format.jpeg, quality = 80)
```

Candidates: `image`, `zune-image`, system decoders.

## 5. Audio

### Capabilities

- Play files and streams (MP3, AAC, OGG, FLAC, WAV).
- Mix several tracks, volume, panning.
- Record from the microphone.
- Play in the background (with the rules of each system).
- Control from the lock screen and headphones. **[Open]**

### Rules

- Use the system decoder when it exists.
- Otherwise, use a Rust decoder (candidate: `symphonia`).
- Output uses a cross-platform audio library (candidate: `cpal`).
- Audio runs on its **own real-time thread**. It never blocks or allocates memory there.
- Latency is measured and documented per platform.

### API

```
let click = await media.audio.load("assets/click.wav")
click.play()

let music = media.audio.stream(url "https://example.com/song.mp3")
music.volume = 0.8
music.play()
music.on ended:
    next_song()

let recorder = await media.audio.record()
...
let data = recorder.stop()
```

## 6. Video **[Risk]**

Video is the most delicate part of multimedia.

### Playback

- Use **system** decoders:
  - Android: `MediaCodec` or ExoPlayer.
  - iOS and macOS: `AVFoundation` and `VideoToolbox`.
  - Windows: `Media Foundation`.
  - Linux: **[Open]** GStreamer, FFmpeg or VA-API.
- Target formats: H.264, H.265, VP9, AV1 depending on system support.
- Adaptive streams (HLS and DASH) through the system player.
- Subtitles and several audio tracks.

### Integration with the renderer

- Decoded video is delivered as a **GPU texture** to the renderer.
- Zero copy is the goal: frames do not pass through the CPU.
- This requires importing external textures in `wgpu`. **[Risk]**
- If it is not possible, there is a slower fallback path with a copy.

### Video feeds (TikTok style)

- Hardware decoders are **few** on mobile.
- A `VideoFeed` widget must:
  - Reuse a small number of players.
  - Preload the next video.
  - Release those that left the screen.
  - Pause when the app is hidden.
- Goal: scroll a vertical feed without cuts on a mid-range phone.

### Licenses and patents **[Risk]**

- Codecs such as H.264 and H.265 have patents.
- Using the system decoder avoids including them in Dryn.
- Including FFmpeg has license implications (LGPL or GPL depending on configuration).
- Do not add FFmpeg or GStreamer to the runtime without reviewing the license with the project owner.
  The project license policy is in `CLAUDE.md` ("Owner and license").

### API

```
Video source = url "https://example.com/clip.mp4" autoplay = true loop = true:
    on ended:
        ...
    on error e:
        show(e.message)

let v = media.video.open("assets/intro.mp4")
v.seek(5.seconds)
v.pause()
```

## 7. Camera and microphone **[Risk]**

### Capabilities

- On-screen preview.
- Take photos.
- Record video with audio.
- Choose front or back camera, resolution and flash.
- Read frames to process them (QR codes, filters).
- Select photos and videos from the gallery with the system picker.

### Platforms

| Platform | Candidate API |
|---|---|
| Android | CameraX or Camera2 (through JNI) |
| iOS | AVFoundation |
| macOS | AVFoundation |
| Windows | Media Foundation |
| Linux | PipeWire or V4L2 |

- There is no guaranteed mature cross-platform crate. **[Open]** Evaluate before depending on one.
- Each platform may need its own code in `dryn-platform`.

### API

```
Camera device = back resolution = hd:
    on frame f:
        process(f)

let photo = await camera.capture()
let saved = await files.save(photo.encode(Format.jpeg))

let picker = await media.pick(kind = [photo, video], multiple = true)
```

## 8. Permissions **[Decided]**

### Declaration

Each permission is declared in `dryn.toml` with a **reason** visible to the user:

```
[permissions.camera]
reason = "To take photos of your notes."

[permissions.microphone]
reason = { en = "To record voice notes.", es = "Para grabar notas de voz." }

[permissions.location]
reason = "i18n:location_reason"       # an i18n key
mode = "while-in-use"                 # while-in-use | always
```

- A reason can be a plain string, a **per-language map**, or an **`i18n` key**.
  See `i18n-spec.md`.
- `dryn export` translates this to:
  - `AndroidManifest.xml` (permissions).
  - `Info.plist` (usage strings, mandatory on iOS and macOS), per language in `InfoPlist.strings`.
  - Declarations of the Windows and Linux installer if applicable.
- If a permission reason is missing, `dryn check` gives an error. iOS rejects apps without it.

### Runtime request

```
match await perm.request(Permission.camera):
    granted:
        open_camera()
    denied:
        show(t"Without the camera I cannot take photos")
    blocked:
        # the user denied it forever
        show_button(t"Open settings", on click: perm.open_settings())
```

Rules:

- Ask for the permission **when it is needed**, not at startup.
- The `blocked` state takes the user to the system settings.
- A function that uses a permission not granted fails with a clear error. The app does not close.
- `perm.status(Permission.camera)` queries without bothering the user.
- A third-party package does not add permissions. The app declares the permissions.

## 9. Notifications **[Decided]**

### Local

- Schedule, show and cancel notifications.
- Actions and quick replies.
- Channels and priorities (Android).
- A tap that opens a specific screen (deep link).

```
await notify.show(title = t"Reminder", body = t"Review the note")
await notify.schedule(at = Time.now() + 1.hours, title = "...", body = "...")
```

### Remote (push) **[Open]**

- They require servers: FCM on Android and APNs on iOS.
- Dryn does **not** offer that infrastructure.
- Dryn can offer: register the device, receive the token and receive messages.
- The server and its security belong to the developer.
- This follows section 8 of `CLAUDE.md`.

## 10. System services (`sys`)

| Service | Functions |
|---|---|
| Clipboard | Read and write text, images and files |
| Share | System share sheet |
| Links | Open links, email, phone, maps |
| Deep links | Register an own scheme (`myapp://...`) |
| Files | Open and save picker, app folders |
| Network | Connection status (no network, data, Wi-Fi) |
| Battery | Level and saver mode |
| Vibration | Haptic response |
| Screen | Prevent sleep, brightness, orientation |
| Application | Version, platform, language, lifecycle |
| Background | Short and periodic tasks, with system limits |

Rules:

- Each call returns a clear result or an explained error.
- Functions that do not exist on a platform return `Unsupported`.
- `sys.platform` reports the platform for platform-specific logic.
- Background work is **very limited** on iOS and Android. Document it.

## 11. Sensors and location

- Accelerometer, gyroscope, magnetometer.
- Location: one-shot and continuous, with selectable accuracy.
- Continuous sensors stop when the app is hidden, unless a special permission exists.
- Each continuous reading is delivered as a stream (`for await`).

```
for await point in sensors.location(accuracy = balanced):
    position = point
```

## 12. Secure storage (`secure`) **[Decided]**

- It is a **thin wrapper** over the system keychain:
  - Android Keystore, iOS Keychain, macOS Keychain, Windows DPAPI or Credential Locker, Secret Service on Linux.
- It serves to store tokens and small keys.
- Dryn does **not** implement own encryption.
- Dryn does **not** guarantee device security.
- Document what each platform protects and what it does not.

```
await secure.set("token", value)
let t = await secure.get("token")     # Text?
await secure.delete("token")
```

## 13. Localization (`i18n`) **[Decided]**

Languages, translations, plurals, regional formats, right-to-left mirroring and the
"Translations" section of Studio are specified in **`i18n-spec.md`**.
This document does not repeat them.

Summary for services:

- The module is `i18n`. The crate is `dryn-i18n`.
- Plural categories follow **CLDR** (`zero`, `one`, `two`, `few`, `many`, `other`).
  Do not use language-specific names.
- Permission reasons can be a per-language map or an `i18n` key (section 8).
- Notification texts and system dialogs use the active app language.
- `sys` reports the system language list. The app picks its language as described in `i18n-spec.md`.

## 14. Accessibility of services

- The `Video`, `Audio` and `Camera` widgets expose accessible controls.
- Videos support subtitles and description.
- Notifications use clear texts for screen readers.
- Permissions explain their reason in text.

## 15. Consumption and performance

- Stop camera, microphone, sensors and video when the app is not visible.
- A debugger indicator shows which services are active.
- `dryn check` warns if the app activates a continuous service without stopping it.
- Large downloads and uploads use the system transfer service when it exists.
- Measure battery and memory in the M10 demos.

## 16. Crates **[Proposal]**

| Crate | Responsibility |
|---|---|
| `dryn-media` | Images, audio and video |
| `dryn-camera` | Camera and microphone |
| `dryn-services` | Permissions, notifications, `sys`, sensors, `secure` |
| `dryn-i18n` | Catalogs, plurals, formats, locale (see `i18n-spec.md`) |

Rules:
- Each crate separates a common interface from per-platform implementations.
- Per-platform implementations live behind a `feature`.
- `dryn-media` does not depend on the renderer, except the external texture interface.
- Every service has a simulated implementation (mock) for tests.

## 17. Required tests

- Each service has a mock and DScript tests against the mock.
- Documented manual tests on real devices for camera, video and sensors.
- Memory and battery measurement in the demos.
- Test that an app that does not use a module does not include its code (size).
- Permission tests: granted, denied and blocked.
- Test of a video feed with a hundred items without decoder leaks.

## 18. Prototypes before building **[Decided]**

1. **M-1:** play an MP3 and a WAV on desktop with low latency.
2. **M-2:** decode and show a large image, reduced, off the UI thread.
3. **M-3:** play an H.264 video on desktop as a GPU texture.
4. **M-4:** camera preview on Android.
5. **M-5:** camera permission request on Android and iOS, with reasons.
6. **M-6:** vertical video feed with preload on a mid-range phone.

Each prototype ends with a short report. If M-3 or M-6 fail, the approach is reviewed before continuing.

### Points proposed by the M1 prototypes

- **[Proposal]** Images are decoded at the size they are shown, on worker threads, into a cache with a byte budget and a way to cancel.
- **[Proposal]** The audio callback never locks and never allocates.
- **[Proposal]** Windows video: Media Foundation with DXVA, NV12 to BGRA on the GPU, a shared texture imported into `wgpu`
  (Direct3D 12) and ordered with a shared fence (`docs/reports/m1-m3-video.md`).

## 19. Open questions

- [ ] Video library on Linux (GStreamer, FFmpeg, VA-API).
- [ ] External video texture in `wgpu`: feasibility.
- [ ] Cross-platform camera crate or own code per platform.
- [ ] Push notifications: scope and support.
- [ ] Which modules go in the base template.
- [ ] Background playback and lock controls.
- [ ] SVG: library and scope.
- [ ] Support for maps, payments and in-app purchases (out of scope for now).
- [ ] Printing support.
- [ ] Bluetooth and NFC support.
