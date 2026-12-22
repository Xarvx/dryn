<!-- source: docs/reports/m3-progress.md | hash: a953ede928d2066f -->

# Avance de M3

Fecha: 2026-12-22. Estado: **en curso.**

## Hecho

- `dryn-render`: lista de dibujo de rectángulos redondeados, con GPU (`wgpu`) y con CPU (`tiny-skia`). Las pruebas comparan ambos.
- `dryn-text`: da forma, parte líneas y mide texto con la Noto Sans incluida (OFL, con la licencia junto a la fuente). Los dos modos dibujan las letras; la GPU las guarda en una textura.
- `dryn-layout`: filas y columnas sobre `taffy`, con `start` y `end`, invertidas para derecha a izquierda.
- `dryn-ui`: `text`, `button`, `row` y `column`; estado y mensajes; clics, resaltado, foco de teclado (Tab, Mayús+Tab, Enter, Espacio) y un árbol semántico con `lang`.
- DScript: `component`, `prop`, `state`, componentes dentro de otros, funciones del componente, `view`, `if` y `for` en la vista, y `on click`. Widgets: `Text`, `Button`, `Row`, `Column`. Propiedades: `gap`, `padding`, `width`, `height`, `grow`, `align`, `justify`, `lang`.
- `dryn-runtime`: ejecuta un componente compilado en una ventana. `dryn run` lo usa cuando hay un componente. En un proyecto lee `entry` y `name` de `dryn.toml`.
- `dryn-platform`: una ventana que dibuja solo cuando se le pide, muestra cuadros de la GPU y pasa a la CPU si la GPU falla.

```powershell
cargo run --release -p dryn-cli -- run examples/counter.ds
```

Varios contadores, cada uno un componente con su propio estado: `cargo run --release -p dryn-cli -- run examples/counters`.

La misma demo escrita en Rust es `cargo run --release -p dryn-ui --example counter`; añade `-- --cpu` para dibujar con la CPU.

## Reglas provisionales

`docs/dscript-spec.md` no las dice; esperan aprobación:

- Si `entry` no nombra un componente, la app es el único `pub component` del archivo. Dos son un error (`E0405`).
- `entry = "main"`, sin componente, sigue siendo válido para un programa de consola.
- La app no puede tener `prop` (`E0409`): nadie le daría un valor.
- Un componente no puede cambiar sus `prop`.
- Un componente conserva su estado mientras se muestre en el mismo sitio. En un `for`, el sitio es su posición: quitar el primer elemento mueve los estados. Una forma de dar una clave a cada uno está **[Abierto]**.
- Si `name` tiene varios idiomas, el título usa el `default` de `[i18n]`.
- Una vista tiene un solo widget arriba del todo (`E0404`).
- Una vista no puede cambiar el estado, ni siquiera a través de una función (`E0406`).
- Un componente no escribe `self`: usa sus estados y funciones por su nombre.
- Un error en ejecución cierra la app y muestra el error.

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

El Contador en DScript, probado también con clics y teclas en una ventana real de 800 x 600, usa de 135 a 144 MB con la GPU (dos ejecuciones, justo después de los clics). `dryn.exe`, que incluye el compilador, ocupa 11,2 MB.

## Memoria

`docs/render-spec.md` pedía menos de **40 MB** para una app vacía de escritorio. Con la GPU es unas tres veces más. Con la CPU sobra margen. Decidido en el registro 0018: la GPU sigue por defecto y su meta es de 150 MB. El ajuste para elegir la CPU todavía no existe.

## Sin hacer

`let`, `watch` y `view on` en componentes; una forma de que un componente avise a su padre de que algo pasó, que `docs/dscript-spec.md` no define; los textos `t"..."`; un tamaño de letra, que `docs/render-spec.md` no define; `fill` y `fit`. Tras cada evento se vuelve a describir la vista **entera**, y no solo lo que cambió como pide la especificación. `TextField`, `Stack`, `Box` y `Scroll`; el puente con lectores de pantalla; las pruebas de imagen de los widgets; el tiempo de arranque. El texto usa una sola fuente: otras escrituras (japonés, árabe...) salen como cuadros, los emoji en color no se dibujan y todavía no hay edición de texto ni IME. `dryn export` tendrá que incluir la licencia de la fuente. El paso a la CPU cuando la GPU falla **en marcha** está escrito pero no se ha probado.
