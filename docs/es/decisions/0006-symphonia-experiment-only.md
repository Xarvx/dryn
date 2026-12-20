<!-- source: docs/decisions/0006-symphonia-experiment-only.md | hash: 3825a93f5572c146 -->

# 0006 — `symphonia` (MPL-2.0) permitido solo en experimentos

- Estado: **Accepted**
- Fecha: 2026-12-20
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`symphonia` es el principal decodificador de audio en Rust puro. Su licencia es MPL-2.0, que no está en la lista permitida.
El prototipo M-1 necesita un decodificador para medir la reproducción de audio.

## Decisión

Los prototipos pueden usar `symphonia` como experimento. No entra en el workspace del producto.
Usarlo en un crate del producto exige una nueva aprobación, después de que el experimento informe de su coste y de las alternativas
(primero los decodificadores del sistema, como dice `docs/services-spec.md`).

## Consecuencias

- Los prototipos viven fuera del workspace, así que `cargo deny` sobre el workspace no se ve afectado.
- El informe de M-1 debe indicar las obligaciones de MPL-2.0 (el código fuente de los archivos MPL modificados debe seguir disponible) antes de cualquier uso en el producto.
