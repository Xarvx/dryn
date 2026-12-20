<!-- source: docs/reports/m1-m3-video.md | hash: 9f7e177602f538d9 -->

# Informe M1: M-3, vídeo H.264 como textura de GPU en escritorio

Estado: **superado en Windows con un vídeo sintético. La sincronización A/V, el material real, 4K, el desplazamiento (seek) y mostrar en una ventana no están probados.**
Código: `prototypes/m3-video/` (desechable). Máquina: Windows 10, Intel i7 de 7.ª generación, Intel HD 630 y NVIDIA GTX 1060, build release.
Crates: `windows` 0.62.2 (MIT/Apache-2.0; la misma versión que usa `wgpu-hal` 31.0.1, así que los tipos se comparten), `wgpu` 31.0.1, `image` (solo para guardar un PNG de comprobación).
Sin FFmpeg, sin GStreamer y sin biblioteca de H.264 por software: el decodificador es el que trae Windows (Media Foundation).

## Hallazgo clave

**`wgpu` puede usar un fotograma de vídeo decodificado por hardware sin ninguna copia en CPU**, mediante su backend de Direct3D 12 y una textura compartida. No falta nada en `wgpu`:
`wgpu::hal::dx12::Device::texture_from_raw` más `Device::create_texture_from_hal` envuelven un `ID3D12Resource` existente. El criterio de fallo
("`wgpu` no puede importar texturas externas") no ocurrió en Windows.

Por cada fotograma, todo se queda en la GPU:

1. El Source Reader de Media Foundation decodifica con DXVA y devuelve una textura de Direct3D 11 (`IMFDXGIBuffer`). Ningún fotograma estuvo en memoria del sistema (600 de 600 fotogramas).
2. La textura del decodificador es NV12 y no se puede enlazar como recurso de shader (flags de enlace `0x600`: decodificador y codificador de vídeo). Un **procesador de vídeo** de Direct3D 11 la convierte a BGRA en la GPU hacia una textura compartida.
3. Esa textura se comparte con el dispositivo Direct3D 12 de `wgpu` (handle NT, `OpenSharedHandle`) y se envuelve como `wgpu::Texture`. Se crea una vez, no por fotograma.
4. Una **valla (fence) compartida** ordena las dos APIs en la GPU: Direct3D 11 señala tras la copia, y `ID3D12CommandQueue::Wait` en la propia cola de `wgpu` espera. La CPU nunca se bloquea.
5. Un shader normal de `wgpu` muestrea la textura. Solo se leyeron píxeles en cuatro fotogramas, para verificar el contenido.

El paso extra de GPU (NV12 a BGRA) tiene un costo, pero además hace la conversión de color, así que no hace falta un shader NV12 propio.

## Resultados (1920x1080, 30 fps, 600 fotogramas, H.264 a 8 Mbps generado con el codificador del sistema)

| Prueba | Fotogramas | Uso de CPU (a 30 fps, 20 s) | Notas |
|---|---|---|---|
| Solo decodificar, Intel HD 630 (adaptador por defecto), fotogramas como texturas | 600 de 600 texturas | **0,3 % de un núcleo** | Fotogramas en CPU: 0 |
| Solo decodificar, GTX 1060 | 600 de 600 texturas | 0,8 % de un núcleo | |
| Ruta completa hacia `wgpu` y shader, GTX 1060 | 600 | **1,3 % de un núcleo (0,2 % de toda la CPU)** | 0,27 ms de CPU por fotograma para grabar y enviar |
| Ruta completa hacia `wgpu` y shader, Intel HD 630 | 600 | 4,6 % de un núcleo (0,6 % de toda la CPU) | 0,26 ms de CPU por fotograma |
| Decodificación por software (control: DXVA desactivado) | 600 en memoria del sistema | 40,8 % de un núcleo (5,1 % de toda la CPU) | 8,1 s de CPU por 20 s de vídeo |

El criterio era "CPU por debajo del 15 %". Todas las pruebas por hardware quedan muy por debajo. La decodificación por software de este clip también queda por debajo del 15 % de toda la CPU, pero
cuesta 30 veces más que la ruta por hardware y necesita fotogramas en memoria del sistema; crecería rápido con 4K o tasas de bits mayores.

Rendimiento sin pausas (qué tan rápido puede ir la tubería): unos 270 fotogramas por segundo hacia `wgpu` en cualquiera de las dos GPU (solo decodificar: unos 1 040 fps en la GPU Intel y 266 en la NVIDIA),
así que un decodificador tiene mucho margen para un feed que precarga el siguiente vídeo (M-6).

Corrección: la textura importada cambió de un fotograma a otro (sumas de píxeles muestreados 892 051, 898 423, 896 625 y 883 477 en los fotogramas 1, 100, 101 y 300) y un fotograma guardado muestra
el degradado diagonal y las barras generados, con crominancia correcta. También fue correcto en las dos GPU. El PNG guardado está en el directorio temporal, no en el repositorio.

Ritmo: los fotogramas se temporizan contra las marcas de tiempo del contenedor con una espera. Dos fotogramas llegaron más de 8 ms tarde (el peor, 49 ms), lo que coincide con los fotogramas donde la prueba
se detuvo a leer píxeles, más el arranque; en régimen estable fue puntual. No se aisló más.

## Sin probar (importante)

- **Sincronización A/V.** No hay audio ni en el archivo de prueba ni en el reproductor. Media Foundation da marcas de tiempo, así que el plan es atar el vídeo al reloj del audio (el dispositivo de M-1), pero no se construyó.
- **Material real.** El clip es sintético (degradado y barras), fácil de decodificar. El vídeo real con movimiento rápido y fotogramas B usará más el decodificador. No se usaron los vídeos del usuario.
- **4K, HEVC, VP9 y AV1.** El soporte depende de la GPU y de los paquetes de códecs de Windows (HEVC y AV1 muchas veces no están instalados).
- Desplazamiento (seek), repetición, pausa, tasa de fotogramas variable, metadatos de rotación y vídeos que cambian de tamaño.
- Mostrar fotogramas en una ventana con swapchain (la prueba dibujó fuera de pantalla). Se espera que esa ruta, la presentación normal de `wgpu`, funcione.
- Varios vídeos a la vez (un feed con precarga) y fugas del decodificador tras muchos ciclos de abrir y cerrar.
- Límites del decodificador por hardware: el número de sesiones DXVA simultáneas varía según la GPU, y algunos controladores vuelven a software sin avisar.
- El backend Vulkan por defecto de `wgpu`: esta ruta necesita el backend de Direct3D 12. Un motor en Vulkan sobre Windows no la usaría (Vulkan tiene su propia importación de memoria externa).
- Linux (GStreamer con VA-API o DMA-BUF), macOS (VideoToolbox con IOSurface), Android (MediaCodec con `SurfaceTexture` o `AHardwareBuffer`) e iOS: solo se construyó la ruta de Windows. Aquí no hay máquina Linux.

## Hallazgos para el motor

- Usar el **backend de Direct3D 12 de `wgpu` en Windows** cuando haya un vídeo. Usar `texture_from_raw` es `unsafe` y ata `dryn-media` a la misma versión del crate `windows` que `wgpu-hal`.
  Debe fijarse y comprobarse en cada actualización de `wgpu`.
- `dryn-media` necesita una interfaz de textura externa que sea del renderizador (como ya dice la spec de servicios): `dryn-media` produce una textura de plataforma y una valla, `dryn-render` la envuelve.
- Decodificar primero con el decodificador del sistema. No hizo falta ninguna biblioteca de códecs, lo que también evita las dudas de patentes y licencia de H.264 de incluir una (ver la sección de códecs de `docs/services-spec.md`).
- El decodificador por hardware está en la GPU elegida para el dispositivo Direct3D 11. Debe ser el mismo adaptador que el de `wgpu`, encontrado por el LUID del adaptador; si no, la textura compartida no se abre.
- `wgpu` elige la GPU Intel por defecto en esta máquina (ver el informe de P1). El vídeo funcionó en las dos, pero el consumo y la velocidad serán distintos.

## Conclusión

Ningún cambio en un punto **[Decidido]**. El **[Riesgo]** de la textura externa se reduce en Windows: funciona, con cero copias de fotogramas en CPU y cerca del 1 % de un núcleo a 1080p30.
Sigue abierto: sincronización A/V, material real y las otras cuatro plataformas. Actualizar la sección 6 de `docs/services-spec.md` con la ruta de Windows de arriba cuando Xarvox apruebe el informe.
