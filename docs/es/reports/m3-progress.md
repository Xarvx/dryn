<!-- source: docs/reports/m3-progress.md | hash: 2b1a0f8756d0c9a7 -->

# Avance de M3

Fecha: 2026-12-22. Estado: **en curso.**

## Hecho

- `dryn-render`: lista de dibujo de rectángulos redondeados, con GPU (`wgpu`) y con CPU (`tiny-skia`). Las pruebas comparan ambos.
- `dryn-text`: da forma, parte líneas y mide texto con la Noto Sans incluida (OFL, con la licencia junto a la fuente). Los dos modos dibujan las letras; la GPU las guarda en una textura.
- `dryn-layout`: filas y columnas sobre `taffy`, con `start` y `end`, invertidas para derecha a izquierda.
- `dryn-ui`: `text`, `button`, `row` y `column`; estado y mensajes; clics, resaltado, foco de teclado (Tab, Mayús+Tab, Enter, Espacio) y un árbol semántico con `lang`.
- `dryn-platform`: una ventana que dibuja solo cuando se le pide, muestra cuadros de la GPU y pasa a la CPU si la GPU falla.

```powershell
cargo run --release -p dryn-ui --example counter
```

Añade `-- --cpu` para dibujar con la CPU.

## Medidas

Windows 10, Intel HD 630, compilación release, ventana de 480 x 320 con cuatro formas y sin texto. Una ejecución de cada uno, salvo Direct3D 12 (dos).

| Dibujo | Memoria en uso | Memoria privada | Tiempo de CPU en 15 s quieta | Cuadros en 15 s quieta |
|---|---|---|---|---|
| GPU, Direct3D 12 (por defecto) | 128 a 138 MB | 114 a 115 MB | 0 ms | 0 |
| GPU, Vulkan (cambio temporal) | 112 MB | 62 MB | 47 ms | 0 |
| CPU | 16 MB | 6 MB | 0 ms | 0 |

Tiempo en dibujar 100 rectángulos con la CPU, sin mostrarlos: 1,4 ms a 480 x 320 y 7,9 ms a 1920 x 1080.

Tamaño del programa con los dos modos: 7,4 MB.

Con texto (un título, un número y dos etiquetas), una ejecución de cada uno: GPU con Direct3D 12 140 MB (116 privada), CPU 18 MB (7 privada). Tamaño del programa: 10,1 MB de los 15 MB previstos.

El Contador, escrito en Rust, funciona en una ventana real: los clics y las teclas enviados a la ventana dieron la cuenta esperada. Memoria y tamaño casi igual (GPU 141 MB, CPU 18 MB, programa de 10,3 MB). Una ejecución de cada uno.

## Problema: memoria

`docs/render-spec.md` pide menos de **40 MB** para una app vacía de escritorio. Con la GPU es unas tres veces más. Con la CPU sobra margen. **[Abierto]** El dueño del proyecto dejó la elección para cuando exista la app Contador.

## Sin hacer

La sintaxis `component`, `state`, `view` y `on` de DScript; `TextField`, `Stack`, `Box` y `Scroll`; el puente con lectores de pantalla; las pruebas de imagen de los widgets; el tiempo de arranque. El texto usa una sola fuente: otras escrituras (japonés, árabe...) salen como cuadros, los emoji en color no se dibujan y todavía no hay edición de texto ni IME. `dryn export` tendrá que incluir la licencia de la fuente. El paso a la CPU cuando la GPU falla **en marcha** está escrito pero no se ha probado.
