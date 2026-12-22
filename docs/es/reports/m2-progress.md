<!-- source: docs/reports/m2-progress.md | hash: d847317b4a8d20d4 -->

# Avance de M2: lexer y parser

Fecha: 2026-12-22. Estado: **en curso.**

## Hecho

- `dryn-dscript`: lexer (74 casos, identificadores Unicode) y parser con un AST que conserva los comentarios.
- Los errores tienen código, línea, columna y, cuando ayuda, una sugerencia.
- `dryn check <archivo.ds>` comprueba **solo la sintaxis**.
- El parser rechaza el código demasiado anidado o largo en vez de colgarse (64 niveles, 256 eslabones en una cadena).

## Sin hacer

Resolución de nombres, comprobación de visibilidad, tipos, bytecode, la VM, `dryn run`, `dryn new` y `dryn fmt`.

## Elecciones provisionales (no están en la especificación)

| Elección | Qué hace el parser ahora |
|---|---|
| Escapes en textos | `\n`, `\t`, `\r`, `\"`, `\\`, `\{`, `\}` |
| Coincidir con un caso de `choice` | `nombre(a, b):` |
| Funciones de hitos posteriores | `component`, `async` y similares dan el error `E0102` |

## Preguntas para Xarvox

1. **Negación.** La especificación no tiene forma de decir "no". Propuesta: la palabra `not`, como `and` y `or`.
2. **Salida por consola.** Los ejemplos usan `show(...)` sin definirlo. Propuesta: `print(...)` para la consola y dejar `show` fuera del núcleo.
3. **Máquina virtual.** Sigue marcada **[Abierto]** en la especificación. Propuesta: basada en registros, como se midió en V1.
