<!-- source: docs/plugins-spec.md | hash: 067fc8f7881b6700 -->

# Extensiones nativas (plugins) de Dryn (borrador 0.2)

Ruta sugerida en el repositorio: `docs/plugins-spec.md`.

> Estado: borrador. Todo puede cambiar.
> **[Decidido]** = decisión tomada.
> **[Propuesta]** = sugerencia revisable.
> **[Abierto]** = pregunta pendiente.
> **[Riesgo]** = punto técnico difícil. Haz un prototipo antes de construir encima.

---

## 1. Objetivo

- Permitir que el desarrollador escriba partes de su app en **Rust**.
- Mantener esa ruta **opcional**. Nadie la necesita para usar Dryn.
- Mantener intacta la ruta rápida: DScript y bloques sin compilar Rust.
- Mostrar las funciones de Rust como funciones y bloques normales de DScript.
- Dar una API estable que no dependa de la versión del compilador de Rust.

## 2. Casos de uso

- Cálculo pesado (compresión, imágenes, criptografía con bibliotecas auditadas).
- Usar una biblioteca de Rust que no existe en DScript.
- Acceso a una API del sistema que Dryn aún no cubre.
- Reutilizar código Rust que el desarrollador ya tiene.
- Paquetes de la comunidad que ofrecen funciones nativas.

No es el lugar para:
- Dibujar widgets propios. Usa `component` o `Canvas`. **[Abierto]** para el futuro.
- Cambiar el motor. Eso se hace contribuyendo al proyecto.

## 3. Dos tipos de plugin **[Decidido]**

| Tipo | Formato | Ventajas | Límites |
|---|---|---|---|
| **Nativo** | Biblioteca dinámica con ABI C | Rápido. Acceso completo al sistema | Un binario por plataforma. No funciona en iOS |
| **WASM** | Módulo WebAssembly | Un solo archivo para todo. Aislado. Funciona en iOS | Más lento. Acceso limitado al sistema |

Plan por fases:

- **Versión 1:** solo plugins **nativos**.
- **Después de 1.0:** plugins **WASM** como opción portable y segura. **[Propuesta]**

Razón: iOS no permite cargar bibliotecas nativas externas.
Los plugins WASM resolverían ese caso sin compilar toda la app.
Es una exploración posterior. No bloquea la versión 1.

**[Abierto]** Motor de WASM (intérprete o compilador) y su costo en tamaño.

## 4. Por qué una ABI de C **[Decidido]**

- Rust **no tiene una ABI estable**. Un plugin compilado con otra versión puede romperse.
- La ABI de C es estable y la entienden todos los lenguajes.
- Dryn define una API en C pequeña, versionada y documentada.
- Los autores de plugins no escriben esa API a mano. Usan un SDK con macros.

```
 User Rust
      │  (SDK macros generate the glue)
      ▼
 Dryn C ABI  ◄──────►  Dryn runtime
```

## 5. Estructura de un plugin

```
native/my_extension/
├── Cargo.toml
├── src/lib.rs
└── dryn-plugin.toml        # metadata
```

### `dryn-plugin.toml`

```
[plugin]
name = "my_extension"
version = "0.1.0"
abi = 1                         # Dryn ABI version
kind = "native"

[capabilities]
network = false
files = false
threads = true                  # the plugin creates its own threads

[targets]
include = ["windows-x64", "linux-x64", "android-arm64", "macos-arm64"]
```

### Código con el SDK

```rust
use dryn_plugin_sdk::prelude::*;

/// Computes a fast hash of the data.
#[dryn::function]
pub fn fast_hash(data: &[u8]) -> Vec<u8> {
    // normal Rust code
    todo!()
}

/// Splits a text into words.
#[dryn::function]
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

#[dryn::function(thread_safe)]
pub fn compress(data: &[u8], level: i64) -> Result<Vec<u8>, PluginError> {
    todo!()
}

#[dryn::ref_type]
pub struct Decoder { /* private Rust fields */ }

#[dryn::methods]
impl Decoder {
    #[dryn::constructor]
    pub fn new(path: &str) -> Result<Self, PluginError> { todo!() }

    pub fn next(&mut self) -> Option<Vec<u8>> { todo!() }
}

dryn_plugin!();   // exports the function table
```

Reglas del SDK:

- El SDK vive en el crate `dryn-plugin-sdk`.
- Las macros generan la tabla de funciones y las conversiones de tipos.
- Los comentarios `///` pasan a la documentación y a los bloques.
- El usuario no escribe `unsafe` ni `extern "C"`.
- Los pánicos se capturan. Nunca cruzan la frontera de C.

## 6. Uso desde DScript

### Generación automática de enlaces

`dryn plugin bind` lee el descriptor del plugin y genera el archivo DScript.

```
# generated: src/my_extension.ds
extern rust "my_extension":
    ## Computes a fast hash of the data.
    pub fn fast_hash(data: Bytes) -> Bytes

    pub fn words(text: Text) -> List[Text]

    pub fn compress(data: Bytes, level: Int) -> Bytes fails PluginError

    pub ref type Decoder:
        pub fn new(path: Text) -> Decoder fails PluginError
        pub fn next(mut self) -> Bytes?
```

- El usuario no escribe estas declaraciones a mano.
- Al cargar el plugin, el runtime **compara** la declaración con el descriptor.
- Si no coinciden, la app no arranca y el error explica la diferencia.
- Las funciones aparecen como **bloques** con su documentación (ver `tooling-spec.md`).

### Visibilidad

- Solo lo declarado `pub` en el plugin es visible desde DScript.
- Lo privado del plugin no tiene forma de ser llamado.
- Esto respeta las reglas de la sección 8 de `dscript-spec.md`.

### Textos visibles y traducción

- Un plugin que muestra o devuelve texto para el usuario usa la **API `i18n` del host**
  (`host->i18n_text`). No incrusta sus propias tablas de idiomas.
- El plugin puede incluir sus propios catálogos con el prefijo de su nombre (`my_extension.key`).
  La app puede sobrescribirlos. Ver `i18n-spec.md`, sección 9.
- Un plugin nunca escribe texto visible para el usuario sin una clave.

## 7. Contrato de la ABI **[Decidido]**

### Punto de entrada

El plugin exporta una sola función:

```c
DrynStatus dryn_plugin_init(const DrynHostApi* host, DrynPluginDesc* out);
```

- `host` es la tabla de funciones que ofrece el runtime.
- `out` es el descriptor del plugin: nombre, versión, funciones, tipos y metadatos.
- Ambas estructuras tienen un campo `abi_version` y un tamaño (`size`).
- El runtime rechaza un plugin con `abi_version` mayor que la suya.
- Una versión nueva de la ABI solo **agrega** campos al final. Nunca cambia los existentes.

### Valores

Los valores cruzan la frontera como una unión etiquetada de C:

```c
typedef struct DrynValue {
    uint8_t tag;        // INT, FLOAT, BOOL, TEXT, BYTES, LIST, MAP, OPTION, HANDLE, NONE
    union {
        int64_t   i;
        double    f;
        uint8_t   b;
        DrynSlice text;     // pointer + length, UTF-8, not zero-terminated
        DrynSlice bytes;
        DrynList* list;
        DrynMap*  map;
        DrynHandle handle;
    } v;
} DrynValue;
```

### Propiedad de la memoria

- Los argumentos son **prestados**. Valen solo durante la llamada.
- El plugin **no** guarda punteros a argumentos después de la llamada.
- Para guardar un dato, el plugin lo **copia**.
- Los resultados se crean con funciones del host: `host->make_text`, `host->make_bytes`, y otras.
- El plugin **no** libera memoria del host. El host **no** libera memoria del plugin.
- Los objetos de larga vida (`ref type`) viven en el plugin y se identifican con un `DrynHandle`.
- El host cuenta referencias del `DrynHandle`. Al llegar a cero llama a `drop` del plugin.

### Errores

- Cada función devuelve `DrynStatus`.
- Si falla, el plugin llama a `host->set_error(codigo, mensaje)`.
- El error llega a DScript como un valor del tipo declarado en `fails`.
- Un pánico de Rust se convierte en el error `PluginPanic`.
- Un pánico **no** tumba la app.

### Hilos

- Por defecto, una función se llama **solo desde el hilo de interfaz**.
- Una función marcada `thread_safe` puede llamarse desde `offload` y desde cualquier hilo.
- El SDK exige que su código sea `Send + Sync` si usa `thread_safe`.
- Un plugin puede crear hilos propios si declara `threads = true`.
- Un plugin **no** modifica `state` ni toca la interfaz. Devuelve valores.

### Asincronía

- Una función `async` del plugin recibe un token de finalización.
- El plugin completa el token con `host->complete(token, valor)` desde cualquier hilo.
- DScript la espera con `await`, como cualquier otra función `async`.
- El plugin **no** usa el ejecutor de Dryn directamente. Usa `host->spawn_blocking` para trabajo largo.
- Un plugin puede traer su propio ejecutor interno, a su costo.

### Retrollamadas (callbacks)

- DScript puede pasar una función a un plugin.
- La función es **enviable** (ver `dscript-spec.md`, sección 12).
- El plugin la guarda como un `DrynHandle`.
- Para llamarla, usa `host->call(handle, args)`. El host la ejecuta en el hilo correcto.
- Una retrollamada nunca se ejecuta dentro de un candado `shared`.

## 8. Capacidades y confianza **[Decidido]**

Un plugin nativo es **código de confianza total**.

- Tiene los mismos permisos que la app.
- Puede leer memoria del proceso. No hay aislamiento.
- No intentes tratarlo como un entorno seguro.

Qué hace Dryn de todas formas:

- La app declara los plugins que usa en `dryn.toml`.
- El plugin declara sus `capabilities`. Es **informativo**, no una barrera.
- `dryn add` y `dryn plugin info` muestran las capacidades y avisan si hay código nativo.
- El payload guarda el hash de cada plugin. El runtime lo verifica al cargar.
- Un plugin distinto del declarado no se carga.

Qué no hace Dryn:

- No aísla un plugin nativo del resto del proceso.
- No audita el código de los plugins.
- No protege contra un plugin malicioso. Eso es responsabilidad del desarrollador.

Los plugins WASM (después de 1.0) sí ofrecen aislamiento real.

## 9. Compilación y distribución **[Riesgo]**

### Compilar

- `dryn plugin build` compila para el equipo actual.
- `dryn plugin build --target <destino>` compila para otro destino.
- Compilar para otras plataformas exige cadenas de herramientas cruzadas.
- Para Android: necesita el NDK. Es una herramienta externa.
- Para macOS e iOS: necesita herramientas de Apple, salvo cruce con esfuerzo extra.
- Dryn **no** puede ocultar este costo. Documenta qué exige cada destino.

**[Abierto]** Servicio o imagen de contenedor para compilar plugins a todos los destinos.
**[Abierto]** Cómo usar `cargo-zigbuild` u otra herramienta de cruce sin complicar la instalación.

### Distribuir

- Un paquete de la comunidad puede incluir **binarios precompilados** para los destinos comunes.
- Cada binario lleva hash y, si es posible, firma.
- `dryn export` toma el binario del destino correcto.
- Si falta el binario de un destino, el comando falla y explica qué hacer.
- Un paquete también puede incluir el código fuente. `dryn export --build-plugins` lo compila.
- Las dependencias de un plugin deben seguir la política de licencias de `CLAUDE.md`.
  `dryn export` incluye sus licencias en el archivo de licencias de terceros.

### Colocación en el paquete final

| Destino | Ubicación del plugin |
|---|---|
| Android | `lib/<abi>/libmi_extension.so` dentro del APK |
| Windows | Junto al ejecutable, dentro del instalador |
| Linux AppImage | **[Abierto]** Nada abre la imagen (registro 0027) |
| macOS | `Contents/Frameworks/` |
| iOS | **No se permite carga dinámica.** Exige compilación completa |

### iOS **[Riesgo]**

- La app debe enlazar el plugin de forma estática.
- Esto obliga a compilar el runtime con el plugin dentro.
- Se pierde la ventaja de la plantilla.
- Alternativa futura: plugin WASM.

Hasta entonces: una app iOS con plugins nativos usa el flujo de compilación completa.
Una app iOS sin plugins nativos usa la plantilla normal.

## 10. Desarrollo y pruebas

- `dryn plugin new <nombre>` crea la estructura.
- `dryn plugin bind` genera el archivo DScript.
- `dryn plugin test` ejecuta pruebas de Rust y pruebas de integración con DScript.
- `dryn plugin info` muestra funciones, tipos, capacidades y destinos.
- En `dryn dev`, cambiar un plugin exige **reiniciar** la app. No hay recarga en caliente nativa.
- El SDK incluye un anfitrión de pruebas (`MockHost`) para probar sin runtime completo.

Pruebas obligatorias para el agente de desarrollo:

- Ida y vuelta de cada tipo de valor por la ABI.
- Pruebas con memoria: sin fugas ni doble liberación (Miri y herramientas de memoria).
- Pánicos que no cruzan la frontera.
- Rechazo de `abi_version` incompatibles.
- Rechazo de declaraciones que no coinciden con el descriptor.
- Llamadas desde varios hilos en funciones `thread_safe`.
- Un plugin de ejemplo que se exporta a todos los destinos en CI.

## 11. Crates

| Crate | Responsabilidad |
|---|---|
| `dryn-plugin-abi` | Definiciones de la ABI de C (cabecera `dryn_plugin.h` generada) |
| `dryn-plugin-sdk` | SDK para autores: macros, tipos seguros, `MockHost` |
| `dryn-plugin-host` | Cargador de plugins dentro del runtime |

Reglas:
- `dryn-plugin-abi` no depende de nada del resto de Dryn.
- La cabecera `dryn_plugin.h` se **genera** y se publica con cada versión.
- Cualquier lenguaje con ABI de C puede crear plugins. Rust es el soportado oficialmente.

## 12. Tipos y conversiones

| DScript | Rust (SDK) | ABI |
|---|---|---|
| `Int` | `i64` | `INT` |
| `Float` | `f64` | `FLOAT` |
| `Bool` | `bool` | `BOOL` |
| `Text` | `&str` / `String` | `TEXT` |
| `Bytes` | `&[u8]` / `Vec<u8>` | `BYTES` |
| `List[T]` | `Vec<T>` | `LIST` |
| `Map[K, V]` | `HashMap<K, V>` | `MAP` |
| `T?` | `Option<T>` | `OPTION` |
| `ref type` | struct con `#[dryn::ref_type]` | `HANDLE` |
| `type` (valor) | struct con `#[dryn::value_type]` | `MAP` por campos |
| `T fails E` | `Result<T, E>` | `DrynStatus` + error |

- Los enteros de otros anchos no se exponen. Usa `i64`.
- `List` y `Map` grandes se copian al cruzar. Para datos grandes, usa `Bytes`.
- Un `Bytes` puede pasarse sin copia como vista de solo lectura durante la llamada.

## 13. Preguntas abiertas

- [ ] Motor de WASM y calendario para plugins portables.
- [ ] Cadena de herramientas para compilar plugins a todos los destinos.
- [ ] Widgets nativos desde plugins (por ejemplo, un visor 3D).
- [ ] Recarga en caliente de plugins.
- [ ] Firma y verificación de binarios de plugins de la comunidad.
- [ ] Versionado de la ABI y política de soporte de versiones antiguas.
- [ ] Soporte oficial de otros lenguajes (C, C++, Zig).
- [ ] Forma exacta de la API `i18n` del host para plugins.
