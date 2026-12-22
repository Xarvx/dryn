<!-- source: docs/decisions/0011-not-print-register-vm.md | hash: 010831f1693ab5bf -->

# 0011 — `not`, `print` y una VM de registros

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Al escribir el parser de M2 aparecieron huecos en `docs/dscript-spec.md`: sin negación, sin salida por consola y el tipo de VM abierto.

## Decisión

1. La negación es la palabra `not`. Une más débil que las comparaciones y más fuerte que `and`.
2. `print(valor)` escribe una línea en la consola.
3. La VM es **de registros**, como se midió en el prototipo V1.
4. Los textos admiten los escapes `\n`, `\t`, `\r`, `\"`, `\\`, `\{` y `\}`.
5. Un caso de `choice` se compara con `nombre(a, b):`.

## Consecuencias

- `docs/dscript-spec.md` recoge estos puntos.
- `not` es una palabra reservada.
