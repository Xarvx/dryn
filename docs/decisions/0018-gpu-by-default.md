# 0018 — The GPU draws by default

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

`docs/render-spec.md` asked for less than 40 MB for an empty desktop app. The Counter uses about 140 MB with the GPU (Direct3D 12) and about 18 MB with the CPU (`docs/reports/m3-progress.md`). Dryn aims at apps with animations and video.

## Decision

1. Apps draw with the **GPU** by default. The CPU stays as fallback.
2. The memory goal of an empty desktop app is **less than 150 MB** with the GPU. With the CPU it stays at 40 MB.
3. An app may choose the CPU as a project setting.

## Consequences

- The use of Direct3D 12 on Windows, from record 0009, does not change.
- **[Open]** The name of the setting in `dryn.toml`.
- The memory is still measured, so it does not grow unnoticed.
