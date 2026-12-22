<!-- source: docs/decisions/0012-list-len.md | hash: 30bf5369020ce648 -->

# 0012 — El largo de una lista es `len()`

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`docs/dscript-spec.md` no decía cómo saber cuántos elementos tiene una lista.

## Decisión

`items.len()` lo devuelve como `Int`.

## Consecuencias

- La especificación lo recoge.
- Vale solo para listas. El largo de un `Text` sigue sin definir.
