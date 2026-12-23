<!-- source: docs/decisions/0024-icon-and-templates-on-github.md | hash: 6af97ccb3f67f62b -->

# 0024 — El icono de una app, y las plantillas en GitHub (M4)

- Estado: **Aceptada**
- Fecha: 2026-12-23
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Nada decía cómo nombra una app su icono, y dónde se publican las plantillas estaba abierto.

## Decisión

- `icon`, en la sección `[app]` de `dryn.toml`, nombra un PNG dentro del proyecto:

```toml
icon = "assets/icon.png"
```

- El PNG es cuadrado, de al menos 256 píxeles por lado. Dryn hace los demás tamaños.
- Sin `icon`, la app lleva un icono sencillo de Dryn.
- Las plantillas se publican en las releases del repositorio de Dryn en GitHub.

Detalles técnicos, elegidos por el agente de desarrollo:

- El PNG tiene como mucho 2048 píxeles por lado y 8 MB. Su ruta usa `/` y no puede salir del proyecto.
- `png` lee y escribe las imágenes y `tar` junta una plantilla en un solo archivo. Las dos son MIT o Apache-2.0.
- La CI deja cada release como borrador. Una persona lo mira y lo publica.

## Alternativas

- Un `.ico` hecho por el autor: más control de los tamaños pequeños, pero solo sirve para Windows.

## Consecuencias

- Una sola imagen sirve para todas las plataformas.
- Un icono con detalles finos puede verse borroso a 16 píxeles.
- Quedan por hacer la clave que firma las plantillas y la descarga desde `dryn export`.
