# 0025 — Templates signed by GitHub, and their download (M4)

- Status: **Accepted**
- Date: 2026-12-23
- Decided by: Xarvox (project owner)

## Context

`dryn export` puts apps into a template that it downloads. A false template would put foreign code into every app.

## Decision

- One Ed25519 key signs the templates and nothing else.
- Its secret half is a secret of the repository on GitHub, and only the job that publishes versions uses it. Xarvox keeps a copy outside the repository.
- `dryn` carries the public half (`crates/dryn-pack/assets/templates.pub`).
- `dryn export` downloads the template of its own version the first time. It checks the signature before looking at anything else.

Technical details, chosen by the development agent:

- The secret is in the environment `release` of GitHub, which only accepts tags `v*`.
- `SHA256SUMS.sig` is the signature of `SHA256SUMS`, made with `openssl`. The names in the list carry the version, so an old template cannot pass as a new one.
- `aws-lc-rs` checks the signature. `reqwest` already uses it for HTTPS. Its licenses are in the allowed list.
- The download only uses HTTPS and has a limit of size. It honors `HTTPS_PROXY`.

## Alternatives

- Signing by hand on the computer of Xarvox: safer if somebody enters the GitHub account, but it is work in every version.

## Consequences

- Whoever controls the GitHub account can sign templates. The account needs two-step verification.
- If the key is lost or stolen, a new version of `dryn` with another key is needed. Installed ones keep the old one.
- Exported apps do not grow: only `dryn` carries the network and the signature.
