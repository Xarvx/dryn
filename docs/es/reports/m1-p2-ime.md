<!-- source: docs/reports/m1-p2-ime.md | hash: 894d74c635ccdda0 -->

# Informe M1: P2, campo de texto con IME (superado en parte)

Estado: **probado a mano: la composición y la conversión a kanji pasan; el movimiento del cursor bidireccional falla.** Código: `prototypes/p2-ime/` (desechable).
Crates: `cosmic-text` 0.19.0 (shaping, diseño bidireccional, emoji en color), `winit` 0.30.13 (ventana, eventos de IME),
`softbuffer` 0.4.8, `unicode-segmentation`. Todas las licencias están en la lista permitida (confirmar con `cargo deny` antes de cerrar).

## Qué es el prototipo

Un campo de texto de una línea. Maneja cursor, selección (Shift con flechas, arrastre con el ratón, Ctrl+A), Retroceso y Suprimir por grupo
de grafemas, Inicio y Fin, y la composición de IME: el texto en composición se dibuja en línea con un subrayado, se dibuja el cursor del IME dentro de él
y la ventana de candidatos del sistema se coloca en el cursor con `set_ime_cursor_area`. Cada evento de teclado y de IME se escribe en
`ime-events.log` en la carpeta desde donde se ejecuta el programa, y se muestra en pantalla.

## Cómo ejecutarlo

```powershell
cd prototypes\p2-ime
.\target\release\p2-ime.exe
```

`Esc` lo cierra. Si falta el archivo, ejecuta antes `cargo build --release` en esa carpeta.

## Prueba manual (unos 5 minutos)

El IME japonés está instalado: cambia con `Win` + `Espacio` hasta que la barra de tareas muestre "あ".
Si muestra "A", pulsa `Alt` + `` ` `` para activar el hiragana. Haz clic primero dentro del campo blanco.

| # | Haz esto | Esperado | Anota lo que ves |
|---|---|---|---|
| 1 | Escribe `nihongo` (sin pulsar Enter) | Hiragana subrayado "にほんご" en el campo; una ventana de candidatos junto al cursor | ¿La ventana de candidatos queda justo bajo el texto? |
| 2 | Pulsa `Espacio` dos veces y luego `Enter` | Los candidatos cambian y se confirma 日本語 sin subrayado | |
| 3 | Escribe `watashi` y pulsa las flechas `Izquierda` o `Derecha` durante la composición | El cursor se mueve dentro de la composición, o lo gestiona el IME | |
| 4 | Escribe `kyou`; `Esc` cerraría la app, así que pulsa `Retroceso` hasta vaciarlo | La composición se borra y no se confirma nada | |
| 5 | Pulsa `F1` (muestra: hebreo, árabe, japonés, emoji) | Todo se ve con las formas correctas; hebreo y árabe se leen de derecha a izquierda | ¿Las letras se ven unidas (árabe) y en el orden correcto? |
| 6 | Haz clic en medio de la muestra y pulsa `Izquierda` y `Derecha` | El cursor se mueve; fíjate en qué pasa junto a las palabras de derecha a izquierda | ¿El cursor salta o se mueve en el sentido contrario? |
| 7 | Selecciona una parte con `Shift` + flechas, escribe `kana` y mira el subrayado | La selección se reemplaza al empezar la composición | |
| 8 | Cambia la distribución a inglés (`Win` + `Espacio`) y escribe `abc` | Aparecen las letras y el registro muestra eventos `KEY` con texto | |
| 9 | Panel de emojis de Windows: pulsa `Win` + `.` y elige un emoji | El emoji se inserta, en color | |
| 10 | Mueve la ventana al segundo monitor o cambia su tamaño y vuelve a componer | La ventana de candidatos sigue al cursor | |

Después no me mandes nada más que "listo": el archivo `ime-events.log` lo leo yo desde el disco y rellenaré los resultados de abajo.

## Resultados

Prueba manual de Xarvox el 2026-12-22, Windows 10, IME japonés de Microsoft, más el registro de eventos.

| Prueba | Resultado |
|---|---|
| Eventos de composición (japonés) | Correctos: `Enabled`, `Preedit` con cursor, `Commit`, `Disabled`, en orden. Kana compuesto y confirmado (にほんご, かな). Nada perdido ni duplicado en el registro |
| Posición de la ventana de candidatos | Debajo del texto (visto por Xarvox) |
| Conversión de kana a kanji (`Espacio`) | Funciona: にほんご pasó a 日本語 en la composición y se confirmó (segunda ejecución) |
| Emoji (panel de Windows) | Llega por el IME como `Preedit` y `Commit`, incluidas secuencias con unión de ancho cero |
| Forma del árabe | Letras unidas (visto por Xarvox) |
| Cursor con texto de derecha a izquierda | **Falla como se esperaba**: las flechas se mueven en sentido contrario en árabe, y a veces el cursor salta en el límite entre japonés y árabe |
| Duplicados o parpadeo | No se vieron |

## Hallazgos para el motor

- El IME informa el segmento que se está convirtiendo como un rango de la composición (`cursor=(0, 9)`). El prototipo solo dibuja un cursor al inicio; `dryn-text` debe **resaltar ese segmento**.
- `dryn-text` necesita **movimiento visual del cursor** para texto bidireccional. El orden lógico (por grafemas) usado aquí no es aceptable.
- En modo japonés, `Espacio` sin composición confirma un espacio ideográfico (U+3000). Los widgets no deben tratar los eventos de la tecla `Espacio` como la única fuente de espacios.

## Límites conocidos de este prototipo (no son hallazgos)

- Izquierda y Derecha se mueven en orden lógico (grupos de grafemas), no en orden visual, así que con hebreo o árabe el cursor puede ir contra las flechas.
  El movimiento visual con texto bidireccional es parte de lo que P2 debe medir.
- Sin portapapeles, sin deshacer, sin varias líneas, sin desplazamiento de texto largo.
- La x del cursor se calcula con el primer glifo que cubre el índice de bytes; los grupos formados por varios glifos pueden colocarlo algo desviado.
- El IME de Linux, el IME chino y los teclados móviles no se cubren (el plan pide un IME de Linux; aquí no hay máquina Linux).
