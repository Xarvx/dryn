# Dryn native extensions (plugins) (draft 0.2)

Repository path: `docs/plugins-spec.md`.

> Status: draft. Everything can change.
> **[Decided]** = decision made.
> **[Proposal]** = reviewable suggestion.
> **[Open]** = pending question.
> **[Risk]** = hard technical point. Build a prototype before building on it.

---

## 1. Goal

- Let the developer write parts of their app in **Rust**.
- Keep that path **optional**. Nobody needs it to use Dryn.
- Keep the fast path intact: DScript and blocks without compiling Rust.
- Show Rust functions as normal DScript functions and blocks.
- Give a stable API that does not depend on the Rust compiler version.

## 2. Use cases

- Heavy computation (compression, images, cryptography with audited libraries).
- Use a Rust library that does not exist in DScript.
- Access a system API that Dryn does not cover yet.
- Reuse Rust code the developer already has.
- Community packages that offer native functions.

It is not the place for:
- Drawing own widgets. Use `component` or `Canvas`. **[Open]** for the future.
- Changing the engine. That is done by contributing to the project.

## 3. Two kinds of plugin **[Decided]**

| Kind | Format | Advantages | Limits |
|---|---|---|---|
| **Native** | Dynamic library with C ABI | Fast. Full system access | One binary per platform. Does not work on iOS |
| **WASM** | WebAssembly module | One file for everything. Isolated. Works on iOS | Slower. Limited system access |

Phased plan:

- **Version 1:** **native** plugins only.
- **After 1.0:** **WASM** plugins as a portable and safe option. **[Proposal]**

Reason: iOS does not allow loading external native libraries.
WASM plugins would solve that case without compiling the whole app.
It is a later exploration. It does not block version 1.

**[Open]** WASM engine (interpreter or compiler) and its size cost.

## 4. Why a C ABI **[Decided]**

- Rust **has no stable ABI**. A plugin compiled with another version can break.
- The C ABI is stable and understood by every language.
- Dryn defines a small, versioned and documented C API.
- Plugin authors do not write that API by hand. They use an SDK with macros.

```
 User Rust
      │  (SDK macros generate the glue)
      ▼
 Dryn C ABI  ◄──────►  Dryn runtime
```

## 5. Plugin structure

```
native/my_extension/
├── Cargo.toml
├── src/lib.rs
└── dryn-plugin.toml        # metadata
```

### `dryn-plugin.toml`

```
[plugin]
name = "my_extension"
version = "0.1.0"
abi = 1                         # Dryn ABI version
kind = "native"

[capabilities]
network = false
files = false
threads = true                  # the plugin creates its own threads

[targets]
include = ["windows-x64", "linux-x64", "android-arm64", "macos-arm64"]
```

### Code with the SDK

```rust
use dryn_plugin_sdk::prelude::*;

/// Computes a fast hash of the data.
#[dryn::function]
pub fn fast_hash(data: &[u8]) -> Vec<u8> {
    // normal Rust code
    todo!()
}

/// Splits a text into words.
#[dryn::function]
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

#[dryn::function(thread_safe)]
pub fn compress(data: &[u8], level: i64) -> Result<Vec<u8>, PluginError> {
    todo!()
}

#[dryn::ref_type]
pub struct Decoder { /* private Rust fields */ }

#[dryn::methods]
impl Decoder {
    #[dryn::constructor]
    pub fn new(path: &str) -> Result<Self, PluginError> { todo!() }

    pub fn next(&mut self) -> Option<Vec<u8>> { todo!() }
}

dryn_plugin!();   // exports the function table
```

SDK rules:

- The SDK lives in the `dryn-plugin-sdk` crate.
- Macros generate the function table and the type conversions.
- `///` comments go to the documentation and to the blocks.
- The user writes no `unsafe` or `extern "C"`.
- Panics are caught. They never cross the C boundary.

## 6. Use from DScript

### Automatic binding generation

`dryn plugin bind` reads the plugin descriptor and generates the DScript file.

```
# generated: src/my_extension.ds
extern rust "my_extension":
    ## Computes a fast hash of the data.
    pub fn fast_hash(data: Bytes) -> Bytes

    pub fn words(text: Text) -> List[Text]

    pub fn compress(data: Bytes, level: Int) -> Bytes fails PluginError

    pub ref type Decoder:
        pub fn new(path: Text) -> Decoder fails PluginError
        pub fn next(mut self) -> Bytes?
```

- The user does not write these declarations by hand.
- When loading the plugin, the runtime **compares** the declaration with the descriptor.
- If they do not match, the app does not start and the error explains the difference.
- Functions appear as **blocks** with their documentation (see `tooling-spec.md`).

### Visibility

- Only what is declared `pub` in the plugin is visible from DScript.
- What is private in the plugin has no way to be called.
- This respects the rules of section 8 of `dscript-spec.md`.

### Visible texts and translation

- A plugin that shows or returns text meant for the user uses the **`i18n` API of the host**
  (`host->i18n_text`). It does not embed its own language tables.
- The plugin can ship its own catalogs with the prefix of its name (`my_extension.key`).
  The app can override them. See `i18n-spec.md`, section 9.
- Plugins never hardcode user-visible text without a key.

## 7. ABI contract **[Decided]**

### Entry point

The plugin exports a single function:

```c
DrynStatus dryn_plugin_init(const DrynHostApi* host, DrynPluginDesc* out);
```

- `host` is the function table offered by the runtime.
- `out` is the plugin descriptor: name, version, functions, types and metadata.
- Both structures have an `abi_version` field and a size (`size`).
- The runtime rejects a plugin with an `abi_version` greater than its own.
- A new ABI version only **adds** fields at the end. It never changes existing ones.

### Values

Values cross the boundary as a tagged C union:

```c
typedef struct DrynValue {
    uint8_t tag;        // INT, FLOAT, BOOL, TEXT, BYTES, LIST, MAP, OPTION, HANDLE, NONE
    union {
        int64_t   i;
        double    f;
        uint8_t   b;
        DrynSlice text;     // pointer + length, UTF-8, not zero-terminated
        DrynSlice bytes;
        DrynList* list;
        DrynMap*  map;
        DrynHandle handle;
    } v;
} DrynValue;
```

### Memory ownership

- Arguments are **borrowed**. They are valid only during the call.
- The plugin does **not** keep pointers to arguments after the call.
- To keep data, the plugin **copies** it.
- Results are created with host functions: `host->make_text`, `host->make_bytes`, and others.
- The plugin does **not** free host memory. The host does **not** free plugin memory.
- Long-lived objects (`ref type`) live in the plugin and are identified with a `DrynHandle`.
- The host counts references of the `DrynHandle`. At zero it calls the plugin's `drop`.

### Errors

- Each function returns `DrynStatus`.
- If it fails, the plugin calls `host->set_error(code, message)`.
- The error reaches DScript as a value of the type declared in `fails`.
- A Rust panic becomes the error `PluginPanic`.
- A panic does **not** take down the app.

### Threads

- By default, a function is called **only from the UI thread**.
- A function marked `thread_safe` can be called from `offload` and from any thread.
- The SDK requires the code to be `Send + Sync` if it uses `thread_safe`.
- A plugin can create its own threads if it declares `threads = true`.
- A plugin does **not** modify `state` or touch the UI. It returns values.

### Asynchrony

- An `async` plugin function receives a completion token.
- The plugin completes the token with `host->complete(token, value)` from any thread.
- DScript waits for it with `await`, like any other `async` function.
- The plugin does **not** use the Dryn executor directly. It uses `host->spawn_blocking` for long work.
- A plugin can bring its own internal executor, at its own cost.

### Callbacks

- DScript can pass a function to a plugin.
- The function is **sendable** (see `dscript-spec.md`, section 12).
- The plugin keeps it as a `DrynHandle`.
- To call it, it uses `host->call(handle, args)`. The host runs it on the right thread.
- A callback never runs inside a `shared` lock.

## 8. Capabilities and trust **[Decided]**

A native plugin is **fully trusted code**.

- It has the same permissions as the app.
- It can read process memory. There is no isolation.
- Do not try to treat it as a safe environment.

What Dryn does anyway:

- The app declares the plugins it uses in `dryn.toml`.
- The plugin declares its `capabilities`. It is **informative**, not a barrier.
- `dryn add` and `dryn plugin info` show the capabilities and warn if there is native code.
- The payload stores the hash of each plugin. The runtime verifies it on load.
- A plugin different from the declared one is not loaded.

What Dryn does not do:

- It does not isolate a native plugin from the rest of the process.
- It does not audit plugin code.
- It does not protect against a malicious plugin. That is the developer's responsibility.

WASM plugins (after 1.0) do offer real isolation.

## 9. Building and distribution **[Risk]**

### Building

- `dryn plugin build` compiles for the current machine.
- `dryn plugin build --target <target>` compiles for another target.
- Compiling for other platforms requires cross toolchains.
- For Android: it needs the NDK. It is an external tool.
- For macOS and iOS: it needs Apple tools, unless crossing with extra effort.
- Dryn **cannot** hide this cost. Document what each target requires.

**[Open]** Service or container image to build plugins for all targets.
**[Open]** How to use `cargo-zigbuild` or another cross tool without complicating installation.

### Distribution

- A community package can include **precompiled binaries** for the common targets.
- Each binary carries a hash and, if possible, a signature.
- `dryn export` takes the binary of the right target.
- If the binary of a target is missing, the command fails and explains what to do.
- A package can also include the source code. `dryn export --build-plugins` compiles it.
- Plugin dependencies must follow the license policy of `CLAUDE.md`.
  `dryn export` includes their licenses in the third-party licenses file.

### Placement in the final package

| Target | Plugin location |
|---|---|
| Android | `lib/<abi>/libmy_extension.so` inside the APK |
| Windows | Next to the executable, inside the installer |
| Linux AppImage | **[Open]** Nothing opens the image (record 0027) |
| macOS | `Contents/Frameworks/` |
| iOS | **Dynamic loading is not allowed.** Requires full compilation |

### iOS **[Risk]**

- The app must link the plugin statically.
- This forces compiling the runtime with the plugin inside.
- The advantage of the template is lost.
- Future alternative: WASM plugin.

Until then: an iOS app with native plugins uses the full compilation flow.
An iOS app without native plugins uses the normal template.

## 10. Development and tests

- `dryn plugin new <name>` creates the structure.
- `dryn plugin bind` generates the DScript file.
- `dryn plugin test` runs Rust tests and integration tests with DScript.
- `dryn plugin info` shows functions, types, capabilities and targets.
- In `dryn dev`, changing a plugin requires **restarting** the app. There is no native hot reload.
- The SDK includes a test host (`MockHost`) to test without the full runtime.

Required tests for the development agent:

- Round trip of each value type through the ABI.
- Memory tests: no leaks or double frees (Miri and memory tools).
- Panics that do not cross the boundary.
- Rejection of incompatible `abi_version`.
- Rejection of declarations that do not match the descriptor.
- Calls from several threads in `thread_safe` functions.
- An example plugin that exports to all targets in CI.

## 11. Crates

| Crate | Responsibility |
|---|---|
| `dryn-plugin-abi` | C ABI definitions (generated `dryn_plugin.h` header) |
| `dryn-plugin-sdk` | SDK for authors: macros, safe types, `MockHost` |
| `dryn-plugin-host` | Plugin loader inside the runtime |

Rules:
- `dryn-plugin-abi` does not depend on anything else in Dryn.
- The `dryn_plugin.h` header is **generated** and published with each version.
- Any language with a C ABI can create plugins. Rust is the officially supported one.

## 12. Types and conversions

| DScript | Rust (SDK) | ABI |
|---|---|---|
| `Int` | `i64` | `INT` |
| `Float` | `f64` | `FLOAT` |
| `Bool` | `bool` | `BOOL` |
| `Text` | `&str` / `String` | `TEXT` |
| `Bytes` | `&[u8]` / `Vec<u8>` | `BYTES` |
| `List[T]` | `Vec<T>` | `LIST` |
| `Map[K, V]` | `HashMap<K, V>` | `MAP` |
| `T?` | `Option<T>` | `OPTION` |
| `ref type` | struct with `#[dryn::ref_type]` | `HANDLE` |
| `type` (value) | struct with `#[dryn::value_type]` | `MAP` by fields |
| `T fails E` | `Result<T, E>` | `DrynStatus` + error |

- Integers of other widths are not exposed. Use `i64`.
- Large `List` and `Map` are copied when crossing. For large data, use `Bytes`.
- A `Bytes` can be passed without copy as a read-only view during the call.

## 13. Open questions

- [ ] WASM engine and schedule for portable plugins.
- [ ] Toolchain to build plugins for all targets.
- [ ] Native widgets from plugins (for example, a 3D viewer).
- [ ] Plugin hot reload.
- [ ] Signing and verification of community plugin binaries.
- [ ] ABI versioning and support policy for old versions.
- [ ] Official support for other languages (C, C++, Zig).
- [ ] Exact shape of the host `i18n` API for plugins.
