<!-- source: docs/payload-spec.md | hash: 2d86243507e5eef2 -->

# Payload y plantillas de Dryn (borrador 0.2)

Ruta sugerida en el repositorio: `docs/payload-spec.md`.

> Estado: borrador. Todo puede cambiar.
> **[Decidido]** = decisión tomada.
> **[Abierto]** = pregunta pendiente.
> **[Riesgo]** = punto técnico difícil. Valida antes de construir sobre él.

Este documento desarrolla la sección 6.1 de `CLAUDE.md`.

---

## 1. Objetivo

- Exportar una app sin compilar Rust.
- Exportar en segundos.
- Usar la misma plantilla para todas las apps de una plataforma.
- Obtener el mismo resultado byte a byte con las mismas entradas.
- Mantener separados el **runtime** (plantilla) y el **payload** (la app).

## 2. Vocabulario

| Término | Significado |
|---|---|
| Runtime | Código nativo de Dryn: render, VM, red, sistema |
| Plantilla | Runtime empaquetado para un destino (APK base, EXE base, etc.) |
| Payload | Archivo `.dpk` con la app: bytecode, recursos, manifiesto |
| Empaquetador | `dryn-pack`: inyecta el payload y firma |
| Destino (target) | Plataforma y formato de salida |
| Ranura (slot) | Punto fijo de la plantilla donde se inyecta o se parchea algo |

## 3. Flujo de exportación **[Decidido]**

`dryn export <destino>` ejecuta estas etapas en orden:

1. **Validar** el proyecto y su configuración (incluidos los idiomas de `require_complete`).
2. **Compilar** DScript a bytecode.
3. **Construir** el payload `.dpk` (incluidos los catálogos de traducción).
4. **Obtener** la plantilla. Usa la caché local o la descarga.
5. **Verificar** la plantilla (hash y firma).
6. **Inyectar** el payload en su ranura.
7. **Parchear** metadatos (nombre por idioma, icono, versión, permisos).
8. **Procesar**: alinear, comprimir, empaquetar.
9. **Firmar** (depuración o release).
10. **Verificar** el resultado final.
11. **Escribir** el archivo de salida, más un archivo de licencias de terceros.

Reglas:

- Cada etapa es una función pura sobre sus entradas, salvo la red y el disco.
- Una etapa que falla detiene el proceso y no deja archivos a medias.
- El archivo final se escribe a un temporal y se renombra al terminar.
- La salida es determinista. Ver sección 9.

## 4. Formato del payload `.dpk` **[Decidido]**

### Estructura

```
┌──────────────────────────┐
│ Header (64 bytes)        │
├──────────────────────────┤
│ Section: manifest        │
│ Section: bytecode        │
│ Section: ui_variants     │
│ Section: i18n            │
│ Section: assets          │
│ Section: plugins         │
│ Section: debug (optional)│
│ Section: signature (opt.)│
├──────────────────────────┤
│ Index (TOC)              │
├──────────────────────────┤
│ Trailer (32 bytes)       │
└──────────────────────────┘
```

### Cabecera (64 bytes)

| Campo | Tamaño | Contenido |
|---|---|---|
| `magic` | 8 | `DRYNPAK\0` |
| `format_major` | 2 | Versión del formato. Cambio incompatible |
| `format_minor` | 2 | Versión del formato. Cambio compatible |
| `bytecode_version` | 2 | Versión del bytecode |
| `flags` | 4 | Bits: `DEBUG`, `HAS_SIGNATURE`, `HAS_PLUGINS` |
| `min_runtime` | 6 | Versión mínima del runtime (mayor, menor, parche) |
| `toc_offset` | 8 | Posición del índice |
| `toc_len` | 8 | Tamaño del índice |
| `toc_hash` | 16 | Hash BLAKE3 truncado del índice |
| `reserved` | 8 | Ceros |

- Enteros en little-endian.
- El resto de la cabecera queda reservado para crecer.

### Cola (32 bytes)

| Campo | Tamaño | Contenido |
|---|---|---|
| `magic_end` | 8 | `DRYNEND\0` |
| `payload_len` | 8 | Tamaño total del payload |
| `header_offset_from_end` | 8 | Distancia desde el final hasta la cabecera |
| `crc32` | 4 | CRC de la cola |
| `reserved` | 4 | Ceros |

La cola permite encontrar el payload cuando está al final de un archivo (modo overlay).

### Índice (TOC)

- Lista ordenada de entradas, en CBOR.
- Cada entrada: `name`, `kind`, `offset`, `stored_len`, `raw_len`, `codec`, `hash`.
- `codec`: `none` o `zstd`.
- `hash`: BLAKE3 completo del contenido sin comprimir.
- El orden es alfabético por `name`. Esto garantiza determinismo.
- El runtime rechaza entradas con `raw_len` mayor que el límite del manifiesto.

### Secciones

**`manifest`**
- Formato: CBOR. `dryn inspect` lo muestra como texto legible.
- Campos mínimos:
  - `app_id`, `name`, `version`, `build`.
  - `name` puede ser un mapa por idioma: `{ en = "Notes", es = "Notas" }`.
  - `entry`: componente de entrada.
  - `platforms`: plataformas admitidas.
  - `permissions`: permisos pedidos. Cada motivo puede ser un mapa por idioma
    o una clave de `i18n`.
  - `languages`: idiomas de la app (etiquetas BCP 47).
  - `default_language`: idioma fuente.
  - `fallback`: respaldos regionales (`es-MX` → `es`).
  - `window`: tamaño, título, redimensionable.
  - `icons`: referencias a recursos.
  - `limits`: tamaño máximo descomprimido por entrada.
  - `plugins`: extensiones nativas necesarias.
  - `min_runtime`.

**`bytecode`**
- Un trozo por módulo de DScript. **Por ahora, uno para todo el programa**, `bytecode/app`, en `postcard` (registro 0023).
- Un runtime solo ejecuta su misma versión de bytecode.
- Cada trozo contiene: constantes, funciones, tipos y metadatos de visibilidad.
- Incluye la información que necesita el verificador de la VM.
- Compresión: `zstd`.

**`ui_variants`**
- Índice de las vistas: por defecto y por plataforma.
- Cada variante apunta a un trozo de bytecode.
- El runtime elige la variante según su plataforma al arrancar.
- Soporta hasta 5 variantes más los grupos `mobile` y `desktop`.

**`i18n`**
- Un catálogo binario por idioma (`i18n/<tag>.cat`). Nunca se analiza TOML en tiempo de ejecución.
- Las claves se guardan como **identificadores numéricos**. La tabla clave-identificador se construye al compilar.
- Los catálogos se cargan de forma **perezosa**, por idioma.
- Cada catálogo guarda textos, formas de plural por categoría CLDR y marcadores con tipo.
- Los datos de formato regional (CLDR) van aquí, **recortados a los idiomas de la app**.
  No van en la plantilla. Así el runtime no crece.
- Ver `i18n-spec.md`.

**`assets`**
- Un archivo por entrada.
- Los formatos ya comprimidos (PNG, JPEG, MP3, MP4) se guardan con `codec = none`.
- Las entradas sin comprimir se alinean a 4096 bytes. Así se pueden mapear en memoria.
- Los nombres usan `/` y no contienen `..`.

**`plugins`**
- Lista de extensiones nativas y su destino. Ver `plugins-spec.md`.
- El binario real vive en el lugar nativo de la plataforma. Ver sección 7.

**`debug`** (solo en perfil depuración)
- Mapa de fuentes, nombres de variables y líneas.
- Se elimina en release.

**`signature`** (opcional)
- Firma Ed25519 del índice con una clave del desarrollador.
- Sirve para detectar cambios no autorizados.
- No oculta nada. Ver sección 10.

### Compatibilidad

- `format_major` distinto: el runtime rechaza el payload.
- `format_minor` mayor: el runtime lo acepta e ignora campos desconocidos.
- `min_runtime` mayor que el runtime: el runtime rechaza el payload.
- `bytecode_version` fuera del rango del runtime: el runtime rechaza el payload.
- Cada rechazo muestra un mensaje claro con la causa y la solución.
- `dryn export` elige la plantilla compatible con el payload.

## 5. Dónde vive el payload **[Decidido]**

Cada plantilla declara un **modo de payload**.

| Modo | Dónde está | Plataformas |
|---|---|---|
| `asset` | Archivo dentro del paquete (`assets/dryn/app.dpk`) | Android |
| `bundle` | Archivo dentro del bundle (`Resources/app.dpk`) | macOS, iOS |
| `overlay` | Dentro del ejecutable, después de su código, con cola | Windows `.exe`, AppImage |
| `sidecar` | Archivo junto al ejecutable | Windows `.msi` y Linux sin AppImage |

### Interfaz en el runtime

El runtime no conoce el modo. Usa una interfaz común:

```rust
pub trait PayloadSource {
    /// Returns a reader with random access to the payload.
    fn open(&self) -> Result<Box<dyn ReadAt + Send + Sync>, PayloadError>;
}
```

- Cada plataforma implementa `PayloadSource` en `dryn-platform`.
- El resto del runtime solo ve `ReadAt`.
- Esto mantiene el runtime idéntico entre modos.

**[Abierto]** Windows: ¿overlay o recurso PE?
- Overlay es simple de inyectar.
- Algunos antivirus desconfían del overlay.
- Un recurso PE exige reescribir el ejecutable.

## 6. Plantillas

### Contenido de una plantilla

```
template-<version>-<target>-<profile>/
├── template.toml       # descriptor
├── base/               # template files (APK, EXE, etc.)
└── SHA256SUMS
```

### Descriptor `template.toml`

```
dryn_runtime = "0.1.0"
target = "android-arm64"
profile = "release"            # release or dev
payload_mode = "asset"
payload_path = "assets/dryn/app.dpk"
bytecode_versions = [1]
format_major = 1

[slots]
app_id = "AndroidManifest.xml"
label = "AndroidManifest.xml"
version = "AndroidManifest.xml"
permissions = "AndroidManifest.xml"
icons = "res/mipmap-*/ic_launcher.png"
```

- El descriptor lista los **puntos de parche** (slots).
- `dryn-pack` no adivina. Solo toca lo que el descriptor declara.

### Perfiles

| Perfil | Contenido |
|---|---|
| `release` | Runtime mínimo. Sin servidor de desarrollo. Sin depurador |
| `dev` | Runtime con recarga en caliente, inspector y mensajes de depuración |

- El perfil `dev` abre una conexión local para recibir bytecode nuevo.
- El perfil `release` no abre ningún puerto de desarrollo.
- Son dos plantillas distintas. No es una opción en tiempo de ejecución.

### Distribución

- Una canalización de CI construye las plantillas de cada versión.
- Cada plantilla es un archivo: `dryn-template-<versión>-<destino>-<perfil>.tar.zst`.
- Cada versión publica una lista de sumas `SHA256SUMS` firmada.
- La firma es `SHA256SUMS.sig` (Ed25519). El CLI lleva la clave pública para verificarla (registro 0025).
- La caché local está en `~/.dryn/templates/`. La variable `DRYN_HOME` cambia `~/.dryn`.
- `cargo xtask template` hace la plantilla de este equipo y la pone ahí, para quien desarrolla Dryn. Con `--archive <carpeta>` escribe además el archivo que se publica.
- Sin conexión, `dryn export` usa la caché.
- Si falta una plantilla y no hay red, el CLI lo dice y explica cómo obtenerla.

**[Decidido]** Las plantillas se publican en las releases de GitHub del repositorio de Dryn (registro 0024).
**[Abierto]** Tamaño máximo aceptable por plantilla.

## 7. Detalle por destino

### Android (`.apk`, `.aab`)

Inyección:
- Agrega `assets/dryn/app.dpk` al archivo ZIP del APK.
- Agrega las bibliotecas de plugins en `lib/<abi>/`.
- Reemplaza los iconos.

Parche del manifiesto:
- `AndroidManifest.xml` está en formato binario (AXML).
- El empaquetador **genera** un AXML nuevo desde la plantilla del manifiesto.
- Usa textos literales para el nombre de la app. Así evita editar `resources.arsc`.
- Parcha: paquete, nombre, `versionCode`, `versionName`, permisos.
- Nombre localizado e idiomas soportados: **[Riesgo]** exigen recursos por idioma en el
  paquete (`resources.arsc`). Ver `i18n-spec.md`, sección 6.

Procesado y firma:
- Alinea los archivos a 4 bytes. Los `.so` sin comprimir se alinean a 16 KB.
- Firma con el esquema v2 o v3.
- Depuración: clave local generada automáticamente.
- Release: clave del desarrollador.

**[Riesgo]** Escribir AXML y la firma v2/v3 en Rust puro.
- Busca crates existentes antes de implementar.
- Si no hay una opción fiable, evalúa herramientas externas como respaldo opcional.
- No descartes la meta de "sin Java ni SDK".

### Windows (`.exe`)

- Modo `overlay`: agrega el payload al final del ejecutable.
- Parcha icono y metadatos de versión.
- Firma Authenticode es opcional.
- **Firma después de inyectar.** El runtime salta la firma para encontrar el payload.

Reglas precisas **[Decidido]** (registro 0023):

- `dryn export windows [proyecto]` da un `.exe` para procesadores de 64 bits, en `build/windows/` dentro del proyecto.
- `dryn build [proyecto]` deja el `.dpk` en `build/`.
- Solo se puede exportar un proyecto. Su `dryn.toml` necesita `id` y `version`, de uno a cuatro números.
- `id` es como `com.example.notes`: dos o más partes unidas con `.`. Cada una empieza por una letra y lleva letras sin acentos, dígitos, `-` o `_` (registro 0027).
- La ventana empieza en 800 x 600. `dryn.toml` todavía no puede cambiarlo.
- `icon`, en `dryn.toml`, es un PNG cuadrado de 256 a 2048 píxeles por lado, dentro del proyecto. El `.exe` lo lleva en 16, 20, 24, 32, 40, 48, 64 y 256 píxeles. Sin él, la app tiene el icono de Dryn (registro 0024).
- Por ahora el icono va en el `.exe` o en la `.AppImage`, no en el `.dpk`.

**[Riesgo]** Parchear iconos y metadatos del ejecutable de Windows en Rust puro.

### Windows (`.msi`)

- La plantilla contiene el ejecutable y la estructura del instalador.
- El empaquetador agrega el ejecutable con el payload y los archivos.
- Genera tablas, identificadores y versión.
- Firma opcional.
- Idiomas del instalador: **[Abierto]**.

**[Riesgo]** Generar MSI sin las herramientas de Windows.

### Linux (AppImage)

Reglas precisas **[Decidido]** (registro 0027):

- `dryn export linux [proyecto]` da una `.AppImage` para procesadores de 64 bits, en `build/linux/` dentro del proyecto. También se puede hacer desde Windows, pero sus archivos no pueden decir que tienen permiso para ejecutarse. En Linux se da con `chmod +x`.
- El propio programa arranca la app. No hay que instalar nada, ni siquiera FUSE.
- El payload va en modo `overlay`, antes de la lista de secciones que cierra el programa. Una herramienta que copie solo el programa se lleva también la app.
- Después del programa hay una imagen, para que las herramientas de Linux reconozcan la app. Es un SquashFS 4.0 sin comprimir, con estos archivos:
  - `<id>.desktop`: el nombre en cada idioma, la versión, y si es un programa de consola.
  - `<id>.png` y `.DirIcon`: el icono, en 256 píxeles.
  - `AppRun`: arranca la `.AppImage` que nombra la variable `APPIMAGE`, para las herramientas que sacan la imagen.
- La ventana le dice al sistema el `id` de la app, y Linux encuentra con él el icono. Se ve cuando la app está en el menú, de lo que se ocupan herramientas como Gear Lever o AppImageLauncher.
- Las opciones que empiezan por `--appimage-` son del programa oficial. Aquí terminan con el código 127, sin abrir la app.
- Necesita glibc 2.35 o posterior: Ubuntu 22.04, Debian 12 y siguientes.

### macOS (`.app`, `.dmg`)

- Agrega `app.dpk` a `Contents/Resources/`.
- Parcha `Info.plist`, incluido `CFBundleLocalizations`.
- Genera `InfoPlist.strings` por idioma.
- Firma con el certificado del desarrollador.
- Notarización: opcional, requiere cuenta de Apple.

### iOS (`.ipa`)

- Agrega `app.dpk` al bundle.
- Parcha `Info.plist`, incluido `CFBundleLocalizations`, y genera `InfoPlist.strings` por idioma.
- Firma con el certificado y el perfil de aprovisionamiento del desarrollador.
- **iOS no permite cargar código nativo externo.** Los plugins nativos deben ir enlazados.
  - Una app iOS con plugins nativos exige una compilación completa.
  - Sin plugins nativos, la plantilla alcanza.

### Plugins nativos (resumen)

| Destino | ¿Se inyectan en la plantilla? |
|---|---|
| Android, Windows, Linux, macOS | Sí, como biblioteca dinámica |
| iOS | No. Exige compilar |

## 8. Arranque del runtime **[Decidido]**

1. Busca el payload con `PayloadSource`.
2. Lee la cola y la cabecera.
3. Comprueba `magic`, versiones y `min_runtime`.
4. Verifica el hash del índice.
5. Lee el índice y el manifiesto.
6. Aplica los límites del manifiesto.
7. Selecciona la variante de interfaz de la plataforma.
8. Elige el idioma: preferencia guardada por la app → lista de idiomas del sistema → idioma por defecto.
9. Carga los trozos de bytecode que necesita el arranque y el catálogo del idioma elegido.
10. Verifica cada trozo: hash, tipos, visibilidad y concurrencia.
11. Carga los plugins declarados.
12. Crea el hilo de interfaz y su VM.
13. Ejecuta el componente de entrada.

Reglas:

- Los recursos se cargan bajo demanda.
- El bytecode no usado se carga de forma perezosa.
- Los catálogos de otros idiomas se cargan solo cuando cambia el idioma.
- Un error de arranque muestra una pantalla de error clara, no un cierre silencioso.
- El tiempo de arranque es una métrica del proyecto. Mídelo.

## 9. Determinismo **[Decidido]**

Mismas entradas producen el mismo archivo.

- El índice va ordenado.
- Los tiempos guardados son fijos (`SOURCE_DATE_EPOCH` o cero).
- No se guardan rutas del equipo del desarrollador.
- No se guarda el nombre de usuario ni la máquina.
- Los archivos ZIP se escriben en orden y con tiempos fijos.
- Los identificadores de claves de los catálogos se asignan en orden alfabético de clave.
- Las firmas usan algoritmos deterministas siempre que sea posible.
- Una prueba automática exporta dos veces y compara los bytes.

## 10. Seguridad: alcance y límites

Esto sigue la sección 8 de `CLAUDE.md`.

El payload **sí** ofrece:
- Detección de corrupción por hashes.
- Detección de cambios con la firma Ed25519 del desarrollador.
- Límites contra archivos comprimidos maliciosos (zip bombs).
- Verificación del bytecode antes de ejecutarlo.
- Un analizador robusto ante entradas dañadas.

El payload **no** ofrece:
- Secretos ocultos. Quien tenga el archivo puede leerlo.
- Cifrado del código ni de los recursos.
- Protección contra ingeniería inversa.
- Protección contra un atacante con control del dispositivo.

Si el desarrollador necesita cifrado, lo agrega con sus propios métodos.
No guardes claves dentro del payload.

## 11. Pruebas obligatorias para el agente de desarrollo

- Ida y vuelta: construir un payload y leerlo da lo mismo.
- Determinismo: dos exportaciones producen bytes idénticos.
- Fuzzing del lector de `.dpk` con `cargo-fuzz`.
- Pruebas con payloads truncados, con hashes malos y con límites excedidos.
- Pruebas de compatibilidad de versiones (`format_major`, `format_minor`).
- Verificación de que cada paquete final abre en su plataforma (en CI).
- Medición del tiempo de exportación. Meta: segundos.
- Medición del tamaño de cada plantilla.
- Pruebas de catálogos: carga perezosa, respaldo de clave faltante, datos regionales recortados.

## 12. API sugerida de `dryn-pack` **[Propuesta]**

```rust
pub struct Template { /* descriptor and base files */ }
pub struct Payload  { /* manifest, bytecode, resources */ }
pub struct AppMeta  { /* name per language, id, version, icons, permissions */ }
pub struct Signing  { /* debug or release, keys */ }

pub trait Packager {
    fn target(&self) -> Target;
    fn export(
        &self,
        template: &Template,
        payload: &Payload,
        meta: &AppMeta,
        signing: &Signing,
        out: &mut dyn std::io::Write,
    ) -> Result<(), PackError>;
}
```

- Un empaquetador por destino. Todos comparten el lector y escritor de `.dpk`.
- Las operaciones de ZIP, AXML, firmas y squashfs viven en módulos separados.
- Cada módulo tiene pruebas propias.

## 13. Preguntas abiertas

- [ ] Windows: ¿overlay o recurso PE?
- [ ] Crates para ZIP, AXML, firma APK y MSI. La imagen de una AppImage la escribe el propio Dryn (registro 0027).
- [x] Dónde se publican las plantillas: releases de GitHub (registro 0024).
- [ ] Tamaño máximo de plantilla y del runtime.
- [ ] Formato de claves de firma del desarrollador y su almacenamiento.
- [ ] Actualización del payload sin reinstalar (updates en la app).
- [ ] Soporte de `.aab` para tiendas.
- [ ] Una app iOS con plugins nativos: flujo de compilación completa.
- [ ] Contenido y formato de la caché de bytecode ya verificado.
- [ ] Nombre localizado en Android (`resources.arsc`) e idiomas del instalador MSI.
