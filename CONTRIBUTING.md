# Contributing to Dryn

Thanks for helping. Dryn is in its design stage, so read the documents first.

## Before you start

1. Read [`CLAUDE.md`](CLAUDE.md) and the document of the area you will touch (`docs/`).
2. Do not change a **[Decided]** decision on your own. Open a proposal issue instead.
3. Points marked **[Open]** need a decision from the project owner.

## Workflow

1. Make small, verifiable changes.
2. Write tests next to the code.
3. Run before each commit:
   ```
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cargo xtask docs-sync
   ```
4. Commit with `git commit -s`. Messages are in English: `type: short summary`
   (for example `feat: add lexer`, `docs: update render spec`).

## Definition of done

A change is done when it compiles without warnings, passes the checks above, has new tests,
documents its public API, updates the documentation, adds no dependency without justification
and adds no `unsafe` without a `// SAFETY:` comment.

## Developer Certificate of Origin (DCO)

Every commit must carry a `Signed-off-by: Name <email>` line (`git commit -s`).
By signing off you certify the [DCO 1.1](https://developercertificate.org/).
Contributions are accepted under the [zlib license](LICENSE).

## Licenses of dependencies

Allowed: Zlib, MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, CC0-1.0, BSL-1.0.
Font files only may also use OFL-1.1 (record 0008).
MPL-2.0, LGPL, GPL, AGPL and licenses without SPDX need approval from the project owner.
`cargo deny check` enforces this in CI.

## Languages

- Code, comments and commit messages: **English**.
- Documentation: **English** is canonical. Every document has a **Spanish mirror** in `docs/es/`.
- Update the Spanish mirror in the same change, then run `cargo xtask docs-sync --write`
  to stamp the hash header. Use [`docs/glossary.md`](docs/glossary.md) for terms.
- Code examples are the same in both versions. Only the prose changes.

## Source files

Every source file starts with `// SPDX-License-Identifier: Zlib`.
Every `Cargo.toml` declares `license = "Zlib"`.
