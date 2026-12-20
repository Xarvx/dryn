## What and why

<!-- Short description. Link the decision record if there is one. -->

## Checklist

- [ ] `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass
- [ ] New tests cover the change
- [ ] Public API is documented (`///`)
- [ ] No new dependency without justification (license allowed by `CLAUDE.md`)
- [ ] No `unsafe` without a `// SAFETY:` comment
- [ ] Documentation updated
- [ ] Spanish mirror updated (`cargo xtask docs-sync` passes)
- [ ] Commits are signed off (`git commit -s`, DCO)
