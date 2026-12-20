<!-- source: docs/reports/m1-p4-access.md | hash: bca296dbc5e93594 -->

# Informe M1: P4, árbol semántico leído por tecnología de asistencia

Estado: **verificado en parte.** El árbol se lee bien a través de Windows UI Automation (la API que usan Narrador y NVDA).
Narrador en sí **no** se ejecutó: nadie escuchó la voz. Código: `prototypes/p4-access/` (desechable).
Crates: `accesskit` 0.25.2 (MIT/Apache-2.0), `accesskit_winit` 0.34.3 (Apache-2.0), `winit` 0.30.13, `cosmic-text`, `softbuffer`.

## Qué se construyó

Una ventana con un encabezado, tres etiquetas (inglés, español y japonés, cada una con su `lang`), un botón con descripción, una casilla, un campo de texto obligatorio y una
línea de estado en vivo. Tab mueve el foco, Espacio y Enter activan. El árbol se construye desde nuestro propio estado y se envía con `update_if_active` tras cada cambio.
El adaptador se crea con la ventana oculta, como exige el crate.

## Resultados (leídos con un cliente de UI Automation desde PowerShell)

| Prueba | Resultado |
|---|---|
| Roles | Window, Text (encabezado y etiquetas), Button, CheckBox, Edit: todos correctos |
| Nombres y límites | Correctos, incluido el texto en japonés y español |
| Idioma (`lang`) | **Funciona**: cultura `en`, `es`, `ja` en cada etiqueta |
| Estado de la casilla | Off, y luego On tras activarla por UI Automation |
| Campo obligatorio | `IsRequiredForForm` verdadero |
| Valor del campo de texto | Escribir `Ana` con teclas reales se ve como el valor del Edit |
| Acciones desde el lector | Invoke en el botón dos veces cambió la etiqueta a "Saved 2 times"; Toggle cambió la casilla |
| Foco, desde la app (tecla Tab) | El foco pasó de Save a la casilla y al campo; UI Automation informó cada cambio |
| Foco, desde el lector (`SetFocus`) | La app movió su propio foco; los eventos de cambio de foco llegaron en orden |
| Costo | Ventana con el adaptador: 22 MB de memoria de trabajo (igual que P2, sin sobrecosto visible). No se midió por separado |

## Sin verificar

- **La voz de Narrador o NVDA.** Todo lo anterior es el árbol que consumen los lectores; no se escuchó si Narrador anuncia bien rol, etiqueta, estado e idioma.
  Xarvox puede comprobarlo en dos minutos: `Win` + `Ctrl` + `Enter` inicia Narrador, luego ejecuta `p4-access.exe` y pulsa `Tab`.
- **Descripción del botón y región en vivo.** La descripción se fijó (`set_description`) y la línea de estado es `Live::Polite`, pero el cliente .NET de UI Automation
  no tiene propiedad para ninguna, así que no se leyeron de vuelta. Necesitan Narrador, Accessibility Insights o un cliente COM.
- Selección de texto y cursor expuestos a los lectores (necesario para el campo de texto de P2), acciones personalizadas, tablas y listas (lista de P5) y anuncios de la composición de IME.
- Adaptadores de Linux, macOS, Android e iOS (la misma familia de crates los tiene; ninguno se ejecutó).
- Orden de lectura con texto bidireccional y de varios idiomas.

## Hallazgos para el motor

- AccessKit expresó todos los roles necesarios hasta ahora. El criterio de fallo ("no puede expresar un rol necesario") no ocurrió.
- El árbol debe reconstruirse en cada cambio de estado. Con `update_if_active` es barato aquí (8 nodos); para listas grandes hay que usar la
  actualización incremental (solo nodos cambiados), lo que encaja con la lista virtualizada de P5.
- `accesskit_winit` necesita la ventana creada oculta, y su evento llega por un proxy del bucle de eventos. El crate `dryn-platform` debe encargarse de esto.
- `lang` por nodo se traduce directamente a la cultura de UI Automation, lo que respalda la regla de render-spec de que cada widget declara su idioma.

## Conclusión

Ningún cambio en un punto **[Decidido]**. AccessKit es viable como puente en Windows. P4 sigue abierto hasta que alguien escuche con Narrador.
