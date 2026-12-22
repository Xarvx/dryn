<!-- source: docs/reports/m3-progress.md | hash: 74205314f5a6503f -->

# Avance de M3

Fecha: 2026-12-22. Estado: **en curso.**

## Hecho

- `dryn-render`: lista de dibujo de rectángulos redondeados, con GPU (`wgpu`) y con CPU (`tiny-skia`). Las pruebas comparan ambos.
- `dryn-text`: da forma, parte líneas y mide texto con la Noto Sans incluida (OFL, con la licencia junto a la fuente). Los dos modos dibujan las letras; la GPU las guarda en una textura.
- `dryn-layout`: filas, columnas y pilas sobre `taffy`, con `start` y `end`, invertidas para derecha a izquierda.
- `dryn-ui`: `text`, `button`, `row` y `column`; estado y mensajes; clics, resaltado, foco de teclado (Tab, Mayús+Tab, Enter, Espacio) y un árbol semántico con `lang`.
- DScript: `component`, `prop`, `event` y `emit` (registro 0019), `state`, componentes dentro de otros, funciones del componente, `view`, `if` y `for` en la vista, `on click` y `on change`. Widgets: `Text`, `Button`, `TextField`, `TextArea`, `Row`, `Column`, `Stack`, `Box`, `Scroll`. Propiedades: `fill`, `color` y `radius`, `value`, `label` y `placeholder` (registro 0020), `gap`, `padding`, `width`, `height`, `grow`, `align`, `justify`, `lang`.
- `dryn-runtime`: ejecuta un componente compilado en una ventana. `dryn run` lo usa cuando hay un componente. En un proyecto lee `entry` y `name` de `dryn.toml`.
- Edición de texto, de una o varias líneas: cursor y selección con teclado y puntero, caracteres enteros y palabras, deshacer y rehacer, desplazamiento del texto largo (también con la rueda), y el texto que compone un método de entrada, con la parte que convierte subrayada más gruesa.
- Tareas (registro 0021): `async fn`, `await`, `spawn`, y el módulo `files` con los diálogos del sistema. La ventana sigue mientras una tarea espera.
- `Scroll`: se mueve con la rueda y con las flechas, las teclas de página, Inicio y Fin. El teclado trae a la vista lo que alcanza. Lo que está oculto no se dibuja ni se puede pulsar.
- Lectores de pantalla, mediante `AccessKit` (`accesskit` y `accesskit_winit`, registro 0017): roles, nombres, idioma, foco, y el texto de los campos con su cursor y su selección. Un lector puede pulsar, dar el foco, seleccionar, escribir y traer a la vista lo que un `Scroll` oculta. No cuesta nada hasta que uno pregunta; entonces solo se envía lo que cambió.
- Pruebas de imagen: 11 imágenes de los widgets, dibujadas con la CPU, en `crates/dryn-ui/tests/images`. Una prueba falla si se ven distintos. `DRYN_UPDATE_IMAGES=1` las escribe de nuevo tras un cambio hecho a propósito.
- Arranque: la CPU dibuja los primeros cuadros mientras la GPU se prepara en otro hilo.
- `dryn-render`: recorte a un rectángulo, en los dos backends.
- `dryn-platform`: una ventana que dibuja solo cuando se le pide, muestra cuadros de la GPU y pasa a la CPU si la GPU falla.

```powershell
cargo run --release -p dryn-cli -- run examples/counter.ds
```

Varios contadores, cada uno un componente con su propio estado: `cargo run --release -p dryn-cli -- run examples/counters`.

Una lista de tareas, con un campo de texto y una lista que se desplaza: `cargo run --release -p dryn-cli -- run examples/tasks.ds`.

Un bloc de notas que abre y guarda archivos de texto: `cargo run --release -p dryn-cli -- run examples/notes.ds`.

El mismo contador escrito en Rust es `cargo run --release -p dryn-ui --example counter`; añade `-- --cpu` para dibujar con la CPU.

## Reglas provisionales

`docs/dscript-spec.md` no las dice; esperan aprobación:

- Si `entry` no nombra un componente, la app es el único `pub component` del archivo. Dos son un error (`E0405`).
- `entry = "main"`, sin componente, sigue siendo válido para un programa de consola.
- La app no puede tener `prop` (`E0409`): nadie le daría un valor.
- Un componente no puede cambiar sus `prop`.
- Un componente conserva su estado mientras se muestre en el mismo sitio. En un `for`, el sitio es su posición: quitar el primer elemento mueve los estados. Una forma de dar una clave a cada uno está **[Abierto]**.
- Si `name` tiene varios idiomas, el título usa el `default` de `[i18n]`.
- `TextField value = text:` siempre muestra `value`. Cada edición ejecuta `on change new:`, y el texto solo se queda si la app lo guarda, como en el ejemplo del Bloc de notas de la especificación. `value` es obligatorio.
- `on change:` puede omitir el nombre del valor nuevo.
- En un `TextField`, los saltos de línea pegados se vuelven espacios, Tab selecciona todo el texto y Enter todavía no hace nada.
- En un `TextArea`, Enter empieza una línea. Tab pasa al siguiente widget en vez de escribir una tabulación, para que el teclado siempre pueda salir.
- `fill = true` ocupa el espacio que queda a lo largo del padre y todo el que hay a lo ancho. Existe en `TextArea` y en los widgets que contienen otros. Sin él ni `height`, un `TextArea` muestra cuatro filas.
- `Color("#2563EB")` es un color: `#` y seis dígitos, escritos en el programa (si no, `E0232`). Por ahora solo `Box` tiene `color` y `radius`. `Color.blue`, que usa la especificación, espera una lista de nombres y sus valores.
- `Box` coloca a sus hijos como una `Column`.
- `Stack` coloca a todos sus hijos con `align` (a lo ancho) y `justify` (de arriba abajo). El último queda encima, y un color oculta al puntero lo que hay detrás.
- `Scroll` solo se mueve arriba y abajo. Es tan alto como su contenido, hasta el espacio que tiene. Si está en su final, la rueda mueve el `Scroll` que lo rodea.
- Cada paso de la rueda mueve 60 píxeles lógicos.
- El cursor de texto no parpadea, así que una app en reposo no dibuja nada.
- Izquierda y Derecha siguen el orden del texto, no el visual, en texto bidireccional (`docs/render-spec.md` tiene el orden visual como propuesta).
- El texto de un botón nunca se parte dentro de una palabra: a su lado, un texto largo cede.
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

La lista de tareas, en una ventana real de 800 x 600 con teclas y clics enviados: 136 MB con la GPU (118 privados) y 0 ms de CPU en 5 s con el cursor en el campo. Una ejecución. `dryn.exe` ocupa 11,6 MB (11,0 MiB).

Escribir en un `TextArea` con 5.000 líneas (270 KB), 100 teclas: 1,1 y 7,2 ms de CPU por tecla, en dos ejecuciones. Solo se recalcula el párrafo que cambia. Esa ventana usa de 158 a 159 MB, por encima de la meta de 150 MB para una app vacía. `dryn.exe` sigue en 11,6 MB.

El bloc de notas con archivos, en una ventana real: cancelar, guardar en un archivo nuevo, abrir otro y abrir uno que no es texto, con los diálogos de Windows. Tras cuatro diálogos usaba de 166 a 167 MB (de 131 a 132 privados), probablemente porque los diálogos cargan partes de Windows, y 0 ms de CPU en 3 s en reposo. Dos ejecuciones. `dryn.exe` ocupa 11,8 MB.

La lista de tareas dentro de un `Scroll`, en una ventana real: de 3 a 6 ms de CPU por cada paso de la rueda con 30 tareas, y 2,6 ms con 1.000 (69 ms antes de conservar la distribución mientras el estado no cambia). De 135 a 137 MB (de 118 a 120 privados) y 0 ms en 3 s en reposo. Tras un cambio del estado se vuelve a distribuir la lista entera.

Lectores de pantalla, con un programa que usa UI Automation, la interfaz de Windows que usa el Narrador, sobre una ventana real: leyó el árbol de la lista de tareas y del bloc de notas, movió el foco, escribió en un campo, seleccionó dos palabras y pulsó un botón, y la app respondió cada vez. 138 MB (118 privados) y 0 ms en 3 s en reposo con el lector conectado. `dryn.exe` ocupa 12,6 MB. **No** se ha probado de oído con el Narrador, ni en Linux ni macOS.

Arranque, desde la creación del proceso hasta el primer cuadro, del Contador y del bloc de notas: **de 175 a 221 ms** en ocho ejecuciones, por debajo de la meta de 300 ms. Antes, esperando a la GPU, eran de 528 a 568 ms. La primera ejecución tras cada compilación tarda unos 400 ms (una ejecución; antes 820 ms), y no se ha medido un arranque recién encendido el ordenador. La GPU toma el relevo entre 550 y 650 ms (una vez, 1,35 s). Mirando la pantalla cada 18 ms, el cambio no parpadea. La memoria en uso es ahora de 143 a 148 MB (de 117 a 120 privados), unos 8 MB más que antes, cerca de la meta de 150 MB. Solo se ha probado en Windows.

## Biblioteca del portapapeles

Copiar y pegar usan `arboard` (MIT o Apache-2.0) sin su soporte de imágenes. No está en el registro 0017 y espera aprobación. La alternativa es código propio para cada sistema, con `unsafe`. En Windows añade dos bibliotecas pequeñas (`clipboard-win` y `error-code`, BSL-1.0).

## Memoria

`docs/render-spec.md` pedía menos de **40 MB** para una app vacía de escritorio. Con la GPU es unas tres veces más. Con la CPU sobra margen. Decidido en el registro 0018: la GPU sigue por defecto y su meta es de 150 MB. El ajuste para elegir la CPU todavía no existe.

## Sin hacer

`let`, `watch` y `view on` en componentes; valores en los eventos de un componente; los textos `t"..."`; un tamaño de letra, que `docs/render-spec.md` no define; `fill` y `fit`. Tras cada evento se vuelve a describir la vista **entera**, y no solo lo que cambió como pide la especificación. Arrastrar la barra de un `Scroll` y moverlo con inercia; probar en Linux y macOS. El texto usa una sola fuente: otras escrituras (japonés, árabe...) salen como cuadros, también cuando las escribe un método de entrada, y los emoji en color no se dibujan.

El bloc de notas no pregunta antes de perder cambios sin guardar, y el diálogo de guardar no añade `.txt`.

Para los lectores de pantalla: el idioma general de la app, cuando un widget no tiene `lang`; anunciar mensajes que aparecen solos, como un error; y el nombre de un `Scroll`.

En un campo de texto: arrastrar la barra de desplazamiento, que solo muestra la posición; doble clic, Mayús y clic, y el menú contextual. El portapapeles del sistema, los atajos con Control y un método de entrada real **no** se han probado en la ventana nueva: las pruebas los cubren solo sin el sistema.

`dryn export` tendrá que incluir la licencia de la fuente. El paso a la CPU cuando la GPU falla **en marcha** está escrito pero no se ha probado.
