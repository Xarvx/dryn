<!-- source: docs/decisions/0003-project-languages.md | hash: aefcaf1a1d79e953 -->

# 0003 — Idiomas del proyecto

- Estado: **Accepted**
- Fecha: 2026-12-20
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

El proyecto es público y de código abierto, y necesita contribuyentes externos.
Los primeros documentos se escribieron en español.

## Decisión

- El **código** va en inglés: identificadores, comentarios y mensajes de commit.
- La **documentación** va en inglés (versión canónica).
- Cada documento tiene además una **versión en español** en `docs/es/`.
- Los ejemplos de código son iguales en ambas versiones, escritos en inglés. Solo la prosa cambia de idioma.
- Los textos del producto (mensajes del CLI, del compilador y de Studio) usan el sistema de
  traducción de Dryn (ver `docs/i18n-spec.md`). Idiomas iniciales: inglés (base) y español.

## Consecuencias

- Un cambio en un documento en inglés actualiza su espejo en español en el mismo cambio.
- Cada archivo de `docs/es/` empieza con `<!-- source: <ruta> | hash: <hash corto> -->`.
- `cargo xtask docs-sync` falla si falta un espejo y avisa si su hash está desactualizado.
- La plantilla de pull request lleva la casilla "Spanish mirror updated".
- Los términos se mantienen con `docs/glossary.md`.
