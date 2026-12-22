<!-- source: docs/decisions/0008-ofl-fonts-only.md | hash: 4996073c9e2b535d -->

# 0008 — Permitir la SIL OFL solo para fuentes

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

El renderizador necesita una fuente incluida para que el texto sea igual en toda plataforma. Las buenas fuentes libres usan la SIL Open Font License, que no estaba permitida.

## Decisión

La SIL OFL 1.1 (`OFL-1.1`) se permite **solo para archivos de fuente**. No se permite en dependencias de código.

## Consecuencias

- `CLAUDE.md` y `CONTRIBUTING.md` recogen la excepción. `deny.toml` no cambia, porque audita crates.
- Una fuente incluida conserva su archivo de licencia y aparece en el archivo de licencias de terceros de cada exportación.
