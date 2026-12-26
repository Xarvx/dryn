<!-- source: CLAUDE.md | hash: 84e869b839b5733f -->

# Dryn

Dryn es un motor en Rust para crear aplicaciones de todo tipo.
Ofrece el rendimiento de Rust con la comodidad del desarrollo web.
No usa web, HTML, CSS ni navegador embebido.
Las apps soportan varios idiomas de forma nativa, con una sección Traducciones en Studio.

> Estado: diseño inicial. Este archivo es un documento vivo.
> Las secciones marcadas como **[Abierto]** esperan una decisión.
> Las secciones marcadas como **[Propuesta]** son una sugerencia revisable.

---

## Documentos del proyecto

Lee el documento que corresponda antes de tocar esa área.
Cada documento tiene un espejo en español en `docs/es/` (mismo nombre de archivo).

| Documento | Contenido |
|---|---|
| `docs/dscript-spec.md` | Lenguaje DScript: sintaxis, tipos, memoria, visibilidad, hilos, texto traducible |
| `docs/payload-spec.md` | Formato `.dpk`, plantillas y exportación |
| `docs/render-spec.md` | Render, texto, diseño, animación, entrada, accesibilidad |
| `docs/tooling-spec.md` | CLI, Studio, bloques, depurador, paquetes |
| `docs/plugins-spec.md` | Extensiones nativas en Rust: ABI, SDK, distribución |
| `docs/services-spec.md` | Multimedia, permisos, notificaciones, sensores |
| `docs/i18n-spec.md` | Soporte nativo de varios idiomas: catálogos, plurales, sección de Studio, CLI |
| `docs/glossary.md` | Términos en inglés y español |
| `docs/roadmap.md` | Hitos, riesgos, Plan B y forma de trabajo |
| `docs/m1-plan.md` | Plan de los prototipos de riesgo de M1 (aprobado) |
| `docs/icons-style.md` | Guía de estilo de iconos de Studio (borrador, revisado por Xarvox por tandas) |
| `docs/reports/` | Informes de los prototipos de M1 |
| `docs/decisions/` | Registros de decisión (uno por decisión importante) |
| `docs/es/` | Espejo en español de cada documento anterior |

Si dos documentos se contradicen, avisa. No elijas en silencio.

---

## Propietario y licencia **[Decidido]**

Registro: `docs/decisions/0001-license-zlib.md`.

- Propietario: **Xarvox**. Derechos de autor: "Xarvox and the Dryn contributors".
- Licencia: **zlib** (SPDX: `Zlib`).
- "Dryn", "DScript" y "Xarvox" son nombres reservados. zlib no concede marcas.
- Cada archivo fuente lleva `// SPDX-License-Identifier: Zlib`.
- Cada `Cargo.toml` declara `license = "Zlib"`.
- Licencias de dependencias permitidas:
  Zlib, MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, CC0-1.0, BSL-1.0.
- Solo los archivos de fuente pueden usar además OFL-1.1 (registro 0008).
- Pide aprobación a Xarvox antes de aceptar MPL-2.0, LGPL, GPL, AGPL o licencias sin SPDX.
- Muchas dependencias exigen aviso en los binarios. `dryn export` debe incluir
  un archivo de licencias de terceros en cada app (candidato: `cargo-about`).
- Audita licencias en CI con `cargo-deny`.
- Las contribuciones se aceptan bajo zlib. Cada commit lleva `Signed-off-by` (DCO).
- Checklist: "License: zlib. Owner: Xarvox (record 0001)".

## Idiomas del proyecto **[Decidido]**

Registro: `docs/decisions/0003-project-languages.md`.

- El **código** va en inglés: identificadores, comentarios y mensajes de commit.
- La **documentación** va en inglés (versión canónica).
- Cada documento tiene además una **versión en español** en `docs/es/`.
- Los ejemplos de código son iguales en ambas versiones, escritos en inglés. Solo la prosa cambia.
- Un cambio en un documento en inglés actualiza su espejo en español **en el mismo cambio**.
- Cada archivo de `docs/es/` empieza con `<!-- source: <ruta del original> | hash: <hash corto> -->`.
- `cargo xtask docs-sync` falla si falta un espejo y avisa si su hash está desactualizado.
- Los marcadores se traducen así: `[Decided]`→`[Decidido]`, `[Proposal]`→`[Propuesta]`,
  `[Open]`→`[Abierto]`, `[Risk]`→`[Riesgo]`. El espejo en español conserva los marcadores en español.
- Usa `docs/glossary.md` para mantener los términos iguales.
- Los textos del producto (mensajes del CLI, del compilador y de Studio) usan el sistema
  de traducción de Dryn (ver `docs/i18n-spec.md`). Idiomas iniciales: inglés (base) y español.

## Regla R-CAMBIOS (prompts de cambios)

Xarvox reporta los cambios con un **prompt de cambios**. Tú los registras. Pasos:

1. Lee el prompt de cambios completo.
2. Revisa si contradice una decisión anterior. Si sí, señálalo y pregunta una vez.
3. Crea un registro de decisión nuevo en `docs/decisions/` con el siguiente número.
   Usa estado `Accepted`, `Proposal` o `Superseded`, según el prompt.
4. Actualiza los documentos afectados **en inglés y en español**.
5. Actualiza `CLAUDE.md` (resumen, tabla y checklist).
6. Actualiza `docs/roadmap.md` si cambia el alcance o el orden.
7. Ejecuta `cargo xtask docs-sync` y las comprobaciones del repositorio.
8. Haz commits con el prefijo `docs:` y firma `-s`.
9. No escribas código del producto, salvo que el prompt lo pida.
10. Informa qué archivos cambiaste y qué dudas quedan.

Un prompt de cambios usa este formato:
`Resumen`, `Decisiones`, `Documentos afectados`, `Impacto en la hoja de ruta`, `Preguntas`.

---

## 1. Visión

- Crear desde un bloc de notas hasta una app tipo Discord o TikTok.
- Dar una herramienta cómoda, sencilla y potente.
- Evitar dolores de cabeza al desarrollador.
- Permitir uso básico y uso avanzado en el mismo motor.
- Las apps soportan varios idiomas de forma nativa, con una sección Traducciones en Studio.

## 2. Qué NO es Dryn

- No es un motor web. No es un clon de Tauri ni de Electron.
- No es un motor de videojuegos.
- No es un Scratch. Los bloques son para apps reales.
- No es una solución de seguridad.
- No es una infraestructura de servidor.

## 3. Principios de diseño

1. Rendimiento primero. Mide antes de optimizar.
2. Bajo consumo de memoria y CPU. Evita capas innecesarias.
3. Facilidad por defecto. Potencia disponible bajo demanda.
4. Una sola fuente de verdad por concepto.
5. Cero magia oculta. El comportamiento debe ser predecible.
6. El desarrollador conserva la libertad. Nada es obligatorio.
7. Mantén solo dos lenguajes: Rust y DScript.

## 4. Lenguajes

Dryn tiene dos lenguajes oficiales y una vista visual.

| Capa | Rol | Estado |
|---|---|---|
| Rust | Lenguaje del motor y de extensiones nativas | Opcional para el usuario |
| DScript | Lenguaje propio de Dryn | Opcional para el usuario |
| Bloques | Vista visual de DScript | Opcional para el usuario |

### Nomenclatura **[Decidido]**

Registro: `docs/decisions/0002-naming.md`.

- **Dryn** es el motor y el conjunto de herramientas.
- **DScript** es el lenguaje de programación.
- **Bloques** son la vista visual de DScript. No son un tercer lenguaje.
- **Dryn Studio** es el editor gráfico.

### Regla central de los bloques

- Un bloque es igual a escribir DScript.
- Los bloques no tienen semántica propia.
- Los bloques y DScript comparten el mismo AST.
- Todo programa en bloques se convierte a DScript sin pérdida.
- Todo programa en DScript se muestra como bloques.
- No mantengas un tercer lenguaje.

### Ejecución de DScript **[Decidido]**

Claude toma esta decisión. El dueño del proyecto delegó las decisiones técnicas de Rust.

- DScript se compila a **bytecode**.
- La VM es de registros (registro 0011).
- Una **VM propia** ejecuta el bytecode dentro del runtime de Dryn.
- La VM va incluida en las plantillas precompiladas (ver sección 6.1).
- El usuario de DScript nunca invoca el compilador de Rust.
- No uses JIT. iOS lo prohíbe y complica la seguridad.
- El tipado es **estático con inferencia de tipos**.
  - El usuario casi nunca escribe tipos.
  - Los errores aparecen antes de ejecutar.
  - El bytecode tipado es más rápido.
- El estado de la interfaz es **reactivo** por defecto.
- La concurrencia usa **async/await** simple. No expongas hilos al usuario básico.

Razones:

- Compilar es rápido: solo se genera bytecode.
- El mismo bytecode corre en todas las plataformas.
- Encaja con el empaquetado por plantillas.
- La recarga en caliente es directa.

### Interoperabilidad con Rust **[Decidido]**

- **Ruta rápida (por defecto):** DScript y bloques. Sin compilar Rust.
- **Ruta nativa (opcional):** el usuario escribe extensiones en Rust.
  - Se compilan como plugin.
  - Solo esta ruta exige el compilador de Rust.
  - Cachea las dependencias para acelerar la compilación.
- **[Decidido]** Plugins nativos con ABI de C estable y un SDK con macros. Ver `docs/plugins-spec.md`.
  - Versión 1: solo plugins nativos. Después de 1.0: plugins WASM portables (explorar).
  - Un plugin nativo es código de confianza total. No hay aislamiento.
  - iOS no permite plugins nativos dinámicos. Exige compilación completa.
- **[Decidido]** Modelo de hilos (detalle en la sección 12 de `docs/dscript-spec.md`):
  - La interfaz corre en un solo hilo. `state` solo se toca ahí.
  - `spawn` crea tareas cooperativas. No crea hilos.
  - `offload` ejecuta trabajo pesado en un grupo de hilos y vuelve a la interfaz.
  - Los hilos no comparten memoria. Se envían valores (`Sendable`) o mensajes por canales.
  - `shared type` permite memoria compartida con candado automático.
  - No hay `await` dentro de métodos `shared` ni llamadas anidadas entre `shared`.
- **[Decidido]** Implementación sugerida del modelo de hilos:
  - Una VM con montón propio (isolate) por hilo. Conteo no atómico dentro del hilo.
  - Conteo atómico solo en objetos `shared` y buffers enviados.
  - Hilo de interfaz con ejecutor local. Grupo de hilos con `tokio` para `offload`.
  - El verificador de la VM valida que solo valores enviables crucen hilos.
- **[Decidido]** Existe un borrador de DScript en `docs/dscript-spec.md`.
  - Sintaxis por indentación. Todo bloque se abre con `:`.
  - Los identificadores pueden usar Unicode (UAX #31) (registro 0007).
  - Sin `;` y sin llaves de bloque.
  - Visibilidad real: privado por defecto, `pub(pkg)` y `pub`.
  - El compilador y el verificador de la VM imponen la visibilidad.
  - La visibilidad no es seguridad total. Ver sección 8.
  - Memoria sin recolector: liberación por alcance y conteo de referencias.
  - `type` es valor. `ref type` es objeto. `weak` rompe ciclos.
  - Lee el borrador antes de tocar el lenguaje.

## 5. Interfaz y renderizado

- Dryn usa un renderizador propio. No usa webview.
- El renderizador da el mismo resultado en todas las plataformas.
- La interfaz se describe de forma declarativa.
- El motor calcula el diseño (layout) sin depender de CSS.
- Soporta texto complejo, entrada de texto y accesibilidad.

El diseño completo está en `docs/render-spec.md`. Léelo antes de tocar el render.
Resumen:

- **[Decidido]** Dibuja solo cuando algo cambia. Sin bucle continuo.
- **[Decidido]** Hilo de interfaz y hilo de render separados. La lista de dibujo es inmutable.
- **[Decidido]** Backend GPU (`wgpu`) y backend CPU de respaldo desde el inicio.
- **[Decidido]** Diseño tipo flex y grid sobre una interfaz propia (candidato `taffy`).
- **[Decidido]** El diseño usa propiedades lógicas (`start`, `end`) y se refleja en idiomas de derecha a izquierda.
- **[Decidido]** Las animaciones se interpolan en el motor, sin VM por fotograma.
- **[Decidido]** Accesibilidad desde el diseño: cada widget declara su semántica.
- **[Decidido]** GPU de bajo consumo por defecto y Direct3D 12 en Windows (registros 0009 y 0018).
- **[Riesgo]** Texto, IME y teclado móvil. Haz los prototipos P1 a P6 antes de construir encima.
- Los nombres de crates son candidatos. Compáralos antes de elegir.

### Puntos críticos que no se deben olvidar **[Abierto]**

- Accesibilidad (lectores de pantalla). Evalúa `AccessKit`.
- Entrada de texto con IME (chino, japonés, coreano, emojis).
- Renderizado de texto: shaping, bidireccional, fuentes del sistema.
- Selección, copiar y pegar, arrastrar y soltar.
- Ventanas, menús nativos y notificaciones por plataforma.
- Diálogos de archivos y permisos del sistema.

## 6. Multiplataforma

Plataformas objetivo: Windows, Linux, macOS, Android, iOS.

### Modos de interfaz

1. **Unificado (por defecto):** una interfaz para todas las plataformas.
2. **Escritorio y móvil:** una interfaz para escritorio y otra para móvil.
3. **Por plataforma:** hasta 5 interfaces independientes.
   - Android, iOS, Windows, Linux, macOS.

### Reglas

- La lógica de la app se comparte entre todas las interfaces.
- Solo la capa de vista cambia entre plataformas.
- El desarrollador elige el modo por proyecto.
- Cambiar de modo no debe obligar a reescribir la lógica.
- Una plataforma sin interfaz propia usa la interfaz por defecto.

**[Abierto]** Definir cómo se declaran las variantes de interfaz.
**[Abierto]** Definir exportación: binario, instalador, AAB/APK, IPA.

## 6.1 Empaquetado por plantillas **[Decidido]**

Dryn no compila una app completa por plataforma.
Dryn usa **plantillas precompiladas** y **inyecta** el contenido de la app.

### Idea central

- El proyecto de Dryn publica un **runtime** precompilado por plataforma.
- El runtime incluye renderizador, VM y librerías.
- La app del usuario es un **payload**: bytecode, recursos y configuración.
- `dryn export` inyecta el payload en la plantilla.
- El resultado es un paquete utilizable en su plataforma.
- La plantilla no cambia entre apps. Solo cambia el payload.

### Formato del payload

El detalle completo está en `docs/payload-spec.md`. Léelo antes de tocar `dryn-pack`.
Resumen:

- Archivo `.dpk` con cabecera, secciones, índice y cola.
- Plantillas en perfil `release` y perfil `dev` (con recarga en caliente).
- Modos de inyección: `asset`, `bundle`, `overlay`, `sidecar`.
- Salida determinista. Una prueba exporta dos veces y compara bytes.
- Hay puntos de riesgo técnico marcados **[Riesgo]**. Valídalos con prototipos pequeños primero.
- Los catálogos de idiomas y los datos regionales recortados viajan en el payload (ver `docs/i18n-spec.md`).

- Usa un contenedor propio con versión, índice y suma de verificación.
- Comprime los recursos.
- El runtime lee el payload desde una ubicación fija y documentada.
- Separa el payload del código. Así la plantilla se reutiliza sin recompilar.

### Flujo por plataforma

| Destino | Plantilla | Pasos de `dryn export` |
|---|---|---|
| Android `.apk` | APK base con runtime nativo | Inyectar payload y recursos, alinear, firmar |
| Android `.aab` | AAB base | Inyectar, empaquetar, firmar |
| Windows `.exe` | Ejecutable base | Inyectar payload, personalizar icono y metadatos, firmar (opcional) |
| Windows `.msi` | MSI base | Inyectar archivos, generar instalador, firmar (opcional) |
| Linux AppImage | Ejecutable base | Inyectar payload, añadir una imagen con el icono y los datos de la app |
| macOS `.app` / `.dmg` | Bundle base | Inyectar, firmar, notarizar (opcional) |
| iOS `.ipa` | IPA base | Inyectar, firmar con certificado del usuario |

### Reglas

- Firma **después** de inyectar. Inyectar invalida firmas previas.
- Soporta firma de **depuración** y de **release**.
  - Depuración: genera una clave local automáticamente.
  - Release: usa la clave del desarrollador.
- Nunca guardes claves privadas dentro del payload ni en logs.
- Implementa alineado y firma en **Rust puro** cuando sea posible.
  - Así el usuario no instala Java, Android SDK ni herramientas extra.
  - Evalúa crates existentes antes de escribir código propio.
- Todo paso debe ser **determinista**. La misma entrada produce el mismo paquete.
- Exportar debe tardar segundos. Mide y vigila este tiempo.
- Cada plantilla lleva versión. `dryn export` valida la compatibilidad.
- Si falta una plantilla, `dryn export` la descarga y la cachea.
- Verifica la suma de las plantillas descargadas.
- Cada exportación incluye un archivo de licencias de terceros.

### Límites conocidos

- **iOS y macOS:** firmar exige certificados de Apple del desarrollador.
  Dryn automatiza el proceso, pero no puede evitar ese requisito.
- **Extensiones nativas en Rust:** obligan a compilar. Es la ruta lenta.
- **Tiendas de apps:** pueden pedir revisiones propias. Dryn no las controla.
- Se compila el runtime una vez por versión de Dryn, en CI, para todas las plataformas.

**[Abierto]** Definir qué crates usar para ZIP, firma de APK y MSI.
**[Decidido]** Las plantillas se publican en las releases de GitHub (registro 0024).
**[Decidido]** Una clave Ed25519, guardada en GitHub, firma las plantillas. `dryn export` la comprueba (registro 0025).
**[Abierto]** Definir si las plantillas se versionan junto al motor o por separado.

## 7. Red y datos

- Soporta peticiones HTTP y HTTPS.
- Soporta WebSocket y flujos en tiempo real.
- Soporta JSON y formatos binarios comunes.
- Soporta almacenamiento local (archivos y base de datos embebida).
- Ofrece una API asíncrona simple para el usuario.
- Usa TLS probado de la comunidad. No implementes criptografía propia.

**[Decidido]** Runtime asíncrono: `tokio`.
**[Decidido]** Cliente HTTP: `reqwest` con `rustls`. Evita depender de OpenSSL.
**[Abierto]** Revisar el tamaño del binario resultante y recortar si pesa demasiado.
**[Decidido]** Multimedia y servicios del sistema: ver `docs/services-spec.md`.
- Usa los decodificadores y las APIs del sistema primero.
- Cada módulo es un `feature`. Una app sin vídeo no paga su costo.
- Los permisos se declaran con motivo en `dryn.toml` y se piden al momento de usarlos.
- **[Riesgo]** Vídeo como textura de GPU, cámara multiplataforma y feeds de vídeo.
**[Decidido]** Idiomas y traducción: ver `docs/i18n-spec.md`.

## 8. Seguridad: alcance y límites

- Dryn NO reemplaza la encriptación.
- Dryn NO promete datos totalmente seguros.
- Dryn NO ofrece infraestructura de seguridad.
- Cada desarrollador aporta su propia encriptación e infraestructura.
- Dryn ofrece herramientas cómodas para integrarlas.
- Usa solo librerías criptográficas auditadas. Nunca escribas criptografía propia.
- Documenta este límite de forma clara para los usuarios.
- Un plugin nativo tiene confianza total. Dryn no lo aísla.
- `secure` solo envuelve el llavero del sistema. No es cifrado propio.

Esto no elimina la seguridad básica del motor:

- Escribe Rust seguro. Justifica cada bloque `unsafe`.
- Valida toda entrada externa.
- No registres secretos en logs.
- Mantén dependencias actualizadas y revisadas.

## 9. Arquitectura **[Propuesta]**

Workspace de Cargo con crates pequeños y separados.

```
dryn/
├── crates/
│   ├── dryn-core/       # Tipos base, eventos, estado reactivo
│   ├── dryn-render/     # Renderizador propio
│   ├── dryn-layout/     # Motor de diseño
│   ├── dryn-text/       # Fuentes, forma de texto, edición, IME
│   ├── dryn-anim/       # Animaciones nativas
│   ├── dryn-ui/         # Widgets y árbol de interfaz
│   ├── dryn-platform/   # Ventanas, entrada, sistema (por plataforma)
│   ├── dryn-net/        # HTTP, WebSocket
│   ├── dryn-dscript/    # Lexer, parser, AST, compilador a bytecode
│   ├── dryn-vm/         # Máquina virtual de bytecode
│   ├── dryn-runtime/    # Runtime que se precompila como plantilla
│   ├── dryn-pack/       # Payload, inyección, alineado y firma
│   ├── dryn-plugin-abi/ # ABI de C de los plugins
│   ├── dryn-plugin-sdk/ # SDK para autores de plugins
│   ├── dryn-plugin-host/# Cargador de plugins del runtime
│   ├── dryn-media/      # Imágenes, audio y vídeo
│   ├── dryn-camera/     # Cámara y micrófono
│   ├── dryn-services/   # Permisos, notificaciones, sensores
│   ├── dryn-i18n/       # Catálogos, plurales, formatos, locale
│   ├── dryn-blocks/     # Editor visual sobre el AST
│   ├── dryn-cli/        # Comandos: nuevo, ejecutar, exportar
│   ├── dryn-fmt/        # Formateador oficial
│   ├── dryn-lsp/        # Servidor de lenguaje
│   ├── dryn-dap/        # Adaptador de depuración
│   ├── dryn-pkg/        # Gestor de paquetes
│   └── dryn-studio/     # Editor gráfico del motor
├── xtask/               # Tareas del repositorio (docs-sync)
├── docs/
├── examples/
└── CLAUDE.md
```

Reglas de dependencia:

- `dryn-core` no depende de ningún otro crate de Dryn.
- `dryn-dscript` no depende de `dryn-render`.
- `dryn-blocks` solo depende del AST de `dryn-dscript`.
- El código específico de plataforma vive solo en `dryn-platform`.

## 10. Herramientas del desarrollador

- **CLI:** crear, ejecutar, empaquetar y exportar proyectos.
- **Dryn Studio:** editor gráfico con vista de diseño, código y bloques.
- **Recarga en caliente:** cambios visibles sin reiniciar la app.
- **Depurador y perfilador:** visibles en el editor.
- **Mensajes de error claros:** indica causa y solución.
- **Traducciones:** sección de primer nivel en Studio y comandos `dryn i18n`.

El diseño completo está en `docs/tooling-spec.md`. Léelo antes de tocar el CLI, Studio o los bloques.
Resumen:

- **[Decidido]** Todo lo que hace Studio se puede hacer desde el CLI.
- **[Decidido]** Código, bloques y diseño visual editan el mismo AST. No hay formato propio.
- **[Decidido]** Los bloques se generan desde las firmas y los comentarios `##`.
- **[Decidido]** Studio se escribe primero en Rust con `dryn-ui`. Luego migra partes a DScript.
- **[Decidido]** Sin telemetría por defecto.
- **[Decidido]** `dryn-lsp` y `dryn-dap` permiten usar editores externos.
- **[Riesgo]** Desarrollo móvil (adb, iOS) y el editor de código como widget propio.

## 11. Convenciones de código (Rust)

- Usa Rust estable. Fija la versión en `rust-toolchain.toml`.
- Usa edición 2021 o superior.
- Ejecuta `cargo fmt` antes de cada commit.
- Ejecuta `cargo clippy -- -D warnings` antes de cada commit.
- Ejecuta `cargo test --workspace` antes de cada commit.
- Evita `unwrap()` y `expect()` en código de librería.
- Usa `Result` con errores tipados (`thiserror`).
- Documenta toda API pública con `///`.
- Escribe pruebas junto al código que cambias.
- Mide el rendimiento con `criterion` en rutas críticas.
- Nombra tipos y escribe código, comentarios y commits en inglés.
  La documentación es en inglés con espejo en español (ver Idiomas del proyecto).

## 12. Roles y reglas de trabajo

### Roles

- **Diseño:** define la arquitectura, DScript y las decisiones. No escribe el motor.
- **Desarrollo:** otro agente implementa el motor según este archivo y `docs/`.
- **Dueño del proyecto:** fija la visión y aprueba las decisiones.

Reglas entre roles:

- El agente de desarrollo trata este archivo como fuente de verdad.
- El agente de desarrollo no cambia una decisión **[Decidido]** por su cuenta.
- Si una decisión resulta inviable, el agente documenta el problema y propone una alternativa.
- El agente de desarrollo no inventa sintaxis de DScript. Consulta `docs/dscript-spec.md`.
- Toda desviación aprobada se registra en este archivo.
- Si el código y la especificación difieren, abre un aviso. No elijas en silencio.

### Reglas para cualquier agente
- Respeta la sección 2 (lo que Dryn no es).
- No agregues dependencias web (webview, HTML, CSS, JS).
- Pregunta antes de decidir un punto marcado como **[Abierto]**.
- Propón varias opciones con ventajas y costos.
- Prefiere cambios pequeños y verificables.
- Actualiza este archivo cuando se tome una decisión.
- No inventes APIs de DScript. Pide la especificación.
- Mantén una sola semántica entre bloques y DScript.
- El dueño del proyecto sabe poco de Rust. Delegó los detalles técnicos.
- Explica cada decisión técnica en lenguaje simple y con su razón.
- Registra cada decisión en este archivo como **[Decidido]**.
- El proyecto es público y de código abierto. Escribe pensando en contribuidores externos.
- No dependas de herramientas privadas ni de servicios de pago.
- Protege la ruta rápida. Ninguna función nueva debe exigir compilar Rust al usuario básico.
- Mantén las plantillas y el payload desacoplados.
- No agregues funciones de seguridad que prometan protección total.

## 13. Hoja de ruta **[Propuesta]**

El detalle completo está en `docs/roadmap.md`. Léelo antes de empezar un hito.

Estrategia:

- Prueba lo difícil con prototipos antes de construir encima.
- Haz una rebanada vertical (de punta a punta) antes de ampliar.
- Escritorio primero. Móvil después.
- Cada hito termina con una demo ejecutable y un informe corto.
- Los formatos son inestables hasta la versión 1.0.

Hitos:

| Hito | Resultado |
|---|---|
| M0 | Repositorio, CI y reglas |
| M1 | Prototipos de riesgo e informes |
| M2 | Lenguaje mínimo: `dryn run hola.ds` |
| M3 | UI mínima en escritorio: app "Contador" |
| M4 | Empaquetado de escritorio: "Bloc de notas" como `.exe` y AppImage |
| M5 | Recarga en caliente y servidor de lenguaje |
| M6 | Bloques y Studio mínimo |
| M7 | Red, datos, concurrencia e i18n |
| M8 | Android |
| M9 | macOS, iOS e instaladores |
| M10 | Variantes, accesibilidad completa y multimedia |
| M11 | Versión 1.0 |

Primer hito de producto: una app tipo bloc de notas en DScript, exportada como ejecutable (M4).

## 14. Decisiones abiertas (resumen)

- [x] Licencia: zlib. Propietario: Xarvox (registro 0001).
- [x] Nomenclatura: Dryn (motor) y DScript (lenguaje) (registro 0002).
- [x] Idiomas del proyecto: inglés canónico, espejo en español (registro 0003).
- [x] i18n nativo con sección Traducciones en Studio (registro 0004).
- [x] BSL-1.0 añadida a las licencias de dependencias permitidas (registro 0005).
- [x] `symphonia` (MPL-2.0) permitido solo en experimentos (registro 0006).
- [x] Reglas léxicas de DScript e identificadores Unicode (registro 0007).
- [x] OFL-1.1 solo para fuentes (registro 0008).
- [x] Valores por defecto de render: GPU de bajo consumo, Direct3D 12 en Windows (registro 0009).
- [x] M2 empieza con M1 abierto (registro 0010).
- [x] `not`, `print` y VM de registros (registro 0011).
- [x] El largo de una lista es `len()` (registro 0012).
- [x] Un tipo de un campo puede omitir su nombre (registro 0013).
- [x] Las fugas por ciclos se avisan al ejecutar (registro 0014).
- [x] Operaciones de `Map`: `m[clave]` es `V?`, `remove`, `len`, claves en orden (registro 0015).
- [x] M2 (lenguaje mínimo) está cerrado (registro 0016).
- [ ] Análisis de ciclos al compilar.
- [x] Ejecución de DScript: bytecode y VM propia.
- [x] Tipado: estático con inferencia.
- [x] Runtime asíncrono y cliente HTTP: `tokio` y `reqwest`.
- [x] Empaquetado por plantillas con payload inyectado.
- [x] Modelo de hilos: aislados, con mensajes, y `shared` con candado automático.
- [ ] Sintaxis y especificación de DScript (borrador 0.3 existe).
- [x] Formato del payload `.dpk` y modos de inyección (borrador en `docs/payload-spec.md`).
- [x] ABI de plugins (borrador en `docs/plugins-spec.md`).
- [x] Herramientas: CLI, Studio, bloques, LSP y depurador (borrador en `docs/tooling-spec.md`).
- [ ] Flujo de desarrollo móvil (adb, instalación por red, iOS).
- [ ] Registro público de paquetes y su seguridad.
- [ ] Crates de ZIP, firma de APK y MSI.
- [x] CI de plantillas: publica plantillas firmadas en las releases de GitHub (registros 0024 y 0025).
- [x] Primera versión preliminar: `0.1.0-alpha.1`, con `dryn.exe` y la plantilla (registro 0026).
- [x] Arquitectura de render, diseño y animación (borrador en `docs/render-spec.md`).
- [x] Accesibilidad desde el diseño (puente: AccessKit, registro 0017).
- [x] Bibliotecas de dibujo, texto y ventanas para escritorio (registro 0017).
- [x] La GPU dibuja por defecto; meta de memoria de 150 MB (registro 0018).
- [x] Un componente avisa a su padre con `event` y `emit` (registro 0019).
- [x] `label` y `placeholder` de un campo de texto (registro 0020).
- [x] Tareas y el módulo `files` antes de M7 (registro 0021).
- [x] M3 (UI mínima en escritorio) queda cerrado, con sus reglas de interfaz y `arboard` (registro 0022).
- [x] Bibliotecas y primeras reglas para empaquetar (registro 0023).
- [x] `icon` de una app: un PNG cuadrado (registro 0024).
- [x] Dryn arranca sus propias AppImage, sin el programa oficial (registro 0027).
- [ ] Dónde van los plugins nativos en una AppImage (registro 0027).
- [ ] Cómo lleva un valor un evento de un componente.
- [ ] Nombre del ajuste de proyecto que elige la CPU.
- [ ] Soporte real de IME y teclado móvil (riesgo alto).
- [x] Diseño de multimedia y servicios (borrador en `docs/services-spec.md`).
- [ ] Bibliotecas finales de vídeo, cámara y textura externa (decidir tras los prototipos M-1 a M-6).
- [ ] Sintaxis de variantes de interfaz por plataforma.
- [ ] Formatos de exportación por plataforma.
- [ ] Política de uso de la marca (logo y nombre en forks).
- [ ] Preguntas abiertas de i18n (ver `docs/i18n-spec.md`, sección 11).

## 15. Glosario

Ver también `docs/glossary.md` (términos en inglés y español).

- **Dryn:** el motor completo.
- **DScript:** el lenguaje de programación de Dryn.
- **Bloque:** representación visual de una construcción de DScript.
- **AST:** árbol sintáctico compartido por DScript y bloques.
- **Dryn Studio:** editor gráfico del motor.
- **Variante de interfaz:** vista específica de una plataforma.
