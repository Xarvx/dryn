# Dryn renderer, layout and UI (draft 0.2)

Repository path: `docs/render-spec.md`.

> Status: draft. Everything can change.
> **[Decided]** = decision made.
> **[Proposal]** = reviewable suggestion.
> **[Open]** = pending question.
> **[Risk]** = hard technical point. Build a prototype before building on it.
>
> Crate names are **candidates**. The development agent must compare
> version, maintenance, license and size before choosing.

---

## 1. Goal

- Draw the UI without web, HTML or CSS.
- Give the **same visual result** on every platform.
- Spend **almost nothing** when the app is idle.
- Keep 60 frames per second, or more, in normal use.
- Support complex text, text input and accessibility from the design.
- Allow a different view per platform without changing the engine.
- Support any language and writing direction from the design.

## 2. Principles

1. **Draw only when something changed.** There is no continuous draw loop.
2. **Update the minimum.** A state change touches only what is affected.
3. **Text rules.** Text and text input are the hardest part.
4. **Accessibility from the start.** It is not a final add-on.
5. **One drawing API, several backends.** GPU first, CPU as fallback.
6. **Reproducible results.** Image tests must be deterministic.

## 3. General architecture **[Decided]**

```
 DScript / blocks
        │  (reactive state)
        ▼
 ┌───────────────┐
 │    UI tree    │  widget nodes + semantics
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │     Style     │  theme + properties + states
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │    Layout     │  only subtrees marked dirty
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │  Display list │  immutable, with per-node cache
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │ Render backend│  GPU (wgpu) or CPU (fallback)
 └───────────────┘
```

### Threads

- The **UI thread** runs the VM, state, style, layout and the display list.
- The **render thread** receives the display list and sends it to the GPU.
- The display list is immutable. It is shared with `Arc`.
- This separates logic from drawing. A slow computation does not freeze an already animated scroll.

### Frame scheduling

- The app sleeps until an event arrives.
- An event can be: input, network, timer, active animation.
- An animation requests the next frame. Without animation, there are no frames.
- Frames are synchronized with the display (vsync).
- If nothing changed, nothing is sent to the GPU.
- This is the key to low consumption. Measure it in every version.

### Partial drawing (damage)

- Each node knows its rectangle.
- A change marks the affected rectangle as dirty.
- The backend redraws only those areas when the platform allows it.
- If it does not, it redraws everything using the cached list.

## 4. Render backends **[Decided]**

The common interface:

```rust
pub trait RenderBackend {
    fn resize(&mut self, size: PhysicalSize, scale: f32);
    fn render(&mut self, list: &DisplayList, damage: &[Rect]) -> Result<(), RenderError>;
    fn capture(&mut self) -> Result<Image, RenderError>;   // for tests
}
```

| Backend | Use | Candidates |
|---|---|---|
| GPU | Default | `wgpu` (Vulkan, Metal, DirectX 12, OpenGL) |
| CPU | Fallback and deterministic tests | `tiny-skia` or an own rasterizer |

- The CPU backend must exist from the start.
- Image tests use the CPU backend. So they are reproducible.
- The runtime picks the backend at startup. If the GPU fails, it falls back to the CPU.
- A debug indicator shows the active backend.

**[Open]** Vector drawing: `vello`, `lyon` or an own option?
Compare quality, maturity and mobile support.

### Drawing primitives

- Rectangles with rounded corners (by distance field in the shader).
- Borders, shadows, gradients.
- Vector paths (lines, curves, fills).
- Images with scale and crop.
- Text (glyphs from an atlas).
- Rectangular and rounded clip.
- Opacity and layers.
- Blur: optional and costly. **[Open]**

## 5. Text **[Risk]**

Text is the biggest part of the work. Plan an own crate, `dryn-text`.

### Responsibilities

- Load fonts (bundled, system and user).
- Shape text: ligatures, marks, complex scripts.
- Support bidirectional text (Arabic, Hebrew).
- Line breaking, alignment, ellipsis, line limits.
- Fallback fonts per missing character.
- Color emoji.
- Measure text for layout.
- Editing: cursor, selection, IME composition, undo.
- Draw glyphs with a GPU atlas.

### Candidates

| Function | Candidates |
|---|---|
| Text shaping and layout | `cosmic-text`, `parley`, `rustybuzz` |
| Glyph rasterization | `swash`, `fontdue`, `ab_glyph` |
| Font discovery | `fontdb`, `fontique` |

### Rules

- Include a default font with an open license. So text is the same everywhere.
- System fonts are optional. They can break visual consistency.
- The same text with the same font must produce the same glyphs on any platform.
- Cache glyphs and measurements. Avoid measuring the same thing twice.
- Use subpixels only if the platform supports them well. **[Open]**

### Text language and fallback fonts **[Decided]**

- Every text widget has a `lang` property (BCP 47 tag). It defaults to the active app language.
- `lang` is used for: shaping choices (for example CJK variants), line breaking,
  hyphenation, and the voice of screen readers (see section 10).
- The default font does not cover every script.
  Define a **fallback font chain per script** (CJK, Arabic, Devanagari, etc.).
  **[Open]** optional font packs versus system fonts.
- Line breaking must be correct for Thai and CJK scripts.
- Sorting and list order are per language (see `i18n-spec.md`).

## 6. Layout **[Decided]**

### Model

- **Flex** and **grid** layout, without CSS.
- Implementation candidate: `taffy`, behind an own interface.
- The own interface allows replacing it if needed.

### Containers

| Widget | Function |
|---|---|
| `Row` | Items in a row |
| `Column` | Items in a column |
| `Stack` | Stacked items, one over another |
| `Grid` | Grid with rows and columns |
| `Wrap` | Row that wraps to a new line |
| `Scroll` | Scrollable content |
| `Spacer` | Flexible space |

### Size properties

| Property | Values |
|---|---|
| `width`, `height` | Number, `fill`, `fit`, percentage |
| `min_width`, `max_width` (and for height) | Number |
| `padding`, `margin` | Number or per side |
| `gap` | Number |
| `align` | `start`, `center`, `end`, `stretch` |
| `justify` | `start`, `center`, `end`, `between`, `around` |
| `grow`, `shrink` | Number |

- `fill` takes the remaining space.
- `fit` adjusts to the content.

### Logical properties and right-to-left **[Decided]**

- Layout uses **logical properties**: `start` and `end`, not `left` and `right`.
  Examples: `padding_start`, `padding_end`, `margin_start`, `margin_end`, `align = start`.
- Physical properties (`left`, `right`) exist, but are marked as **non-mirrorable**.
- The writing direction comes from the active language (`ltr` or `rtl`).
- In right-to-left languages, `Row` and directional icons (arrows, back buttons)
  mirror by themselves. This can be disabled per widget (`mirror = false`).
- Scroll and gesture directions follow the writing direction.
- Text grows 30% to 40% when translated. Layout must handle it:
  avoid fixed widths for text, prefer `fit`, `min_width` and wrapping.

### Pseudo-localization and overflow detection **[Decided]**

- A **pseudo-localization** mode replaces texts with accented, lengthened versions.
  It finds clipped texts and texts that are not translated.
- Layout reports **overflow**: a text that is clipped or leaves its space.
  Studio shows it with a screenshot (see `tooling-spec.md`).
- A switch forces right-to-left in the preview to test mirroring.

### Units

- The base unit is the **logical pixel** (dp). It does not depend on density.
- The engine applies the screen scale factor.
- Text sizes scale with the system accessibility preference.

### Adapting to screens

- Safe areas: notches, system bars, rounded corners.
- On-screen keyboard: the engine moves or clips the view.
- Rotation and window resize.
- Size classes: `compact`, `medium`, `expanded`.
- Example:

```
view:
    if size_class == compact:
        Column:
            ...
    else:
        Row:
            ...
```

- For large differences, use `view on <platform>:` (see `dscript-spec.md`).

### Layout performance

- A change recalculates only the affected subtree.
- Long lists use **virtualization**: only the visible items exist.
- A list of 100,000 items must scroll at 60 fps. **[Proposal]** as a goal.

## 7. Style and themes **[Proposal]**

There is no CSS. Style is declared with properties and themes.

### Direct properties

```
Button t"Save":
    color = theme.primary
    radius = 8
    padding = 12
```

### Themes

```
pub theme Dark:
    primary = Color("#6C8CFF")
    surface = Color("#1B1B1F")
    text = Color("#EDEDF2")
    radius = 8
    font = "Inter"
```

- A theme is a set of named values (tokens).
- The theme applies to the whole app or to a subtree.
- Changing the theme updates what uses it.
- Supports light and dark mode, and following the system.

### Visual states

```
Button t"Send":
    color = theme.primary
    when hover:
        color = theme.primary_hover
    when pressed:
        color = theme.primary_pressed
    when disabled:
        opacity = 0.5
```

- States: `hover`, `pressed`, `focused`, `disabled`, `selected`.
- Visual state changes do not go through the VM on every frame.

### Reusable styles

```
style Danger:
    color = theme.error
    radius = 4

Button t"Delete":
    style = Danger
```

**[Open]** Final syntax of `theme`, `style` and `when`.

## 8. Animation **[Decided]**

Animations must not run the VM on every frame.

```
Box:
    opacity = animate(visible, duration = 200.ms, curve = ease_out)
    x = spring(offset, stiffness = 300, damping = 25)
```

- `animate` and `spring` create an **animation descriptor**.
- The engine interpolates the value natively, without the VM.
- The VM only changes the target value.
- Supports curves, springs, sequences and enter and exit transitions.
- Supports animations shared between screens. **[Open]**
- Animations pause if the app is not visible.
- Respects the system "reduce motion" preference.

Suggested crate: `dryn-anim`.

## 9. Input **[Risk]**

### Devices

- Pointer: mouse, pen, touch, with several points.
- Physical keyboard and on-screen keyboard.
- Clipboard, drag and drop.
- Mouse wheel and trackpad gestures.

### Gestures

- Tap, double tap, long press.
- Drag, swipe, pinch, rotate.
- Scrolling with inertia.
- Gesture recognizers with conflict rules (for example, scroll versus drag).

### Focus and keyboard

- A clear focus order.
- Navigate with `Tab`, arrows and shortcuts.
- Keyboard shortcuts per platform (`Ctrl` or `Cmd`).
- Visible focus ring.

### Scroll physics

- By default, each platform uses its own physics (bounce on iOS, edge glow on Android).
- A single physics can be forced for total consistency.

**[Open]** Per-platform physics or a single default.

### Text input with IME **[Risk]**

- Text composition (Chinese, Japanese, Korean, and others).
- On-screen keyboard on Android and iOS.
- Cursor, selection, double tap to select, magnifier on mobile.
- Autocorrect, suggestions and password (hide text).
- Undo and redo.
- Context menu (copy, paste).

**Before deciding the window library:**
- Test IME and on-screen keyboard support on desktop and mobile.
- Candidate: `winit`.
- If mobile support is not enough, write an own layer per platform.

## 10. Accessibility **[Decided]**

- Every widget has a semantic **role** and **label**.
- The semantic tree is built together with the UI tree.
- Bridge: `AccessKit` (record 0017).
- Target readers:

| Platform | Reader |
|---|---|
| Windows | Narrator, NVDA |
| macOS, iOS | VoiceOver |
| Android | TalkBack |
| Linux | Orca |

- Every engine widget must declare its semantics. A widget without semantics is not accepted.
- Supports system text size, high contrast and reduce motion.
- Custom widgets (`Canvas`) must allow declaring semantics by hand.
- A test compares the expected semantic tree.
- **Text language:** every text can carry `lang`. The semantic tree exposes it so
  screen readers use the right voice. Without `lang`, the active app language is used.

## 11. Engine widgets **[Proposal]**

### Phase 1 (core)

`Text`, `Image`, `Icon`, `Button`, `TextField`, `TextArea`, `Checkbox`, `Switch`,
`Slider`, `Radio`, `Row`, `Column`, `Stack`, `Scroll`, `Spacer`, `Box`.

### Phase 2

`List` (virtualized), `Grid` (virtualized), `Tabs`, `Dialog`, `Menu`, `Tooltip`,
`Dropdown`, `Progress`, `Spinner`, `Navigation` (screen stack).

### Phase 3

`Canvas` (free drawing), `Video`, `Audio`, `Camera`, `Map`, `Chart`.

### Rules

- Engine widgets are built with the same primitives the user uses.
- The user can create their own widgets with `component`.
- The user can draw by hand with `Canvas`.

### `Canvas`

```
Canvas width = 200 height = 100:
    on draw c:
        c.fill_rect(0, 0, 200, 100, Color.blue)
        c.draw_text("Hello", 10, 50)
```

- `Canvas` uses the same display list as the rest.
- User drawing runs only when something changes.

## 12. System integration

- Windows: size, position, full screen, several windows on desktop.
- Native system menus on desktop (macOS, Windows, Linux).
- System tray and notifications.
- Native dialogs: open file, save, choose color.
- Clipboard, drag and drop.
- System dark mode and accent color.
- Mobile lifecycle: pause, resume, low memory.

File dialogs and system menus use **native components**.
The rest of the UI uses the own renderer.

## 13. Performance goals **[Proposal]**

These figures are initial goals. Measure them and adjust with real data.

| Metric | Goal |
|---|---|
| CPU with an idle app | ~0 % |
| Memory of an empty app on desktop | Less than 150 MB with the GPU, 40 MB with the CPU (record 0018) |
| Cold start of a simple app | Less than 300 ms |
| Frame time in normal use | Less than 8 ms (for 120 Hz) |
| Virtualized list of 100,000 items | Stable 60 fps |
| Runtime size on desktop | Less than 15 MB |

- Every version measures these metrics in CI.
- A notable regression blocks integration.

## 14. Crates **[Proposal]**

| Crate | Responsibility |
|---|---|
| `dryn-render` | Display list, GPU and CPU backends, atlas, images |
| `dryn-text` | Fonts, text shaping, editing, IME |
| `dryn-layout` | Layout interface over `taffy` |
| `dryn-anim` | Interpolation, springs, curves |
| `dryn-ui` | Widgets, state, style, focus, gestures, semantics |
| `dryn-platform` | Windows, events, IME, accessibility bridges |

Dependency rules:
- `dryn-render` does not know widgets.
- `dryn-layout` does not know drawing.
- `dryn-ui` does not know a concrete platform.
- All platform-specific code lives in `dryn-platform`.

## 15. Required tests

- **Reference images:** the CPU backend renders scenes and they are compared with stored images.
- **Layout:** known-case tests and property tests, including right-to-left mirroring.
- **Text:** cases of complex scripts, bidirectional text and emoji.
- **Input:** simulation of events, gestures and IME composition.
- **Accessibility:** semantic tree comparison, including `lang`.
- **Performance:** `criterion` tests and frame-time measurement.
- **Idle:** test that an idle app generates no frames.
- **Pseudo-localization:** detects clipped text.
- **Fuzzing:** damaged text input and image files.

## 16. Prototypes before building **[Decided]**

The development agent must make these small prototypes, in this order:

1. **P1:** desktop window with rounded rectangles and text, with GPU and with CPU.
2. **P2:** text field with cursor, selection and IME composition.
3. **P3:** the same scene on Android, with on-screen keyboard.
4. **P4:** semantic tree read by a screen reader.
5. **P5:** virtualized list of 100,000 items at 60 fps.
6. **P6:** measure idle CPU and base memory.

Each prototype ends with a short report: what worked, what failed and what is recommended.
If a prototype fails, the decision is reviewed before continuing.

### Points fixed by the M1 prototypes

- **[Decided]** (record 0017) Libraries: `winit`, `wgpu`, `tiny-skia` with `softbuffer`, `cosmic-text`, `taffy`, `accesskit`; bundled font Noto Sans.
- **[Decided]** (record 0009) The default adapter is the low-power GPU; a project setting asks for high performance.
- **[Decided]** (record 0018) Apps draw with the GPU by default; a project setting asks for the CPU. **[Open]** its name.
- **[Decided]** (record 0009) On Windows the default `wgpu` backend is Direct3D 12.
- **[Decided]** (record 0009) Virtual lists may cost about 12 bytes of memory per row.
- **[Decided]** (record 0008) The default font may use the SIL OFL 1.1.
- **[Proposal]** Virtual lists anchor the first visible row when the measured heights above it change.
- **[Proposal]** Left and Right move the caret in visual order in bidirectional text.
- **[Proposal]** The text field highlights the segment the IME is converting.

## 17. Open questions

- [ ] Free vector curves. Simple shapes use our own shaders (record 0017).
- [x] Text library: `cosmic-text` (record 0017).
- [x] Window library: `winit` (record 0017).
- [ ] Mobile IME support.
- [ ] Scroll physics per platform or single.
- [ ] Blur and costly effects.
- [ ] Final syntax of themes, styles and states.
- [ ] Subpixel text rendering.
- [ ] Animations shared between screens.
- [ ] Video, camera and audio support: library per platform.
- [ ] Support for several windows and several screens.
- [ ] No-GPU mode: acceptable quality and performance.
- [ ] Fallback fonts per script: optional packs or system fonts.
