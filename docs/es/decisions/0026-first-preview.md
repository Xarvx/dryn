<!-- source: docs/decisions/0026-first-preview.md | hash: 19b290fadca32c53 -->

# 0026 — La primera versión preliminar, 0.1.0-alpha.1 (M4)

- Estado: **Aceptada**
- Fecha: 2026-12-26
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

El nombre y el alcance del primer lanzamiento público estaban abiertos. Sin una versión publicada no se podía probar la descarga de plantillas, y quien quisiera usar Dryn tenía que compilarlo.

## Decisión

- La primera versión es `0.1.0-alpha.1`. Se publica antes de cerrar M4, y marcada como preliminar en GitHub.
- Contiene `dryn.exe` para Windows de 64 bits y la plantilla firmada.
- No promete nada estable.

Detalles técnicos, elegidos por el agente de desarrollo:

- Todos los crates tienen la misma versión que Dryn. No se publica nada en crates.io.
- `dryn-<versión>-windows-x64.zip` lleva `dryn.exe`, la licencia de Dryn y las del software que contiene. Los hace `cargo xtask cli <carpeta>`.
- La suma del ZIP también está en la lista firmada.
- Una versión con guion se marca como preliminar.

## Alternativas

- Esperar a AppImage y al final de M4: una primera versión más redonda, pero la forma de publicar seguiría sin probarse hasta entonces.

## Consecuencias

- `dryn.exe` no tiene certificado de Windows. Windows puede avisar al abrirlo.
- Qué contiene 0.1.0 sigue abierto.
