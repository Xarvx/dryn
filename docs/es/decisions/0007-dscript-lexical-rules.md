<!-- source: docs/decisions/0007-dscript-lexical-rules.md | hash: dff08365730ce793 -->

# 0007 — Reglas léxicas de DScript e identificadores Unicode

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

El prototipo V2 tuvo que fijar puntos que `docs/dscript-spec.md` no decía (`docs/reports/m1-v2-lexer.md`).

## Opciones

| Opción | A favor | En contra |
|---|---|---|
| Solo identificadores ASCII | Simple, sin datos extra | Rechaza nombres como `año` |
| Identificadores Unicode (UAX #31) | Encaja con un motor multilenguaje | Dos dependencias pequeñas; puede haber caracteres que se parecen |

## Decisión

Se aceptan las ocho reglas léxicas del informe V2. Los identificadores siguen Unicode UAX #31 y se comparan tras normalizar a NFC.

## Consecuencias

- La sección 2 de `docs/dscript-spec.md` recoge las reglas.
- `dryn-dscript` depende de `unicode-ident` y `unicode-normalization`.
- El aviso por identificadores que se parecen queda para después.
