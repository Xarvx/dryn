<!-- source: docs/decisions/0013-single-field-construction.md | hash: 8404ae5f4cda99be -->

# 0013 — Un tipo de un campo puede omitir su nombre

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`docs/dscript-spec.md` escribe `fail FileError("missing")`, mientras los demás tipos se crean con campos con nombre.

## Decisión

Un `type` con exactamente un campo puede crearse sin nombrarlo: `FileError("missing")`. La forma con nombre sigue siendo válida.

## Consecuencias

- Los tipos con dos o más campos siguen necesitando nombres.
- La visibilidad se aplica igual: un campo privado no se puede dar desde fuera.
