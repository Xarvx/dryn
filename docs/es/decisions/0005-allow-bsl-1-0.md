<!-- source: docs/decisions/0005-allow-bsl-1-0.md | hash: 8fc614bbc2d16f7b -->

# 0005 — Permitir dependencias BSL-1.0

- Estado: **Accepted**
- Fecha: 2026-12-20
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

El prototipo S3 (`backhand`, SquashFS) trae `xxhash-rust` con licencia BSL-1.0 (Boost Software License).
`cargo deny` la rechazó porque la licencia no estaba en la lista permitida.
BSL-1.0 es permisiva y parecida a MIT. No exige aviso en los binarios.

## Opciones

| Opción | Ventajas | Inconvenientes |
|---|---|---|
| Permitir BSL-1.0 | Mantiene `backhand` y el empaquetado en Rust puro | Una licencia más que vigilar |
| Rechazarla | Lista más corta | Hace falta `mksquashfs` u otro crate para AppImage |

## Decisión

BSL-1.0 es una licencia permitida para dependencias, igual que las demás de la lista.

## Consecuencias

- `CLAUDE.md`, `CONTRIBUTING.md` y `deny.toml` añaden `BSL-1.0` a la lista permitida.
- Ningún otro cambio de licencias. MPL-2.0, LGPL, GPL, AGPL y las licencias sin SPDX siguen necesitando aprobación.
