<!-- source: docs/reports/m2-progress.md | hash: e53992d02dba8881 -->

# Avance de M2

Fecha: 2026-12-22. Estado: **cerrado** (registro 0016).

## Hecho

- `dryn-dscript`: lexer, parser, AST con comentarios, comprobador de tipos y compilador.
- `dryn-vm`: máquina de registros con valores de copia al escribir.
- `dryn run <archivo.ds>` y `dryn check <archivo.ds>`. Pasan 143 pruebas.

`dryn run` cubre: `Int`, `Float`, `Bool`, `Text`, `List`, variables y constantes, funciones, `if`, `while`, `for`, `match`, `enum`, `choice`, `type` y `ref type` con métodos, campos `weak`, `drop`, valores opcionales `T?` con `if let`, y errores con `fail`, `try`, `try:`/`catch` y `or`.

## Sin hacer

El análisis de ciclos al compilar (`dryn run` solo avisa de los objetos no liberados), métodos sin `self`, funciones anónimas, la biblioteca estándar (`ui`, `files`, ...) y la comprobación de tipos en el verificador de bytecode. Al usar uno, el error dice que aún no está disponible.

## Demo y lo que falta para cerrar M2

`dryn run examples/library` es la demo: una biblioteca pequeña en tres archivos. Una prueba comprueba su salida.

Todo lo que `docs/roadmap.md` pide para M2 está hecho, con el hueco del verificador descrito más abajo. El dueño del proyecto cerró el hito (registro 0016).

## Texto y árbol

`to_source`, en `dryn-dscript`, vuelve a escribir un AST como texto. Al analizarlo otra vez sale el mismo AST, comentarios incluidos; las pruebas lo comprueban con todos los ejemplos y con cada par de operadores. **No** conserva las líneas en blanco, los paréntesis innecesarios ni la forma en que se escribió un literal, porque el AST no los guarda. Los bloques (M6) no deben reescribir un archivo entero así, o se perderían las líneas en blanco del usuario.

Lo que salió al escribir la demo:
- Cada tipo con campos privados necesita una función `pub` en su archivo para crearlo.
- Las listas no tienen forma de quitar ni de buscar un elemento; la especificación no define ninguna.

## Verificador de bytecode

Los programas se verifican antes de ejecutarse: registros, saltos y tablas, llamadas a funciones y métodos privados, y la creación de un objeto con campos privados desde otro archivo.

**Falta:** los tipos de los registros, así que no se verifica el acceso a **campos** privados (ni la creación de tipos de valor privados). Para eso el bytecode necesita información de tipos; encaja al definir el formato `.dpk` (M4), la primera vez que se cargue bytecode desde disco.

## Límites de esta versión

- Una función que devuelve un valor necesita `-> Tipo`; todavía no se infiere.
- Las funciones no ven las variables de nivel superior, solo las constantes.
- Un valor por defecto no puede crear otro `type`: `balance: Money = Money()` se rechaza.
- Llamar a un método que modifica un valor primero lo copia.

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
| Métodos dentro de un tipo | Los campos van sin prefijo; otros métodos necesitan `self.` |
| `let` con un objeto | Sus campos pueden cambiar; el nombre no se puede reasignar |
| Método con `self` en un `ref type` | No puede cambiar sus propios campos |
| `weak` | Solo como campo de un `type` o `ref type` |
| Programa detenido por un error | No se ejecutan más bloques `drop` |
| `dryn new` | Un proyecto de consola: `dryn.toml`, `src/main.ds`, `.gitignore`; `entry = "main"` |
| `dryn run` sin archivo | Ejecuta `src/main.ds` del proyecto de esta carpeta |
| `dryn fmt` | Arregla espacios y líneas en blanco (una como mucho); los saltos de línea y la sangría no cambian |
| Dónde busca `import a.b` | `a/b.ds` junto al archivo principal; los nombres coinciden exactamente, también en Windows |
| `import a.b` sin `as` | Se usa como `a.b.nombre` |
| Un archivo importado | Solo declaraciones |
| Archivos que se importan entre sí | Se permite |
| Un tipo con campos privados | Solo su propio archivo puede crearlo |
| Funciones de hitos posteriores | `component`, `async` y similares dan el error `E0103` |
