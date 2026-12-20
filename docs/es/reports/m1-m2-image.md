<!-- source: docs/reports/m1-m2-image.md | hash: d24cc595721e75d1 -->

# Informe M1: M-2, decodificar y mostrar una imagen grande, reducida, fuera del hilo de la interfaz

Estado: **superado para JPEG base. JPEG progresivo, PNG, GIF y orientación EXIF no están probados.**
Código: `prototypes/m2-image/` (desechable). Máquina: Windows 10, Intel i7 de 7.ª generación (4 núcleos, 8 hilos). Build release.
Crates: `zune-jpeg` 0.5.17 (MIT/Apache-2.0/Zlib) con `zune-core` 0.5, `image` 0.25.10 (solo para generar el archivo de prueba). Licencias: `cargo deny` ok.

## Hallazgo clave

`zune-jpeg` 0.5.17 decodifica JPEG con una **IDCT reducida** (`JpegDecoder::decode_scaled_into` con un `JpegScale` de 1/8 hasta 7/8 del tamaño).
El decodificador produce directamente la imagen pequeña en vez de decodificar la imagen completa y reducirla. Esto es lo que preguntaba el criterio
de fallo ("no puede reducir mientras decodifica"), y sí puede. La escala se elige como la razón más pequeña que aún cubre el ancho pedido.

## Resultados

Archivo de prueba: un JPEG generado de 10 000 x 7 500 (75 megapíxeles, 12,1 MB, calidad 85). Decodificado por completo ocupa 225 MB.
La memoria es el pico de bytes reservados durante la decodificación, contado con un envoltorio del asignador (no incluye leer los 12 MB del archivo).

| Ancho pedido | Tamaño decodificado | Tiempo | Pico de memoria extra |
|---|---|---|---|
| decodificación completa (referencia) | 10000 x 7500 | 0,32 s | 225,5 MB |
| 800 px (escala 1/8) | 1250 x 938 | 0,29 s | **11,1 MB** |
| 1600 px (escala 1/4) | 2500 x 1875 | 0,37 s | 42,7 MB |
| 5000 px (escala 1/2) | 5000 x 3750 | 0,72 s | 169,4 MB |

- A 1/8 el pico es **el 5 % de la decodificación completa**, como pide el criterio ("muy por debajo del tamaño decodificado completo"). El pico es unas tres veces el resultado
  (planos internos más la salida convertida). A 1/2 el ahorro es pequeño, así que los tamaños muy grandes siguen costando memoria.
- El tiempo de decodificación apenas baja a 1/8 (0,29 s frente a 0,32 s): el coste es la decodificación entrópica de todo el archivo, así que reducir ahorra memoria, no mucho tiempo.
- `zune-jpeg` documenta que la salida escalada se guarda como fotograma completo, no es una API de líneas con memoria acotada. Una decodificación en flujo de verdad con poca memoria necesitaría la API de
  líneas con nuestra propia reducción; no se probó.

### Hilo de la interfaz

Un hilo de interfaz simulado late cada milisegundo, recoge las imágenes terminadas y duerme, mientras hilos de trabajo decodifican versiones de 400 a 700 px del archivo grande.
Esto mide cuánto molesta la decodificación al hilo de la interfaz, no trabajo real de interfaz.

| Hilos de trabajo | Decodificaciones | Hueco entre latidos p50 / p99 / máx | Latidos de más de 5 ms |
|---|---|---|---|
| 1 | 1 | 1,53 / 2,25 / 2,30 ms | 0 |
| 2 | 40 | 1,53 / 2,09 / 2,71 ms | 0 |
| 6 | 60 | 1,87 / 2,40 / 3,55 ms | 0 |

La espera de 1 ms tiene unos 0,5 ms de sobrecarga del sistema operativo, así que un hueco de unos 1,5 ms es la base. Incluso con 6 hilos en una CPU de 8 hilos el
mayor hueco fue 3,55 ms, por debajo del objetivo de 4 ms. Pasar una imagen terminada a la interfaz es mover un búfer (sin copia), y subirla a la GPU es otro coste
que no se midió.

### Caché con presupuesto de memoria

Una caché LRU con clave de texto guarda imágenes decodificadas hasta un presupuesto de bytes (8 MB en la prueba) y expulsa las menos usadas recientemente; una imagen mayor
que todo el presupuesto no se guarda. Tras 100 decodificaciones guardaba 2 imágenes y 7,0 MB, nunca más que el presupuesto.

## Sin probar

- **JPEG progresivo** (el camino reducido puede rechazarlo o tratarlo distinto), CMYK, JPEG de 12 bits y con codificación aritmética; archivos corruptos (el decodificador tiene un gancho de cancelación que no se usó).
- **PNG, GIF, WebP y otros formatos**, que no tienen decodificación reducida: un PNG grande necesita decodificación completa o un decodificador de filas en flujo. Punto abierto para la spec de servicios.
- Orientación EXIF (fotos de móvil) y perfiles de color.
- Cancelar una decodificación cuando la imagen sale de la vista (el gancho existe), prioridades y evitar peticiones idénticas duplicadas.
- Subida real a la GPU y la calidad de las imágenes de IDCT reducida frente a un filtro de remuestreo adecuado.
- La velocidad de decodificación (240 MP/s aquí) depende del contenido; un degradado generado es fácil de decodificar. Las fotos serán más lentas.
- Android e iOS: los decodificadores del sistema (`BitmapFactory` con `inSampleSize`, miniaturas de ImageIO) son la vía habitual allí.

## Conclusión

Ningún cambio en un punto **[Decidido]**. El decodificador reducido da un pico 20 veces menor a 1/8 y mantiene un hilo de interfaz simulado dentro del objetivo de 4 ms. Añadir a `docs/services-spec.md`:
decodificar las imágenes al tamaño con que se muestran, en un grupo de trabajadores, con una caché con presupuesto de bytes y un gancho de cancelación.
