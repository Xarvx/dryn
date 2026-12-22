<!-- source: docs/decisions/0023-packaging-libraries.md | hash: 2a44fa005be47cfa -->

# 0023 — Bibliotecas para empaquetar (M4)

- Estado: **Propuesta**
- Fecha: 2026-12-22
- Decidido por: espera a Xarvox (dueño del proyecto)

## Contexto

`docs/payload-spec.md` decide el formato (CBOR, `zstd`, BLAKE3, CRC, SHA-256), pero no las bibliotecas. M4 las necesita para exportar un `.exe`.

## Decisión

| Parte | Biblioteca | Licencia |
|---|---|---|
| Bytecode como bytes | `serde` y `postcard` 1 | MIT o Apache-2.0 |
| Manifiesto e índice, en CBOR | `ciborium` | Apache-2.0 |
| Compresión | `zstd` (la biblioteca en C, compilada dentro de Dryn) | BSD-3-Clause; su enlace, MIT o Apache-2.0 |
| Hash de cada entrada | `blake3` | CC0-1.0 o Apache-2.0 |
| Comprobación del cierre | `crc32fast` | MIT o Apache-2.0 |
| Hash de las plantillas | `sha2` | MIT o Apache-2.0 |
| Datos de versión en el `.exe` | `editpe`, probada en M1 | BSD-2-Clause |

Dryn lee y escribe el contenedor por sí mismo: es corto.

## Consecuencias

- Compilar Dryn necesita un compilador de C, por `zstd`. Quien solo usa Dryn no lo necesita. `ruzstd`, en Rust puro, lo evita, pero comprime menos.
- El archivo de licencias de cada exportación lo hace nuestro propio código en `xtask`, sin `cargo-about`: no hay nada que instalar.
