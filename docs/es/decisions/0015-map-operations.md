<!-- source: docs/decisions/0015-map-operations.md | hash: 7dc2c6c4df42005f -->

# 0015 — Cómo se usa un `Map`

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`docs/dscript-spec.md` muestra cómo escribir un `Map[K, V]`, pero no define ninguna operación.

## Decisión

| Uso | Efecto |
|---|---|
| `m[clave]` | Da `V?`: `none` si la clave no existe |
| `m[clave] = valor` | Añade o cambia |
| `m.remove(clave)` | Quita la clave, si está |
| `m.len()` | Número de elementos, como en las listas |
| `for clave in m:` | Recorre las claves en el orden en que se añadieron |

Las claves son `Int`, `Text`, `Bool` o un `enum`. Un `Map` se copia al modificarse, igual que una lista.

## Consecuencias

- El tipo del valor no puede ser opcional, así que `none` siempre significa "no está".
- Para cambiar un valor se lee con `if let` y se vuelve a asignar: `m[clave] += 1` y `m[clave].push(x)` no compilan.
- Una clave quitada y añadida de nuevo pasa al final.
- Dos mapas son iguales si tienen las mismas entradas, en cualquier orden.
