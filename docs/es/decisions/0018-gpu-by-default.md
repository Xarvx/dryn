<!-- source: docs/decisions/0018-gpu-by-default.md | hash: 97b982c1c74b729d -->

# 0018 — La GPU dibuja por defecto

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`docs/render-spec.md` pedía menos de 40 MB para una app vacía de escritorio. El Contador usa unos 140 MB con la GPU (Direct3D 12) y unos 18 MB con la CPU (`docs/reports/m3-progress.md`). Dryn quiere servir para apps con animaciones y vídeo.

## Decisión

1. Las apps dibujan con la **GPU** por defecto. La CPU sigue como respaldo.
2. La meta de memoria de una app vacía de escritorio es de **menos de 150 MB** con la GPU. Con la CPU sigue en 40 MB.
3. Una app puede elegir la CPU con un ajuste del proyecto.

## Consecuencias

- El uso de Direct3D 12 en Windows, del registro 0009, no cambia.
- **[Abierto]** El nombre del ajuste en `dryn.toml`.
- La memoria se sigue midiendo, para que no crezca sin que se note.
