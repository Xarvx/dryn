<!-- source: docs/services-spec.md | hash: 4cd49ffe1565d7dd -->

# Multimedia y servicios del sistema (borrador 0.2)

Ruta sugerida en el repositorio: `docs/services-spec.md`.

> Estado: borrador. Todo puede cambiar.
> **[Decidido]** = decisión tomada.
> **[Propuesta]** = sugerencia revisable.
> **[Abierto]** = pregunta pendiente.
> **[Riesgo]** = punto técnico difícil. Haz un prototipo antes de construir encima.
>
> Los nombres de crates y de APIs del sistema son **candidatos**.
> El agente de desarrollo debe verificar madurez, licencia y soporte antes de elegir.

---

## 1. Objetivo

- Permitir apps ricas: chat, red social, reproductor, cámara, notas con adjuntos.
- Usar los servicios nativos del sistema cuando existan.
- Dar a DScript una API simple y la misma en todas las plataformas.
- Mantener bajo el tamaño del runtime y el consumo de batería.
- Pedir permisos de forma clara y consistente.

## 2. Principios **[Decidido]**

1. **Usa el sistema primero.** Los decodificadores y codificadores del sistema usan hardware y no suman tamaño ni licencias.
2. **Una API para todas las plataformas.** Las diferencias se documentan.
3. **Todo lo pesado va fuera del hilo de interfaz.** Decodificar y codificar no congela la app.
4. **Todo permiso se pide con motivo.** El usuario ve por qué.
5. **Funciones opcionales por `feature`.** Una app sin vídeo no paga el costo del vídeo.
6. **Sin criptografía propia.** Dryn solo envuelve lo que ofrece el sistema.

## 3. Mapa de módulos de DScript

| Módulo | Función |
|---|---|
| `media.image` | Cargar, decodificar y transformar imágenes |
| `media.audio` | Reproducir, grabar y mezclar audio |
| `media.video` | Reproducir vídeo |
| `media.camera` | Cámara y micrófono |
| `perm` | Permisos |
| `notify` | Notificaciones |
| `sys` | Portapapeles, compartir, enlaces, batería, red, carpetas |
| `sensors` | Acelerómetro, giroscopio, ubicación |
| `secure` | Almacenamiento seguro del sistema (llavero) |
| `i18n` | Idiomas, formatos y traducciones (ver `i18n-spec.md`) |

Cada módulo es un `feature` del runtime. El perfil de la plantilla incluye los más comunes.

**[Abierto]** Qué módulos van en la plantilla base y cuáles exigen una plantilla ampliada.

## 4. Imágenes **[Decidido]**

### Formatos

- Obligatorios: PNG, JPEG, WebP, GIF (con animación).
- Recomendados: AVIF, HEIC (si el sistema lo ofrece).
- SVG: como vector, dibujado por el motor. **[Abierto]** Biblioteca (por ejemplo `resvg`).

### Reglas

- La decodificación ocurre **fuera del hilo de interfaz**.
- Las imágenes grandes se **reducen al tamaño de uso** al decodificar.
- Hay una **caché con presupuesto de memoria**. Se liberan las menos usadas.
- Las imágenes remotas se descargan, se guardan en caché de disco y se decodifican bajo demanda.
- Mientras carga, el widget muestra un marcador. Si falla, muestra un estado de error.
- Las listas largas cancelan las cargas de elementos que salieron de pantalla.

### API

```
Image source = "assets/logo.png" fit = cover
Image source = url "https://example.com/photo.jpg" placeholder = Spinner

let img = await media.image.load(bytes)
let small = img.resize(256, 256)
let data = small.encode(Format.jpeg, quality = 80)
```

Candidatos: `image`, `zune-image`, decodificadores del sistema.

## 5. Audio

### Capacidades

- Reproducir archivos y flujos (MP3, AAC, OGG, FLAC, WAV).
- Mezclar varias pistas, volumen, paneo.
- Grabar desde el micrófono.
- Reproducir en segundo plano (con las reglas de cada sistema).
- Control desde la pantalla de bloqueo y auriculares. **[Abierto]**

### Reglas

- Usa el decodificador del sistema cuando exista.
- Si no, usa un decodificador en Rust (candidato: `symphonia`).
- La salida usa una biblioteca de audio multiplataforma (candidato: `cpal`).
- El audio corre en un **hilo propio de tiempo real**. Nunca bloquea ni reserva memoria ahí.
- La latencia se mide y se documenta por plataforma.

### API

```
let click = await media.audio.load("assets/click.wav")
click.play()

let music = media.audio.stream(url "https://example.com/song.mp3")
music.volume = 0.8
music.play()
music.on ended:
    next_song()

let recorder = await media.audio.record()
...
let data = recorder.stop()
```

## 6. Vídeo **[Riesgo]**

El vídeo es la parte más delicada de multimedia.

### Reproducción

- Usa los decodificadores **del sistema**:
  - Android: `MediaCodec` o ExoPlayer.
  - iOS y macOS: `AVFoundation` y `VideoToolbox`.
  - Windows: `Media Foundation`.
  - Linux: **[Abierto]** GStreamer, FFmpeg o VA-API.
- Formatos objetivo: H.264, H.265, VP9, AV1 según el soporte del sistema.
- Flujos adaptativos (HLS y DASH) a través del reproductor del sistema.
- Subtítulos y varias pistas de audio.

### Integración con el render

- El vídeo decodificado se entrega como **textura de GPU** al renderizador.
- Se busca copia cero: sin pasar los fotogramas por la CPU.
- Esto exige importar texturas externas en `wgpu`. **[Riesgo]**
- Si no es posible, hay un camino de respaldo con copia, más lento.

### Feeds de vídeo (tipo TikTok)

- Los decodificadores de hardware son **pocos** en móvil.
- Un widget `VideoFeed` debe:
  - Reutilizar un número pequeño de reproductores.
  - Precargar el siguiente vídeo.
  - Liberar los que salieron de pantalla.
  - Pausar al ocultarse la app.
- Meta: desplazar un feed vertical sin cortes en un teléfono de gama media.

### Licencias y patentes **[Riesgo]**

- Los códecs como H.264 y H.265 tienen patentes.
- Usar el decodificador del sistema evita incluirlos en Dryn.
- Incluir FFmpeg tiene implicaciones de licencia (LGPL o GPL según la configuración).
- No agregues FFmpeg ni GStreamer al runtime sin revisar la licencia con el dueño del proyecto.
  La política de licencias está en `CLAUDE.md` ("Propietario y licencia").

### API

```
Video source = url "https://example.com/clip.mp4" autoplay = true loop = true:
    on ended:
        ...
    on error e:
        show(e.message)

let v = media.video.open("assets/intro.mp4")
v.seek(5.seconds)
v.pause()
```

## 7. Cámara y micrófono **[Riesgo]**

### Capacidades

- Vista previa en pantalla.
- Tomar fotos.
- Grabar vídeo con audio.
- Elegir cámara frontal o trasera, resolución y flash.
- Leer fotogramas para procesarlos (códigos QR, filtros).
- Seleccionar fotos y vídeos desde la galería con el selector del sistema.

### Plataformas

| Plataforma | API candidata |
|---|---|
| Android | CameraX o Camera2 (por JNI) |
| iOS | AVFoundation |
| macOS | AVFoundation |
| Windows | Media Foundation |
| Linux | PipeWire o V4L2 |

- No hay un crate multiplataforma maduro garantizado. **[Abierto]** Evalúa antes de depender de uno.
- Cada plataforma puede necesitar código propio en `dryn-platform`.

### API

```
Camera device = back resolution = hd:
    on frame f:
        process(f)

let photo = await camera.capture()
let saved = await files.save(photo.encode(Format.jpeg))

let picker = await media.pick(kind = [photo, video], multiple = true)
```

## 8. Permisos **[Decidido]**

### Declaración

Cada permiso se declara en `dryn.toml` con un **motivo** visible al usuario:

```
[permissions.camera]
reason = "To take photos of your notes."

[permissions.microphone]
reason = { en = "To record voice notes.", es = "Para grabar notas de voz." }

[permissions.location]
reason = "i18n:location_reason"       # an i18n key
mode = "while-in-use"                 # while-in-use | always
```

- Un motivo puede ser un texto simple, un **mapa por idioma** o una **clave de `i18n`**.
  Ver `i18n-spec.md`.
- `dryn export` traduce esto a:
  - `AndroidManifest.xml` (permisos).
  - `Info.plist` (textos de uso, obligatorios en iOS y macOS), por idioma en `InfoPlist.strings`.
  - Declaraciones del instalador de Windows y de Linux si aplica.
- Si falta el motivo de un permiso, `dryn check` da un error. iOS rechaza apps sin él.

### Solicitud en tiempo de ejecución

```
match await perm.request(Permission.camera):
    granted:
        open_camera()
    denied:
        show(t"Without the camera I cannot take photos")
    blocked:
        # the user denied it forever
        show_button(t"Open settings", on click: perm.open_settings())
```

Reglas:

- Pide el permiso **cuando se necesita**, no al arrancar.
- El estado `blocked` lleva al usuario a los ajustes del sistema.
- Una función que usa un permiso no concedido falla con un error claro. No se cierra la app.
- `perm.status(Permission.camera)` consulta sin molestar al usuario.
- Un paquete de terceros no agrega permisos. Los permisos los declara la app.

## 9. Notificaciones **[Decidido]**

### Locales

- Programar, mostrar y cancelar notificaciones.
- Acciones y respuestas rápidas.
- Canales y prioridades (Android).
- Toque que abre una pantalla concreta (enlace profundo).

```
await notify.show(title = t"Reminder", body = t"Review the note")
await notify.schedule(at = Time.now() + 1.hours, title = "...", body = "...")
```

### Remotas (push) **[Abierto]**

- Requieren servidores: FCM en Android y APNs en iOS.
- Dryn **no** ofrece esa infraestructura.
- Dryn puede ofrecer: registrar el dispositivo, recibir el token y recibir mensajes.
- El servidor y su seguridad son del desarrollador.
- Esto sigue la sección 8 de `CLAUDE.md`.

## 10. Servicios del sistema (`sys`)

| Servicio | Funciones |
|---|---|
| Portapapeles | Leer y escribir texto, imágenes y archivos |
| Compartir | Hoja de compartir del sistema |
| Enlaces | Abrir enlaces, correos, teléfono, mapas |
| Enlaces profundos | Registrar un esquema propio (`miapp://...`) |
| Archivos | Selector de abrir y guardar, carpetas de la app |
| Red | Estado de conexión (sin red, datos, Wi-Fi) |
| Batería | Nivel y modo de ahorro |
| Vibración | Respuesta háptica |
| Pantalla | Evitar suspensión, brillo, orientación |
| Aplicación | Versión, plataforma, idioma, ciclo de vida |
| Segundo plano | Tareas cortas y periódicas, con límites del sistema |

Reglas:

- Cada llamada devuelve un resultado claro o un error explicado.
- Las funciones que no existen en una plataforma devuelven `Unsupported`.
- `sys.platform` informa la plataforma para la lógica específica.
- El trabajo en segundo plano está **muy limitado** en iOS y Android. Documéntalo.

## 11. Sensores y ubicación

- Acelerómetro, giroscopio, magnetómetro.
- Ubicación: puntual y continua, con precisión elegible.
- Los sensores continuos se detienen al ocultar la app, salvo permiso especial.
- Cada lectura continua se entrega como un flujo (`for await`).

```
for await point in sensors.location(accuracy = balanced):
    position = point
```

## 12. Almacenamiento seguro (`secure`) **[Decidido]**

- Es una **envoltura delgada** del llavero del sistema:
  - Android Keystore, iOS Keychain, macOS Keychain, Windows DPAPI o Credential Locker, Secret Service en Linux.
- Sirve para guardar tokens y claves pequeñas.
- Dryn **no** implementa cifrado propio.
- Dryn **no** garantiza la seguridad del dispositivo.
- Documenta qué protege cada plataforma y qué no.

```
await secure.set("token", value)
let t = await secure.get("token")     # Text?
await secure.delete("token")
```

## 13. Localización (`i18n`) **[Decidido]**

Los idiomas, las traducciones, los plurales, los formatos regionales, el espejo de derecha a izquierda
y la sección "Traducciones" de Studio se especifican en **`i18n-spec.md`**.
Este documento no los repite.

Resumen para los servicios:

- El módulo es `i18n`. El crate es `dryn-i18n`.
- Las categorías de plural siguen **CLDR** (`zero`, `one`, `two`, `few`, `many`, `other`).
  No uses nombres propios de un idioma.
- Los motivos de permisos pueden ser un mapa por idioma o una clave de `i18n` (sección 8).
- Los textos de notificaciones y diálogos del sistema usan el idioma activo de la app.
- `sys` informa la lista de idiomas del sistema. La app elige su idioma como describe `i18n-spec.md`.

## 14. Accesibilidad de los servicios

- Los widgets `Video`, `Audio` y `Camera` exponen controles accesibles.
- Los vídeos admiten subtítulos y descripción.
- Las notificaciones usan textos claros para lectores de pantalla.
- Los permisos explican su motivo en texto.

## 15. Consumo y rendimiento

- Detén cámara, micrófono, sensores y vídeo cuando la app no está visible.
- Un indicador en el depurador muestra qué servicios están activos.
- `dryn check` avisa si la app activa un servicio continuo sin detenerlo.
- Las descargas y cargas grandes usan el sistema de transferencias del sistema cuando exista.
- Mide batería y memoria en las demos de M10.

## 16. Crates **[Propuesta]**

| Crate | Responsabilidad |
|---|---|
| `dryn-media` | Imágenes, audio y vídeo |
| `dryn-camera` | Cámara y micrófono |
| `dryn-services` | Permisos, notificaciones, `sys`, sensores, `secure` |
| `dryn-i18n` | Catálogos, plurales, formatos, locale (ver `i18n-spec.md`) |

Reglas:
- Cada crate separa una interfaz común de implementaciones por plataforma.
- Las implementaciones por plataforma viven detrás de `feature`.
- `dryn-media` no depende del renderizador, salvo la interfaz de texturas externas.
- Todo servicio tiene una implementación simulada (mock) para pruebas.

## 17. Pruebas obligatorias

- Cada servicio tiene un mock y pruebas de DScript contra el mock.
- Pruebas manuales documentadas en dispositivos reales para cámara, vídeo y sensores.
- Medición de memoria y batería en las demos.
- Prueba de que una app que no usa un módulo no incluye su código (tamaño).
- Pruebas de permisos: concedido, negado y bloqueado.
- Prueba de un feed de vídeo con cien elementos sin fugas de decodificadores.

## 18. Prototipos antes de construir **[Decidido]**

1. **M-1:** reproducir un MP3 y un WAV en escritorio con baja latencia.
2. **M-2:** decodificar y mostrar una imagen grande, reducida, fuera del hilo de interfaz.
3. **M-3:** reproducir un vídeo H.264 en escritorio como textura de GPU.
4. **M-4:** vista previa de cámara en Android.
5. **M-5:** solicitud de permiso de cámara en Android e iOS, con motivos.
6. **M-6:** feed vertical de vídeo con precarga en un teléfono de gama media.

Cada prototipo termina con un informe corto. Si M-3 o M-6 fallan, se revisa el enfoque antes de seguir.

### Puntos propuestos por los prototipos de M1

- **[Propuesta]** Las imágenes se decodifican al tamaño con que se muestran, en hilos de trabajo, a una caché con presupuesto de bytes y forma de cancelar.
- **[Propuesta]** La función de audio nunca bloquea ni reserva memoria.
- **[Propuesta]** Vídeo en Windows: Media Foundation con DXVA, NV12 a BGRA en la GPU, una textura compartida importada en `wgpu`
  (Direct3D 12) y ordenada con una valla compartida (`docs/reports/m1-m3-video.md`).

## 19. Preguntas abiertas

- [ ] Biblioteca de vídeo en Linux (GStreamer, FFmpeg, VA-API).
- [ ] Textura externa de vídeo en `wgpu`: viabilidad.
- [ ] Crate de cámara multiplataforma o código propio por plataforma.
- [ ] Notificaciones push: alcance y soporte.
- [ ] Qué módulos van en la plantilla base.
- [ ] Reproducción en segundo plano y controles de bloqueo.
- [ ] SVG: biblioteca y alcance.
- [ ] Soporte de mapas, pagos y compras dentro de la app (fuera de alcance por ahora).
- [ ] Soporte de impresión.
- [ ] Soporte de Bluetooth y NFC.
