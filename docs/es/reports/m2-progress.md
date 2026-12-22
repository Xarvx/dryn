<!-- source: docs/reports/m2-progress.md | hash: 6d5752290ea5d9af -->

# Avance de M2

Fecha: 2026-12-22. Estado: **en curso.**

## Hecho

- `dryn-dscript`: lexer, parser, AST con comentarios, comprobador de tipos y compilador.
- `dryn-vm`: máquina de registros con valores de copia al escribir.
- `dryn run <archivo.ds>` y `dryn check <archivo.ds>`. Pasan 107 pruebas.

`dryn run` cubre: `Int`, `Float`, `Bool`, `Text`, `List`, variables y constantes, funciones, `if`, `while`, `for`, `match`, `enum`, `choice`, `type` (solo campos), valores opcionales `T?` con `if let`, y errores con `fail`, `try`, `try:`/`catch` y `or`.

## Sin hacer

`ref type`, `weak`, `Map`, métodos, funciones anónimas, `import`, el verificador de bytecode, `dryn new` y `dryn fmt`. Al usar uno, el error dice que aún no está disponible.

## Límites de esta versión

- Una función que devuelve un valor necesita `-> Tipo`; todavía no se infiere.
- Las funciones no ven las variables de nivel superior, solo las constantes.

## Elecciones provisionales (no están en la especificación)

| Elección | Qué hace el parser ahora |
|---|---|
| Escapes en textos | `\n`, `\t`, `\r`, `\"`, `\\`, `\{`, `\}` |
| Coincidir con un caso de `choice` | `nombre(a, b):` |
| Desbordamiento de enteros y división entre cero | El programa se detiene con un error |
| `Int / Int` | Da un `Int`, sin el resto |
| `+` con `Text` | No se permite; usa `"{a}{b}"` |
| `for` sobre una lista | Recorre la lista tal como estaba al empezar |
| Imprimir una lista o un `type` | Todavía no se permite |
| Crear un valor de `choice` | `Shape.circle(2.0)`, `Shape.empty` |
| Tipos de error | Cualquier tipo: `fail FileError("x")` |
| Una llamada que puede fallar y nadie atiende | Error de compilación |
| `try` en el nivel superior | El programa se detiene con `unhandled error: <mensaje>` |
| Un bloque `try:` | Atrapa un solo tipo de error |
| Funciones de hitos posteriores | `component`, `async` y similares dan el error `E0103` |
