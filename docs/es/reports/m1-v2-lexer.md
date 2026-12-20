<!-- source: docs/reports/m1-v2-lexer.md | hash: b2ddf421cc4e3921 -->

# Informe M1: V2, lexer con bloques `INDENT`, `DEDENT` y `:`

Estado: **superado**. Código: `prototypes/v2-lexer/` (desechable, fuera del workspace).

## Resultado

| Criterio | Objetivo | Resultado |
|---|---|---|
| Casos difíciles | al menos 50 | 74 casos, todos pasan |
| Fuzzing | sin pánicos | 600 000 mutaciones, 200 000 entradas aleatorias y todos los prefijos del corpus: sin pánicos, los invariantes se cumplen |
| Velocidad | sin definir | 2,6 MB de bloques en 131 ms, 1 M de `(` sin cerrar en 191 ms, cadena de 5 MB en 6 ms |

El fuzzing es un fuzzer de mutación con semilla dentro de `cargo test`, no `cargo-fuzz`: libFuzzer exige
Rust nightly y no es práctico en la máquina de desarrollo (Windows, MSVC). Se puede añadir en CI sobre Linux.

## Reglas que fija el prototipo (adiciones propuestas a `docs/dscript-spec.md`)

La spec no las decía por completo. Xarvox debe confirmarlas; ninguna contradice un punto **[Decidido]**.

1. La indentación es de exactamente 4 espacios por nivel. Un tabulador en el código es un error. Cualquier otro ancho es un error.
2. Una línea que termina en `:` (se ignora un comentario final) abre un bloque; la siguiente línea lógica debe estar
   exactamente un nivel más adentro. Una línea que no abre bloque no puede ir seguida de una más indentada.
3. Los saltos de línea dentro de `()`, `[]`, `{}` nunca terminan la sentencia. Fuera de paréntesis, una línea que
   termina en `,`, `+`, `and` u `or` continúa en la siguiente.
4. Las líneas en blanco y las de solo comentario nunca afectan al diseño, sea cual sea su indentación.
5. `{expr}` dentro de una cadena puede contener cadenas anidadas (límite de 64 niveles, para que una entrada hostil no desborde la pila).
   Una `{` suelta sin cerrar es un error; una llave literal se escribe `\{`.
6. Las cadenas de triple comilla conservan su contenido, tabuladores y saltos de línea.
7. Por ahora los identificadores son solo ASCII. Se permite no ASCII en cadenas y comentarios.
8. CRLF equivale a LF. Un `\r` suelto es un error. Un BOM inicial se omite.

## Ambigüedades encontradas

- `a -> b` necesita `->` como un solo token; `5.seconds` se lee como `5 . seconds` (método sobre un entero), mientras que
  `1.5.seconds` es un decimal y luego un método. La spec debe decirlo.
- No hay continuación tras `-`, `*` o `/`, porque `-x` inicia una sentencia válida. Solo `+`, `,`, `and`, `or` continúan.
  Propuesta: dejarlo así y usar paréntesis para el resto.
- Se rechazan identificadores no ASCII (por ejemplo nombres en español con `ñ`). Hay que decidir si se permiten
  identificadores Unicode (UAX #31) antes de M2.

## Sin cubrir

El parser (solo el lexer). Los errores son códigos, aún sin texto traducido. Identificadores Unicode.
