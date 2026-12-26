<!-- source: docs/decisions/0027-own-appimage-start.md | hash: 136a61589104e113 -->

# 0027 — Dryn arranca sus propias AppImage (M4)

- Estado: **Aceptada**
- Fecha: 2026-12-26
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Una `.AppImage` es un programa seguido de una imagen, que es un archivo con otros archivos dentro. El programa oficial abre la imagen como si fuera un disco y arranca la app que hay en ella. Contiene `libfuse`, con licencia LGPL-2.1, que no está en la lista de las permitidas, y necesita un componente del sistema (FUSE) que no todos los Linux tienen.

## Decisión

- El propio programa de la plantilla arranca la app. No se usa el oficial.
- La imagen sigue ahí, con el icono y los datos de la app, para que los escritorios y las herramientas reconozcan el archivo.

Detalles técnicos, elegidos por el agente de desarrollo:

- El payload va dentro del programa, antes de la lista de secciones que lo cierra. Una herramienta que copie solo el programa se lleva también la app.
- La imagen no está comprimida y lleva cuatro archivos pequeños. Dryn la escribe con unas 100 líneas propias en vez de una biblioteca: `backhand`, la del prototipo S3, traería varios paquetes para usar una parte pequeña de ellos.
- El `id` de `dryn.toml` se comprueba al empaquetar una app, porque da nombre a archivos. Tiene dos o más partes unidas con `.`, y cada una empieza por una letra y lleva letras sin acentos, dígitos, `-` o `_`.
- La ventana le dice al sistema el `id` de su app. Linux encuentra con él su icono.
- Los programas se compilan como una sola pieza (`lto = "fat"` y `codegen-units = 1`). Ocupan una quinta parte menos. GitHub, que hace lo que se publica, tarda lo mismo; un equipo pequeño tarda más.

## Alternativas

- El programa oficial: todas las herramientas lo conocen, pero necesita una aprobación para LGPL-2.1, y FUSE en cada equipo.
- Solo un programa, sin la imagen: más simple, pero la app no tendría icono ni nombre en los menús.
- Compilar para que ocupen menos las partes que se usan poco: 1,8 MB menos, pero abrir una app tardaría más.
- Terminar el programa en el acto cuando falla (`panic = "abort"`): 1,3 MB menos, pero cambia lo que pasa después de un error.

## Consecuencias

- Una app no necesita nada instalado para arrancar, ni siquiera FUSE.
- Algunas herramientas le piden al programa sus archivos con opciones como `--appimage-extract`. Responde que no las tiene. Las que leen la imagen por su cuenta funcionan.
- `docs/plugins-spec.md` ponía los plugins nativos dentro de la imagen. Ahora nada la abre, así que su lugar en una AppImage queda abierto otra vez.
