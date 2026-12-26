# Dryn

Dryn is a Rust engine for building apps of any kind.
It offers Rust performance with the comfort of web development, and uses no web stack,
HTML, CSS or embedded browser.

- **DScript**: the language of Dryn. Indentation-based, statically typed with inference.
- **Blocks**: a visual view of DScript. Same AST, same meaning.
- **Own renderer**: the same result on Windows, Linux, macOS, Android and iOS.
- **Template packaging**: apps export in seconds by injecting a payload into a precompiled runtime.
- **Native multi-language support**: translate an app inside Dryn Studio.

## Status

**Early stage. Nothing is stable.** Formats, syntax and APIs can change until 1.0.
DScript runs, apps open a window on Windows and Linux, and `dryn export` makes an `.exe` or an
`.AppImage`. macOS and phones have not been tried yet. See the [roadmap](docs/roadmap.md).

## Try it on Windows

1. Download `dryn-<version>-windows-x64.zip` from the [releases](https://github.com/Xarvx/dryn/releases)
   and unpack it. `dryn.exe` is not signed yet, so Windows may warn when you open it.
2. In a terminal, from the folder of `dryn.exe`:

```
.\dryn new hello
.\dryn run hello
.\dryn export windows hello
```

The first export downloads the template of that version, about 4 MB, and checks its signature.
`dryn export linux hello` makes an `.AppImage`, also from Windows. The preview `0.1.0-alpha.1` does not
have it yet.

## Documentation

Start with [`CLAUDE.md`](CLAUDE.md) and the [`docs/`](docs/) folder.
Every document has a Spanish mirror in [`docs/es/`](docs/es/).
La documentación en español está en [`docs/es/`](docs/es/).

## License

[zlib](LICENSE). Copyright (c) 2026 Xarvox and the Dryn contributors.
The names "Dryn", "DScript" and "Xarvox" are reserved; the license grants no trademark rights.
