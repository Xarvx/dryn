<!-- source: docs/decisions/0022-close-m3.md | hash: 20a737562b7c1bca -->

# 0022 — M3 queda cerrado

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Todo lo que pide la lista de salida de M3 en `docs/roadmap.md` está hecho: el Contador, no dibujar en reposo, pruebas de imagen con la CPU, y memoria y arranque medidos frente a las metas. Las medidas están en `docs/reports/m3-progress.md`, tomadas solo en Windows.

## Decisión

- Se cierra M3 (interfaz mínima de escritorio).
- Se aceptan las reglas provisionales de su informe. Pasan a `docs/dscript-spec.md`, sección 13.
- Se acepta `arboard` (MIT o Apache-2.0) para copiar y pegar.

Lo que falta pasa adelante, todavía sin hito:

- Probar en Linux y macOS.
- Actualizar solo la parte de la vista que cambia. Hoy se describe entera otra vez.
- `Color.blue`, un tamaño de letra y los textos `t"..."` (estos con i18n, en M7).
- Escuchar una app con el Narrador, y probar copiar y pegar en la ventana real.

## Consecuencias

- Sigue M4 (empaquetado de escritorio): el Bloc de notas como `.exe` que funciona sin instalar Dryn.
- M1 continúa abierto para los prototipos que necesitan hardware (registro 0010).
