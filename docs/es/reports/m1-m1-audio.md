<!-- source: docs/reports/m1-m1-audio.md | hash: 687f97df11eed861 -->

# Informe M1: M-1, reproducir MP3 y WAV en escritorio con baja latencia

Estado: **superado** (después se añadió un MP3 real; el modo de baja latencia y otras plataformas no están probados).
Código: `prototypes/m1-audio/` (desechable). Máquina: Windows 10, dispositivo de salida por defecto, WASAPI en modo compartido.
Crates: `cpal` 0.18.2 (Apache-2.0) para la salida; `symphonia` 0.6.1 (**MPL-2.0**) para decodificar, usado según el registro 0006
(solo experimentos).

## Resultados

| Criterio | Objetivo | Resultado |
|---|---|---|
| Dos formatos suenan por una salida multiplataforma | WAV y MP3 | El WAV (16 bits estéreo, 44,1 kHz, un tono senoidal) sonó y se remuestreó a la frecuencia del dispositivo (48 kHz). El MP3 se decodificó y sonó, primero con un archivo sintético y luego con una canción real de 192 kbps (ver abajo) |
| Latencia de salida documentada | documentada | De la llamada a la reproducción: **24 a 32 ms** (media 24,0 ms en la ejecución final, máximo 32,4 ms). El dispositivo informa un búfer fijo de 480 fotogramas (10 ms a 48 kHz); la latencia es de unos tres búferes. La petición de búfer fijo de 128 fotogramas a `cpal` fue aceptada sin efecto: el búfer siguió en 480 |
| Sin cortes en 10 minutos | 0 | **0 cortes** en 600 s (60 009 llamadas, la llamada más larga 0,11 ms) con un búfer circular sin bloqueos entre el hilo decodificador y la llamada de audio |
| Fallo: latencia por encima de unos 50 ms sin forma de ajustarla | | No se dio (unos 30 ms), pero el ajuste no funcionó en modo compartido |

### La primera ejecución de 10 minutos tuvo 2 cortes

Con una `Mutex<VecDeque>` entre el hilo decodificador y la llamada de audio, la llamada usaba `try_lock` y dio
2 cortes en 10 minutos. La causa es la contención del candado, no la falta de datos (la cola tenía 0,5 s). Cambiarla por un búfer circular
sin bloqueos de un productor y un consumidor (atómicos) dio 0 en una segunda ejecución de 10 minutos. **Regla para el motor: la llamada de audio nunca debe bloquear ni reservar memoria.**

## MP3 real (añadido cuando Xarvox aportó un archivo)

Una canción de 3 min 36 s, 5,2 MB (unos 192 kbps), leída del disco de Xarvox y no copiada al repositorio.

- Detectada y decodificada sin errores: 48 kHz, estéreo, 10 369 289 fotogramas = 216,03 s, que coincide con la tasa de bits y el tamaño.
- Archivo completo decodificado en **0,38 s, 564 veces más rápido que el tiempo real**. Ninguna muestra no finita. Pico 1,069 (100 muestras por encima de 1,0,
  normal en decodificación con pérdida; la etapa de salida debe recortar), RMS 0,18.
- Reproducida 20 s por la misma salida: 0 cortes, latencia media 31,7 ms, llamada más larga 0,12 ms. La calidad de escucha
  no la juzgó una persona aquí.
- Las etiquetas ID3 se saltaron sin problema. Sin cubrir: búsqueda, variantes VBR y reproducción sin pausas entre pistas.

## Lo que no se probó

- El MP3 sintético se queda como archivo de prueba de regresión: 192 fotogramas MPEG-1 Capa III válidos de silencio hechos a mano.
- **Modo de baja latencia.** El modo exclusivo de WASAPI (y ASIO) pueden dar unos pocos milisegundos, pero `cpal` 0.18 no lo ofreció aquí y el dispositivo por defecto
  informó un único tamaño de búfer. Una latencia por debajo de unos 20 ms en Windows puede necesitar otro camino. Linux (ALSA, PulseAudio, PipeWire),
  macOS, Android e iOS no se probaron.
- Búsqueda, pausa, volumen, varios sonidos a la vez (mezcla) y efectos de sonido con arranque rápido.
- El remuestreo es interpolación lineal, suficiente para una prueba, no para música. Hace falta un remuestreador adecuado.
- Solo se manejan dispositivos de salida `f32`.

## Licencia y tamaño de `symphonia`

- Los 12 crates `symphonia-*` son MPL-2.0; todos los demás crates del árbol (incluido `cpal`) están en la lista permitida.
- MPL-2.0 es copyleft a nivel de archivo: si Dryn solo usa los crates sin modificar, debe conservar el aviso y ofrecer el código de esos archivos
  (se cumple listándolos en el archivo de licencias de terceros que `dryn export` ya añade). Modificar un archivo de `symphonia` obligaría a publicar ese archivo.
  Enlazar estáticamente en un binario cerrado está permitido, lo que encaja con la licencia zlib de Dryn. Es un resumen, no asesoría legal.
- El binario del reproductor pesa 2,7 MB en release sin ajustar el tamaño (cpal, symphonia WAV, MP3 y PCM). El presupuesto real de tamaño es para más adelante.
- Alternativas que cita `docs/services-spec.md`: primero los decodificadores del sistema (Media Foundation, AVFoundation, MediaCodec). No se probaron.

## Conclusión

Ningún cambio en un punto **[Decidido]**. Un camino en Rust puro (`cpal` más `symphonia`) funciona con muy poco uso de CPU (la llamada más larga, 0,11 ms).
Decisión abierta para Xarvox, antes de M10: usar `symphonia` en el producto (aceptando MPL-2.0 por archivo) o solo decodificadores del sistema.
Las medidas para esa decisión aún necesitan un formato con pérdida en móvil y una ejecución en Linux y otra en macOS.
