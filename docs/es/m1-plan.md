<!-- source: docs/m1-plan.md | hash: ca16f6fc98db8fe2 -->

# Plan de M1: prototipos de riesgo (borrador 0.1)

Ruta en el repositorio: `docs/m1-plan.md`.

> Estado: **propuesta, a la espera de la aprobación de Xarvox.** No ha empezado ningún prototipo.
> Los tamaños son relativos: **S** (pequeño), **M** (mediano), **L** (grande).
> Los datos de los crates se leyeron de la API de crates.io el 2026-12-20 (versión, última actualización, licencia).
> Es una foto del momento. Revisa docs.rs y el repositorio de cada crate antes de depender de él.
> Los candidatos no son decisiones. Las elecciones finales salen de los informes de los prototipos.

---

## 1. Cómo funcionan los prototipos

- Cada prototipo vive en `prototypes/<id>/` (fuera del workspace principal) y es desechable.
- Cada uno termina con un informe en `docs/reports/m1-<id>.md`: **funciona**, **falla** o **funciona con cambios**.
- Los criterios de éxito y de fallo son medibles. Un prototipo que no cumple un criterio
  activa el Plan B de `docs/roadmap.md`, sección 5.
- Un prototipo puede usar dependencias con libertad **para el experimento**, pero la política de licencias
  (`CLAUDE.md`, "Propietario y licencia") aplica a todo lo que pueda llegar al producto.

## 2. Hallazgos de licencias para revisar primero

| Crate | Licencia | Problema |
|---|---|---|
| `symphonia` (decodificación de audio, M-1) | MPL-2.0 | No está en la lista permitida. Necesita aprobación de Xarvox |
| `ffmpeg-next` (vídeo, M-3) | WTFPL | No está en la lista permitida, y envuelve FFmpeg (LGPL o GPL según la compilación). Evítalo |
| `zstd` | BSD-3-Clause | Permitida. Enlaza `libzstd` en C (verificar) |
| `blake3` | CC0-1.0 o Apache-2.0 | Permitida |
| `wgpu`, `winit`, `taffy`, `fontdb` | MIT, Apache-2.0 | Permitidas |
| `ciborium` | Apache-2.0 | Permitida, pero su última actualización es de 2024-01 (sin mantenimiento reciente). Revisa alternativas |
| `rustybuzz` | MIT | Permitida, pero su última actualización es de 2024-11. `parley` y `cosmic-text` pueden reemplazarla |

Decisión que necesito de Xarvox: ¿puede un prototipo usar `symphonia` (MPL-2.0) solo para el experimento?
El producto usaría primero los decodificadores del sistema (`services-spec.md`, principio 1).

## 3. Render y texto (P1 a P6)

### P1: ventana con rectángulos y texto, GPU y CPU **[M]**

- **Objetivo:** una escena con rectángulos redondeados y texto, dibujada por el backend GPU y por el backend CPU.
- **Éxito:** ambos backends dibujan la misma escena; la salida CPU es idéntica byte a byte entre dos ejecuciones
  y entre Linux y Windows; la salida GPU es visualmente parecida dentro de una tolerancia documentada;
  cae al CPU si la GPU no inicia.
- **Fallo:** la salida CPU difiere entre ejecuciones o plataformas; no hay respaldo utilizable.
- **Candidatos:** ventana `winit` 0.30.13 (Apache-2.0); GPU `wgpu` 31.0.1 (MIT/Apache-2.0);
  CPU `tiny-skia` 0.12.0 (BSD-3-Clause, actualizado 2026-02); texto `cosmic-text` 0.19.0
  (MIT/Apache-2.0) o `parley` 0.14.0 (Apache-2.0/MIT) con `swash` 0.2.11 o `fontdue` 0.9.5.
- **Necesita de Xarvox:** el equipo de desarrollo (sistema y GPU). Confirmar que Windows y Linux son los primeros destinos.

### P2: campo de texto con IME **[L]**

- **Objetivo:** cursor, selección y composición IME en un campo de texto sobre los candidatos de `dryn-text`.
- **Éxito:** la composición funciona para japonés y chino en Windows (y un IME de Linux);
  la entrada de emojis funciona; cursor y selección siguen correctos con texto bidireccional.
- **Fallo:** se pierden o se colocan mal los eventos de composición; la ventana de candidatos aparece en mala posición.
- **Candidatos:** eventos IME de `winit` 0.30.13; `cosmic-text` o `parley` para edición y diseño.
- **Necesita de Xarvox:** un Windows con IME de japonés o chino instalado (se puede agregar en ajustes).

### P3: la misma escena en Android con teclado en pantalla **[L]**

- **Objetivo:** P1 y un campo de texto corriendo en Android, con teclado en pantalla.
- **Éxito:** la escena se dibuja a 60 fps en un dispositivo de gama media; el teclado abre y cierra; llega el texto
  escrito y compuesto; la rotación conserva el estado.
- **Fallo:** la entrada de teclado o la composición son inutilizables con la biblioteca de ventanas.
- **Candidatos:** `android-activity` 0.6.2 (MIT/Apache-2.0) con `winit`; `jni` 0.22.5 para el pegamento.
- **Necesita de Xarvox:** un teléfono Android (idealmente de gama media o baja) y depuración por USB.
  Para este prototipo hacen falta el NDK y el SDK de Android en el equipo de desarrollo.

### P4: árbol semántico leído por un lector de pantalla **[M]**

- **Objetivo:** exponer un árbol semántico pequeño (botón, texto, campo de texto) a un lector de pantalla real.
- **Éxito:** Narrator o NVDA en Windows anuncia rol, etiqueta, estado y `lang`; los cambios de foco se anuncian.
- **Fallo:** el puente no puede expresar un rol necesario o el lector ignora el árbol.
- **Candidatos:** `accesskit` 0.25.2 (MIT/Apache-2.0) con `accesskit_winit` 0.34.3 (Apache-2.0).
- **Necesita de Xarvox:** Windows (Narrator viene incluido). NVDA es gratuito y opcional.

### P5: lista virtualizada de 100 000 elementos **[M]**

- **Objetivo:** una lista donde solo existen los elementos visibles, con desplazamiento a 60 fps.
- **Éxito:** 60 fps estables en release; la memoria crece con los elementos visibles, no con el total;
  saltar a un índice es instantáneo; el diseño recalcula solo el rango afectado.
- **Fallo:** tiempo de fotograma mayor de 16 ms al desplazar, o memoria proporcional a la cantidad de elementos.
- **Candidatos:** `taffy` 0.17.0 (MIT) tras una interfaz propia, o un diseño de lista propio y simple.

### P6: CPU en reposo y memoria base **[S]**

- **Objetivo:** medir una app quieta construida con P1 y P5.
- **Éxito:** cero fotogramas y ~0 % de CPU en reposo (ver `render-spec.md`, sección 13);
  memoria base menor de 40 MB en escritorio; arranque en frío menor de 300 ms.
- **Fallo:** cualquier bucle de redibujo continuo o despertares por temporizador en reposo.
- **Candidatos:** ninguno (es medición). Usa `criterion` 0.8.2 (Apache-2.0/MIT) para tiempos repetibles.

## 4. Empaquetado (S1 a S4)

### S1: manifiesto de Android y firma de APK en Rust puro **[L]**

- **Objetivo:** generar un `AndroidManifest.xml` binario, inyectar un archivo, alinear y firmar un APK sin Java ni SDK de Android.
- **Éxito:** un APK construido así se instala y arranca en un dispositivo real; la firma v2 o v3 se verifica
  (comprobada una vez con el verificador de Google, una herramienta externa, solo para confirmar que es correcta);
  la salida es idéntica byte a byte entre dos ejecuciones.
- **Fallo:** el dispositivo rechaza el paquete, o la firma exige una herramienta externa.
- **Candidatos:** `zip` 9.10.0 (MIT); `apksig` 0.4.0 (MIT, 2025-12, solo ~16 mil descargas: inmaduro);
  `axmldecoder` 0.5.0 (lee AXML, última actualización 2023); `rcgen` 0.14.12 para un certificado de depuración;
  `sha2` 0.11.3. Escribir AXML probablemente exija código propio. Verifica antes de depender de alguno.
- **Necesita de Xarvox:** el mismo teléfono Android de P3.

### S2: inyectar un payload en un `.exe` y parchear icono y metadatos **[M]**

- **Objetivo:** agregar un overlay `.dpk` y parchear el icono y la información de versión de un ejecutable de Windows.
- **Éxito:** el ejecutable sigue funcionando; lee su overlay con la cola; el icono y los recursos de versión
  se ven en el Explorador; la salida es determinista.
- **Fallo:** un antivirus marca el resultado en una prueba básica, o el parche de recursos corrompe el archivo.
- **Candidatos:** `editpe` 0.2.4 (BSD-2-Clause, 2026-08); `goblin` 0.10.7 (MIT);
  `pelite` 0.10.0 (MIT, última actualización 2022: sin mantenimiento).
- **Necesita de Xarvox:** un equipo con Windows (basta el equipo de desarrollo).

### S3: reconstruir un AppImage con un payload nuevo **[M]**

- **Objetivo:** reemplazar el contenido de la imagen squashfs de un AppImage con un payload nuevo, sin `mksquashfs`.
- **Éxito:** el AppImage reconstruido corre en un Linux limpio; bytes reproducibles.
- **Fallo:** el escritor de squashfs no produce una imagen válida; entonces se usa `mksquashfs` como herramienta opcional.
- **Candidatos:** `backhand` 0.25.5 (MIT/Apache-2.0, 2026-09).
- **Necesita de Xarvox:** un equipo Linux o WSL2, y una máquina virtual Linux limpia para la prueba de ejecución.

### S4: generar un MSI sin herramientas de Windows **[L]**

- **Objetivo:** construir un instalador funcional desde una plantilla en un equipo que no es Windows.
- **Éxito:** el MSI se instala y se desinstala limpiamente en Windows 10 y 11.
- **Fallo:** no se pueden producir bien las tablas o el gabinete; entonces se usa el Plan B (instalador propio simple).
- **Candidatos:** `msi` 0.11.1 (MIT, 2026-10); `cab` 0.6.0 (MIT, 2024-04).
- **Necesita de Xarvox:** un Windows limpio o una máquina virtual para probar instalación y desinstalación.

## 5. Lenguaje y VM (V1, V2)

### V1: VM mínima de registros **[M]**

- **Objetivo:** una VM de registros con enteros, funciones y conteo de referencias; medir la velocidad.
- **Éxito:** un `fib(32)` recursivo y un bucle de 10 millones de iteraciones corren dentro de un factor documentado
  de un intérprete de referencia (meta: no más de 3 veces más lento que un intérprete tipo Lua);
  sin fugas en una prueba de estrés del conteo de referencias.
- **Fallo:** más de 10 veces más lento que la referencia; entonces se aplica el Plan B (superinstrucciones, operaciones tipadas).
- **Candidatos:** ninguno (código propio). Usa `criterion` para medir.

### V2: lexer con `INDENT`, `DEDENT` y bloques con `:` **[S]**

- **Objetivo:** analizar bloques por indentación, incluidos los casos difíciles.
- **Éxito:** pasa una lista de al menos 50 casos difíciles (líneas de continuación, bloques anidados, bloques de una línea,
  literales `t"..."`, tabulaciones como error, finales de línea mezclados) y una ejecución de fuzzing sin pánicos.
- **Fallo:** una ambigüedad que exige cambiar la especificación; se reporta y se propone un arreglo.
- **Candidatos:** ninguno (código propio). `cargo-fuzz` 0.13.2 (MIT/Apache-2.0) para el fuzzing.

## 6. Multimedia (M-1 a M-6)

### M-1: reproducir MP3 y WAV en escritorio con baja latencia **[S]**

- **Objetivo:** reproducir dos formatos con una salida multiplataforma.
- **Éxito:** latencia de salida documentada; sin cortes (underruns) en 10 minutos de reproducción.
- **Fallo:** latencia mayor de ~50 ms sin forma de ajustarla.
- **Candidatos:** `cpal` 0.18.2 (Apache-2.0) para la salida; decodificadores: primero el sistema, o `symphonia` 0.6.1
  (**MPL-2.0, necesita aprobación**); `rodio` 0.23.0 (MIT/Apache-2.0) como referencia; `kira` 0.12.6 (MIT/Apache-2.0).
- **Necesita de Xarvox:** respuesta sobre la licencia de `symphonia` (sección 2).

### M-2: decodificar y mostrar una imagen grande, reducida, fuera del hilo de interfaz **[S]**

- **Objetivo:** decodificar un JPEG muy grande a un tamaño reducido sin congelar la interfaz.
- **Éxito:** el hilo de interfaz nunca se bloquea más de 4 ms; el pico de memoria queda muy por debajo del tamaño decodificado
  completo (decodificación reducida); resultados en caché con presupuesto de memoria.
- **Fallo:** el decodificador no reduce mientras decodifica y la memoria se dispara.
- **Candidatos:** `image` 0.25.10 (MIT/Apache-2.0), `zune-jpeg` 0.5.17 (MIT/Apache-2.0/Zlib),
  `png` 0.18.1, `gif` 0.14.2; decodificadores del sistema.

### M-3: reproducir un vídeo H.264 como textura de GPU en escritorio **[L]**

- **Objetivo:** un fotograma de vídeo decodificado por el sistema, importado en `wgpu` como textura externa, sin copias por CPU.
- **Éxito:** 1080p30 se reproduce sin copias de fotogramas por CPU y con CPU menor de 15 % en el equipo de desarrollo; la sincronía A/V se mantiene.
- **Fallo:** `wgpu` no puede importar texturas externas; entonces se usa el camino de respaldo con copia y se mide su costo.
- **Candidatos:** Windows Media Foundation mediante enlaces (por elegir); `gstreamer` 0.25.4
  (MIT/Apache-2.0) en Linux; **evita** `ffmpeg-next` 9.1.0 (WTFPL, licencias de FFmpeg).
  `openh264` 0.9.10 (BSD-2-Clause) es un respaldo por software por evaluar (revisa antes los términos de patentes del códec).
- **Necesita de Xarvox:** un Windows con GPU; un equipo Linux para la ruta GStreamer (opcional).

### M-4: vista previa de cámara en Android **[M]**

- **Objetivo:** vista previa de cámara y captura de fotos en Android.
- **Éxito:** vista previa a 30 fps en un teléfono de gama media; la captura guarda una imagen; el flujo de permisos funciona.
- **Fallo:** no hay un camino viable por JNI sin una capa grande de Java o Kotlin.
- **Candidatos:** `jni` 0.22.5 con CameraX; `nokhwa` 0.10.11 (Apache-2.0) para cámaras de escritorio (soporte de Android por verificar).
- **Necesita de Xarvox:** el teléfono Android.

### M-5: solicitud de permiso de cámara en Android e iOS, con motivos **[M]**

- **Objetivo:** declarar el motivo de un permiso en `dryn.toml` y mostrar el aviso real del sistema.
- **Éxito:** el manifiesto de Android y el `Info.plist` de iOS (y `InfoPlist.strings` por idioma) se generan
  bien; los estados concedido, negado y bloqueado se manejan.
- **Fallo:** iOS rechaza la compilación por claves faltantes, o los motivos localizados no aparecen.
- **Candidatos:** ninguno (depende de S1 para Android y de las herramientas de Apple para iOS).
- **Necesita de Xarvox:** un teléfono Android, **y para iOS: un Mac, un iPhone y una cuenta de desarrollador de Apple**
  (una cuenta gratuita basta para probar en un dispositivo). La parte de iOS es opcional hasta que existan.

### M-6: feed vertical de vídeo con precarga **[L]**

- **Objetivo:** un feed estilo TikTok con un grupo pequeño de reproductores, precarga y liberación.
- **Éxito:** desplazamiento fluido en un teléfono de gama media; nunca más decodificadores vivos que el límite del dispositivo;
  cero fugas de decodificadores tras 100 elementos; pausa al ocultarse.
- **Fallo:** fotogramas perdidos al deslizar, o decodificadores agotados.
- **Candidatos:** reproductores del sistema (MediaCodec, AVFoundation); depende de los resultados de M-3 y M-4.
- **Necesita de Xarvox:** un teléfono Android de gama media.

## 7. Idiomas (I1)

### I1: plurales y formatos con `icu4x`, tamaño de datos **[M]**

- **Objetivo:** selección de plurales y formato de números, monedas y fechas para al menos `en`, `es`, `ar`, `ja`,
  y medir el tamaño de los datos recortados.
- **Éxito:** las categorías de plural coinciden con CLDR en todos los idiomas de prueba (el árabe usa seis);
  los datos recortados para cuatro idiomas suman menos de 2 MB al payload (presupuesto propuesto, por confirmar);
  los datos compilados se pueden cargar de forma perezosa desde el payload.
- **Fallo:** datos demasiado grandes o imposibles de recortar por idioma de la app; entonces se evalúan alternativas más ligeras
  o un subconjunto propio de CLDR.
- **Candidatos:** `icu` 2.4.0 (Unicode-3.0, permitida), con `icu_provider` 2.4.0 y `fixed_decimal` 0.7.3
  (Unicode-3.0). Compara con una tabla mínima propia de reglas de plural generada desde CLDR.
- **Necesita de Xarvox:** nada.

## 8. Orden de ejecución propuesto y razones

| Orden | Prototipos | Razón |
|---|---|---|
| 1 | V2, V1 | Los más baratos y sin hardware. Validan el núcleo del lenguaje del que depende M2 |
| 2 | I1 | Barato. Resuelve temprano la duda de tamaño de `icu4x`, antes de decidir el formato del payload |
| 3 | P1, P6 | Ventana, backends GPU y CPU y comportamiento en reposo. La base de todo lo visual |
| 4 | P5 | Reutiliza P1. Valida el diseño y la virtualización |
| 5 | P2, P4 | Los puntos de más riesgo en texto y accesibilidad. Mejor aprender pronto en escritorio |
| 6 | S2, S3 | Empaquetado de escritorio para M4. No necesita teléfono |
| 7 | P3, S1 | Necesitan el teléfono Android. P3 es el mayor riesgo móvil y S1 el mayor riesgo de empaquetado |
| 8 | S4 | Necesita una VM de Windows limpia. Hay Plan B, así que puede esperar |
| 9 | M-1, M-2 | Riesgo bajo. Se necesitan solo antes de M10 |
| 10 | M-3, M-4, M-5, M-6 | Los más dependientes de hardware. Condicionan M10, así que pueden ir al final |

Notas:

- V1, V2 e I1 pueden correr en paralelo con la serie P si trabaja más de un agente.
- Si P2 o P3 fallan, detente y revisa la decisión de la biblioteca de ventanas antes de S1 y los siguientes.
- Los puntos 1 a 6 solo necesitan el equipo de escritorio de desarrollo.

## 9. Qué se necesita de Xarvox (resumen)

| Necesidad | La usa |
|---|---|
| Aprobación (o no) para usar `symphonia` (MPL-2.0) en un experimento | M-1 |
| Datos del equipo de desarrollo: sistema, GPU | P1, P6, M-3 |
| Teléfono Android (gama media o baja), depuración por USB | P3, S1, M-4, M-5, M-6 |
| Windows con IME de japonés o chino agregado | P2 |
| Windows limpio o máquina virtual | S2, S4 |
| Equipo Linux, WSL2 o máquina virtual | S3, M-3 (opcional) |
| Mac, iPhone y cuenta de desarrollador de Apple (la gratuita basta para probar en un dispositivo) | M-5 parte de iOS, M9 más adelante |
| Certificados de firma | No hacen falta en M1 (las claves de depuración se generan solas) |

## 10. Puntos abiertos

- [ ] Umbrales exactos de éxito de V1 (elección del intérprete de referencia).
- [ ] Presupuesto de tamaño de los datos recortados de `icu4x` (2 MB es una propuesta).
- [ ] Qué enlaces de la API de vídeo de Windows usar en M-3.
- [ ] Si los prototipos viven en este repositorio (`prototypes/`) o en uno aparte.
