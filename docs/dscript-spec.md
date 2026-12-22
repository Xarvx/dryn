# DScript: specification (draft 0.4)

Repository path: `docs/dscript-spec.md`.

> Status: draft. Everything can change.
> **[Decided]** = decision made.
> **[Open]** = pending question.
>
> Changes in version 0.4:
> - Added translatable text and the `i18n` module (section 14).
> - Added the `W-i18n-hardcoded` diagnostic and the "Translated text" block.
> - All examples use English identifiers and texts.
>
> Changes in version 0.3:
> - Defined the thread model and `shared` (section 12).
> - Clarified that `spawn` is a cooperative task, not a thread.
>
> Changes in version 0.2:
> - Blocks open with `:`.
> - Added real visibility: private by default, `pub` to expose.

---

## 1. Philosophy

- Reads like plain text. Write little.
- Indentation defines blocks.
- Every block opens with `:` at the end of the line.
- Do not use `;`. Do not use `{}` for blocks.
- Use clear words instead of strange symbols.
- Types are inferred. Write them only when they help.
- The UI is part of the language.
- There is no garbage collector. Memory is released at predictable points.
- Private is private. The compiler enforces it.
- Every construct has an equivalent visual block.

## 2. Lexical rules

- Indentation: 4 spaces. Tabs are an error.
- End of line ends the statement.
- A line ending in `:` opens a block.
- The block is the set of more-indented lines that follow.
- A short block can go on the same line: `if done: exit()`.
- To continue a line, end it with `,`, `+`, `and`, `or` or an open parenthesis.
- Line comment: `# text`.
- Documentation comment: `## text`. It appears in the editor help.
- Text: `"hello"`. Interpolation: `"Hello {name}"`.
- Multiline text: `"""..."""`.
- Translatable text: `t"..."` and `t("key")` (see section 14).
- Names: `snake_case` for values and functions. `PascalCase` for types and components.
- A leading underscore (`_x`) does **not** give privacy. It only silences the "unused" warning.
- Keywords are in English. Editor and compiler messages use the Dryn translation system
  (see `i18n-spec.md`).

**[Open]** Spanish keywords as an optional alias.

### Precise rules **[Decided]** (record 0007)

1. Indentation is exactly 4 spaces per level. A tab in code is an error. Any other width is an error.
2. A line ending in `:` (ignoring a trailing comment) opens a block. The next logical line is exactly one level deeper.
   A line that does not open a block cannot be followed by a deeper line.
3. Newlines inside `()`, `[]` and `{}` never end a statement. Outside brackets, a line ending in `,`, `+`, `and`
   or `or` continues on the next line. `-`, `*` and `/` do not continue a line.
4. Blank lines and comment-only lines never affect layout.
5. `{expr}` inside text may contain nested text (up to 64 levels). A literal brace is written `\{`.
6. Triple-quoted text keeps its content, tabs and newlines unchanged.
7. Identifiers follow Unicode UAX #31 (plus `_`) and are compared after NFC normalization.
8. CRLF equals LF. A lone `\r` is an error. A leading byte order mark is skipped.

## 3. Variables and constants

```
let name = "Ann"          # does not change
var count = 0             # changes
const MAX = 100           # compile-time constant

count += 1
let age: Int = 30         # optional explicit type
```

- `let` is immutable. It is the default.
- `var` is mutable.
- `const` is evaluated at compile time.
- In `name: Type`, the `:` marks a type. It does not open a block.

## 4. Basic types

| Type | Example | Note |
|---|---|---|
| `Int` | `42` | 64-bit signed |
| `Float` | `3.14` | 64-bit |
| `Bool` | `true`, `false` | |
| `Text` | `"hello"` | UTF-8 |
| `List[T]` | `[1, 2, 3]` | |
| `Map[K, V]` | `{"a": 1}` | Only use of `{}` for data |
| `T?` | `Text?` | Value or `none` |
| `Bytes` | `b"..."` | Binary data |
| `Time`, `Duration` | `5.seconds` | |

- There is no hidden `null`. `none` only exists in `T?` types.
- There is no implicit conversion between `Int` and `Float`.

## 5. Control flow

```
if age >= 18:
    show("adult")
elif age >= 13:
    show("teen")
else:
    show("child")

for item in items:
    show(item)

for i in 0..10:          # 0 to 9
    show(i)

while count < MAX:
    count += 1

match value:
    0:
        show("zero")
    1..9:
        show("few")
    _:
        show("many")
```

- `if let` unwraps an optional value:

```
if let p = path:
    show(p)
else:
    show("no path")
```

- `break` and `continue` work as in Python.
- Every `match` branch ends in `:`.
- `match` must cover all cases. The compiler checks it.

- `not x` negates a `Bool`. It binds looser than comparisons and tighter than `and`. **[Decided]** (record 0011)
- A `choice` case with data is matched with `name(a, b):`. **[Decided]** (record 0011)
- `items.len()` gives the number of elements of a list, as an `Int`. **[Decided]** (record 0012)
- A `Map` reads `m[key]` as `V?`, and has `m[key] = value`, `m.remove(key)`, `m.len()` and `for key in m:` (keys in the order added). Keys are `Int`, `Text`, `Bool` or an `enum`; values cannot be optional. **[Decided]** (record 0015)
- A `type` with exactly one field may be built without naming it: `FileError("missing")`. **[Decided]** (record 0013)
- `print(value)` writes one line to the console. **[Decided]** (record 0011)
- Escapes in text: `\n`, `\t`, `\r`, `\"`, `\\`, `\{`, `\}`. **[Decided]** (record 0011)

## 6. Functions

```
fn add(a: Int, b: Int) -> Int:
    return a + b

fn greet(name: Text, loud = false):
    ...

let r = add(1, 2)
greet("Ann", loud = true)
```

- Parameters carry a type. The return type is inferred when evident.
- `->` marks the return type.
- Parameters with a default value are optional.
- Named arguments use `=`.
- A short function fits on one line: `fn double(x: Int) -> Int: return x * 2`.
- An anonymous function uses `fn(...)`: `items.map(fn(x): x * 2)`.

## 7. Own types

### `type`: value

```
type Point:
    pub x: Float
    pub y: Float

    pub fn distance(self) -> Float:
        return (x * x + y * y).sqrt()

let p = Point(x = 1.0, y = 2.0)
```

- `type` is a **value**. It behaves like a number.
- Assigning a `type` makes a logical copy.
- The real copy happens only on modification (copy-on-write).
- It has no identity. Two equal points are equal.

### `ref type`: object with identity

```
ref type Connection:
    pub url: Text
    opened = false           # private

    pub fn open(mut self):
        opened = true

    drop:
        close()              # runs on release
```

- `ref type` is an **object** shared by reference.
- It has identity. Two references can point to the same object.
- `drop:` is the destructor. It is optional.

### `enum` and `choice`

```
enum State:
    loading
    ready
    error

choice Result:           # enum with data
    ok(Text)
    failure(Int, Text)
```

### Rules for `self`

- `self` is read-only.
- `mut self` allows modification.
- Inside the type, fields are used without writing `self.`.

## 8. Visibility: public and private **[Decided]**

DScript separates public from private.
The compiler enforces the separation. It is not a convention.

### Levels

| Level | Keyword | Who sees it |
|---|---|---|
| Private | (none) | Only the code that declares it |
| Package | `pub(pkg)` | The whole package, nothing outside |
| Public | `pub` | Any package |

- **Private is the default.**
- To expose something, write `pub`.

### What "private" means

- In a file, a private item is seen only inside that file.
- In a `type`, `ref type` or `component`, a private member is seen only inside that type.
- A sibling file does **not** see the private items of another file.

### Where it applies

- Functions, methods and named anonymous functions.
- Fields of `type` and `ref type`.
- `const`, `type`, `ref type`, `enum`, `choice` and `component`.
- `state` and `prop` of a component.
- Functions declared in `extern rust`.

### Example

```
# file: account.ds

pub type Balance:
    pub currency: Text
    amount: Int                # private: nobody outside Balance touches it

    pub fn show(self) -> Text:
        return "{format_amount(amount)} {currency}"

fn format_amount(n: Int) -> Text:  # private to the file
    return "{n / 100}.{n % 100}"

pub(pkg) fn audit(b: Balance):     # visible across the package
    ...
```

```
# file: other.ds

import account

let b = account.Balance(currency = "MXN")   # ERROR: missing private field `amount`
account.format_amount(5)                    # ERROR: `format_amount` is private
```

### Compiler rules

- An access to something private is a **compile error**.
- The message names the item, its location and how to expose it.
- A type with private fields can only be built through a public function.
- A `pub` function cannot expose a private type in its signature.
- `from x import y` only imports `pub` names.
- An internal module of the standard library is not importable by the user.
- There is no reflection that skips visibility.
- A component only exposes as `prop` what it declares as `pub prop`.

### What it guarantees and what it does not

Visibility protects the **structure of the code**.
It prevents accidental use and forces respect for APIs.

It is also checked when loading bytecode:
- The VM verifier rejects accesses to private members across modules.
- So a foreign package cannot skip the rule with manipulated bytecode.

It is not full security:
- Someone with access to the payload can read or change the bytecode of their own copy.
- Privacy does not hide secrets. Do not store keys inside the app.
- This follows section 8 of `CLAUDE.md`: Dryn does not promise secure data.

### Blocks

- Every definition block shows a selector: private, package or public.
- A private item shows with a closed padlock.
- A block cannot use a private item of another file. The slot rejects it.

**[Open]** Is `protected` needed for inheritance? DScript has no inheritance in v1.
**[Open]** Should `pub(pkg)` be called `pub(package)` or `internal`?

## 9. Memory without a garbage collector **[Decided]**

DScript uses **deterministic release by scope and reference counting**.
There is no collector that pauses the program.

### Rules

1. Simple values (`Int`, `Float`, `Bool`) live on the stack.
2. `Text`, `List`, `Map` and `type` use **copy-on-write**.
   - Copying is cheap.
   - Modifying copies only if there is another owner.
3. `ref type` uses **reference counting**.
   - When the count reaches zero, `drop` is called and it is freed.
   - Release happens at an exact, visible point.
4. A local value is released when leaving its block.
5. There is no manual release. There is no `free`.

### Cycles

Cycles with reference counting cause leaks.
DScript prevents them with language tools:

```
ref type Node:
    pub children: List[Node]
    pub parent: weak Node?       # weak reference
```

- `weak T` does not keep the object alive.
- Reading a `weak` returns `T?`. It is `none` if the object died.
- The compiler analyzes the type graph.
- If it detects a possible cycle between `ref type`, it emits an **error** with the fix.
- A real cycle the compiler did not see is reported in debug mode.

### Threads

- A `ref type` does not cross threads.
- To share between threads, use `shared type`. See section 12.
- Counting is **non-atomic** inside a thread. It is fast.
- Counting is **atomic** only on `shared` objects and on data that crosses threads.

- `dryn run` warns about objects that were never freed (`W0001`). **[Decided]** (record 0014)

**[Open]** Exact rules of the cycle analysis.

## 10. Errors

Errors are values. There are no hidden exceptions.

```
fn read(path: Text) -> Text fails FileError:
    ...

# propagate the error
let content = try read("a.txt")

# handle the error
try:
    let c = read("a.txt")
    show(c)
catch e:
    show("failed: {e.message}")

# default value
let c = read("a.txt") or ""
```

- `fails Type` declares the possible error.
- `try expr` propagates the error to the caller.
- `try:` with `catch e:` handles the error in place.
- `expr or value` gives a default value.
- An unhandled error shows in the debug window.
- `fail FileError("missing")` raises an error.

## 11. Asynchrony

```
async fn download(url: Text) -> Text fails NetError:
    let r = await http.get(url)
    return r.body

fn on_press():
    spawn:
        let t = await download("https://example.com")
        text = t
```

- `async fn` declares an asynchronous function.
- `await` waits without blocking the UI.
- `spawn:` launches a **cooperative task**. It does not create a thread.
- A task runs on the UI thread. It yields control at every `await`.
- `spawn call()` is the short form for a single call.
- `spawn` returns a `Task[T]`. You can wait for it with `await` or cancel it with `.cancel()`.
- Tasks are cancelled if their component is destroyed.
- **[Decided]** (record 0021) A task starts when the event that launched it ends. It gets a copy of the variables around it, and handles its errors inside.
- **[Decided]** (record 0021) `files.pick_open()`, `files.pick_save()`, `files.read_text(path)` and `files.write_text(path, text)` need `await`. The last two fail with `files.FileError`, which has a `message`.
- For heavy CPU work, use `offload` (section 12).

## 12. Concurrency: threads and `shared` **[Decided]**

### Principles

1. **UI code runs on a single thread.** `state`, `view` and events live there.
2. **Heavy work goes to other threads with `offload`.**
3. **Threads do not share memory by default.** Data is sent, not references.
4. **Sharing memory is explicit.** It is done with `shared type`.
5. **Data races are impossible.** The compiler rejects them.
6. **The basic user almost never sees this.** `await` and `spawn` are enough.

### The three levels of concurrency

| Need | Tool | Creates a thread? |
|---|---|---|
| Wait for network, files, timers | `async` / `await` / `spawn` | No |
| Heavy computation without freezing the UI | `offload` | Yes (from a pool) |
| State shared between threads | `shared type` | Not applicable |

A basic user uses only the first row.
Most apps need nothing more.

### `offload`: heavy work on another thread

```
async fn filter_all(images: List[Bytes]):
    let result = await offload:
        var output = []
        for img in images:
            output.push(apply_filter(img))
        return output
    photos = result
```

- `await offload:` runs the block on a thread from a pool.
- The UI stays fluid while the block runs.
- When done, execution **returns by itself to the UI thread**.
- Nothing needs to be marked to return. `photos = result` is safe.
- A function form also exists: `await offload(fn(): compute(data))`.
- The value of `return` is the result of `await`.
- The block is **synchronous**. It cannot use `await`. **[Decided for v1]**
- If the block fails, `await` raises `TaskError`. Handle it with `try`.
- Pool size depends on cores. On mobile it is smaller.
- It can be cancelled: the block checks `task.cancelled()` between steps.

### What goes in and out of an `offload`

Data is **sent**. It is not shared.

- A `let` used inside the block is **captured by logical copy**.
  - The copy is cheap thanks to copy-on-write.
- A `var` used inside the block is an **error**.
  - Copy the value to a `let` before the block.
- The value of `return` is **moved** back to the UI thread.
- A `state` cannot be used inside the block. It is an **error**.
  - The message says: "return the value and assign it outside the block".
- A widget or a `view` cannot be used inside the block.

### Sendable types (`Sendable`)

Only **sendable** values cross between threads.
The compiler computes this by itself. The user writes nothing.

**Sendable:**
- `Int`, `Float`, `Bool`, `Text`, `Bytes`, `Time`, `Duration`.
- `List`, `Map` and `T?` whose elements are sendable.
- A `type`, `enum` or `choice` whose fields are sendable.
- A `shared type`.
- Channel ends.
- A `Task`.

**Not sendable:**
- A `ref type`.
- A `weak` of a `ref type`.
- A `state`, a widget or a component.
- An anonymous function that captures something not sendable.
- A system resource, unless declared `shared`.

If you try to send something not sendable, the compiler gives an error with the reason and the fix.

### Channels: send messages between threads and tasks

```
let (tx, rx) = channel[Int]()

spawn:
    for await n in rx:
        progress = n

let r = await offload:
    var out = []
    for i in 0..100:
        out.push(work(i))
        tx.send(i)
    return out
tx.close()
```

- `channel[T]()` returns a pair `(tx, rx)`.
- `tx.send(v)` sends a value. It does not block. It moves the value.
- `await rx.recv()` receives a value. It returns `T?`. `none` if the channel closed.
- `for await v in rx:` receives until the channel closes.
- The channel closes with `tx.close()` or when all `tx` are released.
- `channel[T](capacity)` creates a bounded channel. If full, `send` fails with `Full`.
- `tx` can be copied for several senders. `rx` is unique.

This is the recommended pattern to **show progress**.

### `shared type`: safe shared memory

Use `shared type` when several threads must read and write the same object.

```
shared type Cache:
    data: Map[Text, Text] = {}

    pub fn read(self, key: Text) -> Text?:
        return data[key]

    pub fn store(mut self, key: Text, value: Text):
        data[key] = value

let cache = Cache()

let r = await offload:
    cache.store("a", "1")
    return cache.read("a")
```

- `shared type` is a `ref type` with **atomic counting** and an **automatic lock**.
- The user does not write locks. The language adds them.
- A method with `self` takes a **read** lock. Several readers at once.
- A method with `mut self` takes a **write** lock. One at a time.
- The lock is taken on entering the method and released on leaving.
- A `shared type` is sendable. A reference is sent, not a copy.
- Fields must be sendable.
- A field cannot return an internal reference to the outside.

### Safety rules of `shared`

1. **A `shared` method cannot use `await`.**
   - Holding a lock during a wait causes blocks.
   - The compiler forbids it.
2. **A `shared` method cannot call methods of another `shared type`.**
   - This avoids deadlocks from lock ordering.
   - Calling other methods of the same object is valid.
3. **A `shared` method cannot receive anonymous functions.**
   - A foreign function could take other locks.
4. **Locks are released even if there is an error.**
5. **Visibility holds.** Private fields stay private.

If you need something more complex, use channels.

### The UI and threads

- Every `state` is modified **only** from the UI thread.
- A `spawn` task runs on that thread, so it can modify `state`.
- An `offload` block cannot modify `state`.
- An event (`on click:`) runs on the UI thread.
- A `shared type` is not reactive. To reflect it in the view, copy the value to a `state`.

### Guarantees

- No data races. The compiler and the VM verifier check it.
- No deadlocks from lock order in code without nested calls between `shared` types.
- No collection pauses. Each thread frees its memory by counting.
- An error in a thread does not take down the app. It arrives as `TaskError` to whoever waits.

### Limits

- An infinite loop inside `offload` cannot be stopped by force.
  - Cancellation is cooperative.
- Unbounded channels can grow without control. Use capacity if the sender is fast.
- A very short `offload` costs more than it saves. Use it for jobs longer than ~16 ms.

**[Open]** Allow `await` inside `offload` in a future version?
**[Open]** Allow nested calls between `shared` types with a declared order?
**[Open]** Is a simple `atomic[Int]` type needed for counters?
**[Open]** Task priority and background threads on mobile.

## 13. Components, state and UI

### Component

```
pub component Counter:
    state count = 0

    view:
        Column gap = 8:
            Text t("counter_label", n = count)
            Button t"Add":
                on click:
                    count += 1
```

- `component` groups state, logic and view.
- `state` declares a reactive value. It is private by default.
- Changing a `state` updates only what uses it.
- `view:` describes the UI.
- A widget with children or events ends in `:`.
- A widget without children has no `:`. Example: `Text "hello"`.
- Properties use `name = value`.
- `on event:` defines a handler.
- A component is used like a widget: `Counter`.

### Text fields **[Decided]** (record 0020)

```
TextField value = name label = "Name" placeholder = "Your name":
    on change new: name = new
```

- `value` is the text it shows. Each edit runs `on change` with the new text.
- `label` is its name for screen readers. It does not show. Without it, the compiler gives the warning `W0002`.
- `placeholder` is the hint it shows while it is empty. It does not replace `label`.
- `TextArea` is the same with several lines. `fill = true` takes the space that is left.

### Properties and derived data

```
pub component Card:
    pub prop title: Text
    pub prop color = Color.blue

    let short = title.take(20)        # derived, private

    view:
        Box color = color:
            Text short
```

- `prop` receives data from the parent. It must be `pub` to be used from outside.
- `let` inside a component is a derived value.
- `watch count:` runs a block when `count` changes.

### Events of a component **[Decided]** (record 0019)

```
pub component Tally:
    pub prop title: Text
    pub event removed

    view:
        Button "Remove {title}":
            on click: emit removed

# whoever uses it, in its own view
Tally title = "Apples":
    on removed: count -= 1
```

- `event` declares something the component can tell whoever uses it. It must be `pub` to be heard from outside.
- `emit` sends it. The answer runs right there; then the component continues.
- An event nobody listens to is ignored.
- A view cannot emit. Emit from a handler or a function.
- **[Open]** How an event carries a value.

### Control in the view

```
view:
    if loading:
        Spinner
    else:
        for note in notes:
            Text note.title
```

### Precise rules of the UI **[Decided]** (record 0022)

What the example of the notepad and the sections above leave unsaid:

- Without a component in `entry`, the app is the only `pub component` of the file. Two are an error (`E0405`).
- `entry = "main"`, without a component, is still valid for a console program.
- The app cannot have a `prop` (`E0409`): nobody would give it a value.
- A component cannot change its `prop`.
- A component keeps its state while it is shown in the same place. In a `for`, the place is its position: removing the first element moves the states. A way to give each one a key is **[Open]**.
- If `name` has several languages, the title uses `default` of `[i18n]`.
- `TextField value = text:` always shows `value`. Each edit runs `on change new:`, and the text only stays if the app keeps it, as in the Notepad example of the specification. `value` is required.
- `on change:` may leave out the name of the new value.
- In a `TextField`, pasted line breaks become spaces, Tab selects the whole text, and Enter does nothing yet.
- In a `TextArea`, Enter starts a line. Tab moves to the next widget instead of writing a tab, so the keyboard can always leave.
- `fill = true` takes the space left along the parent and all of it across. It exists in `TextArea` and in the widgets that hold others. Without it or a `height`, a `TextArea` shows four rows.
- `Color("#2563EB")` is a color: `#` and six digits, written in the program (`E0232` otherwise). Only `Box` has `color` and `radius` for now. `Color.blue`, which the specification uses, waits for a list of names and their values.
- `Box` places its children like a `Column`.
- `Stack` places all its children with `align` (across) and `justify` (from top to bottom). The last one is on top, and a color hides what is behind from the pointer.
- `Scroll` moves only up and down. It is as tall as its content, up to the space it has. If it is at its end, the wheel moves the `Scroll` around it.
- Each step of the wheel moves 60 logical pixels.
- The text cursor does not blink, so an idle app draws nothing.
- Left and Right follow the order of the text, not the visual one, in bidirectional text (`docs/render-spec.md` has the visual order as a proposal).
- The label of a button never breaks inside a word: next to it, a long text gives way.
- A view has one widget at the top (`E0404`).
- A view cannot change the state, not even through a function (`E0406`).
- A component does not write `self`: it uses its states and functions by name.
- A run-time error closes the app and prints the error.

### Platform variants

```
view:
    Column:
        Text "Hello"

view on android, ios:
    Column:
        Text "Hello mobile"

view on windows, linux, macos:
    Row:
        Text "Hello desktop"
```

- `view:` without `on` is the default view.
- `view on <platforms>:` replaces the view on those platforms.
- There are up to 5 variants: `android`, `ios`, `windows`, `linux`, `macos`.
- The groups `mobile` and `desktop` also exist.
- Logic does not change. Only the view changes.

## 14. Translatable text **[Decided]**

Full design in `i18n-spec.md`. Summary of the language side:

```
Text t("greeting", name = user.name)
Text t"Save"                                  # translatable literal
Text t.plural("notes_count", n = total)
Text t.select("invite", who = gender)         # select by value (proposal)
Text t("title", lang = "ar")                  # force a language
```

- `t("key", ...)`: explicit key. The compiler checks that it exists in the source catalog.
- `t"Text"`: translatable literal. The key is derived from the text, for example `save_3f2a`.
  `dryn i18n extract` adds it to the source file.
- A normal literal (`Text "Save"`) is **not** translated.
  If the project has more than one language, the compiler emits the warning
  `W-i18n-hardcoded` for each visible untranslated text.
- Dynamic keys (`t(variable)`) are allowed, but `extract` does not see them.
  `check` emits a warning. **[Open]** syntax to declare key families.
- Placeholders are type-checked at compile time.
- `t.select` is a **[Proposal]**.
- The `i18n` module provides `i18n.locale` (active language, reactive),
  `i18n.set_locale("es")`, `i18n.available` and formatters for numbers,
  currencies, dates, times, relative time, lists and units.
- In blocks: a "Translated text" block with a key picker and preview.
  The literal text block has a "translatable" switch.

## 15. Modules and packages

```
import ui
import files
import net.http as http
from my_app.utils import format_name
```

- A file is a module.
- A folder with `dryn.toml` is a package. **[Open]**
- `import` does not run code with side effects.
- Only `pub` items are imported (or `pub(pkg)` inside the package).

## 16. Interoperability with Rust

```
extern rust "my_extension":
    pub fn fast_hash(data: Bytes) -> Bytes
```

- `extern rust` declares functions implemented in a Rust extension.
- The extension is optional and compiles as a plugin.
- Rust can only call `pub` items of DScript.
- Types convert by fixed rules.

Details of the ABI, the SDK and distribution are in `plugins-spec.md`.

## 17. Initial standard library

| Module | Content |
|---|---|
| `ui` | Widgets, colors, theme, animations |
| `files` | Read, write, file dialogs |
| `net.http` | HTTP and HTTPS requests |
| `net.ws` | WebSocket |
| `json` | Read and write JSON |
| `time` | Dates, durations, timers |
| `store` | Simple local database |
| `os` | Platform, paths, clipboard, notifications |
| `math`, `text`, `list` | Utilities |
| `media.image`, `media.audio`, `media.video`, `media.camera` | Multimedia (see `services-spec.md`) |
| `perm`, `notify`, `sys`, `sensors`, `secure` | System services (see `services-spec.md`) |
| `i18n` | Languages, translation and regional formats (see `i18n-spec.md`) |

There is no own cryptography module. Use an extension or an external service.

## 18. Blocks ↔ DScript

Every block corresponds to an AST node.
A block program and its DScript generate the same AST.

| DScript | Block |
|---|---|
| `let` / `var` | Variable block |
| `if` / `elif` / `else` | C-shaped block with branches |
| `for` / `while` | Loop block |
| `fn` | Definition block with visibility selector |
| `Text "..."` | Widget block with slots |
| `t("key")` / `t"..."` | "Translated text" block with key picker and preview |
| `on click:` | Event block |
| `emit removed` | Block that sends an event |
| `state` | State block |
| `try:` / `catch e:` | Error handling block |

Rules:

- The editor can show a file as code, blocks or both.
- The AST keeps comments and order. Converting loses nothing.
- A block cannot express something DScript cannot.
- An invalid block cannot be connected. The type prevents it.
- Block slots show the expected type.
- The `:` does not appear in blocks. The shape of the block replaces it.
- The literal text block has a "translatable" switch.

## 19. Compilation to bytecode

Stages:

1. Lexer with `INDENT` and `DEDENT` tokens. A trailing `:` marks the opening.
2. Parser to AST.
3. Name resolution.
4. Visibility check.
5. Type inference and checking.
6. Cycle analysis of `ref type`.
7. Concurrency analysis: sendable types, `offload` captures and `shared` rules.
8. Translation checks: keys, placeholders and plural categories (`W-i18n-hardcoded`).
9. Typed bytecode generation.
10. Packaging into the payload (see section 6.1 of `CLAUDE.md`).

Rules:

- Bytecode carries a version.
- Bytecode keeps the visibility of every member.
- The VM verifier checks types and visibility on load.
- Bytecode is the same on all platforms.
- Each thread has its **own heap** (isolate) with non-atomic counting.
- Only `shared` objects and sent buffers cross between heaps.
- Those objects use atomic counting. A bit in their header marks it.
- The VM verifier checks that only sendable values cross threads.
- The VM is register-based. **[Decided]** (record 0011)
- Reactive state compiles as a dependency graph.
- The view compiles to a node tree with targeted updates.

## 20. Example: notepad

```
import ui
import files

pub component Notepad:
    state text = ""
    state path: Text? = none
    state problem = ""

    async fn open():                        # private
        if let p = await files.pick_open():
            try:
                text = await files.read_text(p)
                path = p
            catch e:
                problem = e.message

    async fn save():                        # private
        let target = path or await files.pick_save()
        if let d = target:
            try:
                await files.write_text(d, text)
                path = d
            catch e:
                problem = e.message

    view:
        Column:
            Row gap = 8:
                Button t"Open":
                    on click:
                        spawn open()
                Button t"Save":
                    on click:
                        spawn save()
                Text path or t"Untitled"
            if problem != "":
                Text problem
            TextArea value = text fill = true:
                on change v:
                    text = v
```

Notes on the example:

- Only `Notepad` is public. Functions and state are private.
- `path or await files.pick_save()` gives an asynchronous default value.
- `spawn` avoids blocking the UI.
- A task handles its errors with `try:` and `catch`: it has nobody to give them to.
- Texts use `t"..."`, so the app is translatable.

## 21. Example: HTTP request

```
pub component Weather:
    state data: Text? = none
    state loading = false

    async fn load():
        loading = true
        try:
            let r = await http.get("https://api.example.com/weather")
            data = r.body
        catch e:
            data = t("error_prefix", message = e.message)
        loading = false

    view:
        Column:
            Button t"Load":
                on click:
                    spawn load()
            if loading:
                Spinner
            else:
                Text data or t"No data"
```

## 22. Open questions

- [ ] Spanish keyword aliases?
- [ ] User-defined generics? Syntax and scope.
- [ ] Interfaces or traits (`trait`)? Are they needed in v1?
- [ ] Final name of `pub(pkg)`.
- [ ] Package definition and `dryn.toml`.
- [ ] Thread-model tweaks: `await` in `offload`, `atomic`, priorities.
- [ ] Cycle analysis rules.
- [x] Register-based VM (record 0011).
- [ ] Final syntax of `watch`, `prop` and animations.
- [ ] Style and theme format.
- [ ] Resource handling (images, fonts) in the payload.
- [ ] Tests: `test` syntax in DScript.
- [ ] Package manager and community packages.
- [ ] Syntax for dynamic translation key families.
