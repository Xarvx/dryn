# 0009 — Render defaults after M1

- Status: **Accepted**
- Date: 2026-12-22
- Decided by: Xarvox (project owner)

## Context

Prototypes P1, P5 and M-3 left three choices open (`docs/reports/m1-summary.md`).

## Decision

1. By default the engine uses the **low-power GPU**. A project setting asks for high performance.
2. On Windows the default `wgpu` backend is **Direct3D 12**, which the video path needs. The CPU backend stays as fallback.
3. Virtual lists may cost about **12 bytes of memory per row**. A sparse structure can come later.

## Consequences

- `docs/render-spec.md` states these points.
- `symphonia` in the product stays undecided until M10, after the system decoders are tried (record 0006 still applies).
