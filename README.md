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
DScript runs, apps open a window on Windows, and `dryn export windows` makes an `.exe`.
Linux, macOS and phones have not been tried yet. See the [roadmap](docs/roadmap.md).

## Documentation

Start with [`CLAUDE.md`](CLAUDE.md) and the [`docs/`](docs/) folder.
Every document has a Spanish mirror in [`docs/es/`](docs/es/).
La documentación en español está en [`docs/es/`](docs/es/).

## License

[zlib](LICENSE). Copyright (c) 2026 Xarvox and the Dryn contributors.
The names "Dryn", "DScript" and "Xarvox" are reserved; the license grants no trademark rights.
