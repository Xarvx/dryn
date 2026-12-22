<!-- source: docs/decisions/0014-report-leaks-at-run.md | hash: 8c582331422946c4 -->

# 0014 — Los ciclos se avisan al ejecutar el programa

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`docs/dscript-spec.md` pide un error de compilación ante posibles ciclos entre `ref type`, pero deja abiertas las reglas del análisis. Una regla basada solo en tipos rechazaría el propio `Node` de la especificación, con `children: List[Node]`.

## Decisión

Primero se avisan las fugas reales: al terminar, `dryn run` advierte (`W0001`) de los objetos que nunca se liberaron, con el tipo, la cantidad y la línea que creó uno.

El análisis al compilar sigue **[Abierto]**. Se pospone, no se descarta.

## Consecuencias

- Sin falsas alarmas, pero no avisa antes de ejecutar, ni en un programa detenido por un error.
- `drop` no se ejecuta en los objetos fugados.
