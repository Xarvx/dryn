<!-- source: docs/tooling-spec.md | hash: 17761571ded65a65 -->

# Herramientas del desarrollador de Dryn (borrador 0.2)

Ruta sugerida en el repositorio: `docs/tooling-spec.md`.

> Estado: borrador. Todo puede cambiar.
> **[Decidido]** = decisión tomada.
> **[Propuesta]** = sugerencia revisable.
> **[Abierto]** = pregunta pendiente.
> **[Riesgo]** = punto técnico difícil. Haz un prototipo antes de construir encima.

---

## 1. Objetivo

- Crear una app sin dolores de cabeza.
- Ir de la idea a una app corriendo en menos de un minuto.
- Ver los cambios al instante.
- Permitir código, bloques y diseño visual sobre el **mismo programa**.
- Dar errores que explican qué pasó y cómo arreglarlo.
- Funcionar con editores externos, no solo con Dryn Studio.
- Traducir una app dentro de Dryn, sin hojas de cálculo ni herramientas externas.

## 2. Piezas **[Decidido]**

| Pieza | Función |
|---|---|
| `dryn` (CLI) | Comando único para crear, ejecutar, probar y exportar |
| Dryn Studio | Editor gráfico con código, bloques y diseño visual |
| `dryn-lsp` | Servidor de lenguaje para editores externos |
| `dryn-dap` | Adaptador de depuración para editores externos |
| `dryn fmt` | Formateador oficial |
| Gestor de paquetes | Dependencias y publicación (integrado en el CLI) |

Reglas:

- El CLI es la base. Studio y los editores externos usan el mismo núcleo.
- Ninguna función existe solo en Studio. Todo se puede hacer desde el CLI.
- Las herramientas comparten el parser y el AST de `dryn-dscript`.
- Se instala un solo binario `dryn`. Las plantillas se descargan al necesitarlas.

## 3. Estructura de un proyecto **[Decidido]**

```
my_app/
├── dryn.toml          # project configuration
├── dryn.lock          # exact dependency versions
├── src/
│   ├── main.ds        # entry component
│   └── notes.ds
├── assets/            # images, fonts, sounds
├── i18n/              # translation catalogs (one file per language)
├── tests/
├── native/            # Rust extensions (optional)
└── .gitignore
```

### `dryn.toml`

```
[app]
id = "com.example.notes"
name = { en = "Notes", es = "Notas" }   # a plain string also works
version = "0.1.0"
entry = "main.Notepad"
icon = "assets/icon.png"               # square PNG, at least 256 pixels (record 0024)

[i18n]
default = "en"                       # source language
languages = ["en", "es", "ar"]       # BCP 47 tags
fallback = { "es-MX" = "es" }        # regional fallbacks
require_complete = ["en", "es"]      # export fails if these are incomplete

[ui]
mode = "unified"            # unified | split | per-platform

[permissions]
network = true
files = "user-picked"

[targets.android]
min_sdk = 24

[targets.windows]
installer = "msi"

[signing.android]
debug = "auto"
release = { keystore = "env:DRYN_ANDROID_KEYSTORE" }

[dependencies]
# name = "version"
```

Reglas:

- **Nunca guardes claves ni contraseñas en `dryn.toml`.**
- Las claves se referencian por variable de entorno o por el llavero del sistema.
- `dryn.toml` es fácil de leer y de versionar.
- El modo `unified`, `split` o `per-platform` coincide con la sección 6 de `CLAUDE.md`.
- Los motivos de permisos pueden ser un mapa por idioma o una clave de `i18n`.

## 4. Comandos del CLI **[Decidido]**

| Comando | Función |
|---|---|
| `dryn new <nombre>` | Crea un proyecto desde una plantilla |
| `dryn run` | Compila y ejecuta en el equipo actual |
| `dryn dev` | Ejecuta con recarga en caliente |
| `dryn check` | Revisa tipos, visibilidad, concurrencia y traducciones sin ejecutar |
| `dryn build` | Genera el payload `.dpk` |
| `dryn export <destino>` | Genera APK, EXE, MSI, AppImage, etc. |
| `dryn test` | Ejecuta las pruebas |
| `dryn fmt` | Da formato al código |
| `dryn doc` | Genera documentación desde los comentarios `##` |
| `dryn add <paquete>` | Agrega una dependencia |
| `dryn remove <paquete>` | Quita una dependencia |
| `dryn inspect <archivo.dpk>` | Muestra el contenido de un payload, también dentro de un `.exe` exportado |
| `dryn explain <código>` | Explica un código de error |
| `dryn doctor` | Revisa el entorno y sugiere arreglos |
| `dryn keys` | Crea y lista claves de firma |
| `dryn templates` | Lista, descarga y limpia plantillas |
| `dryn plugin` | Crea, enlaza, prueba y compila plugins (ver `plugins-spec.md`) |
| `dryn i18n …` | Comandos de traducción (ver abajo) |
| `dryn studio` | Abre Dryn Studio |
| `dryn self update` | Actualiza Dryn |

### Comandos `dryn i18n` **[Decidido]**

| Comando | Función |
|---|---|
| `dryn i18n extract` | Busca `t"..."` y `t("...")` y actualiza el archivo fuente. Marca claves sin uso |
| `dryn i18n check` | Faltantes, desactualizadas, marcadores y plurales. Código de salida distinto de cero. `--strict` |
| `dryn i18n add-lang <tag>` | Agrega un idioma |
| `dryn i18n remove-lang <tag>` | Quita un idioma |
| `dryn i18n stats` | Progreso por idioma |
| `dryn i18n export --format po\|xliff\|csv\|json [--missing-only]` | Exporta |
| `dryn i18n import <archivo>` | Importa |
| `dryn i18n pseudo` | Genera el idioma de pseudo-localización |
| `dryn i18n sort` | Ordena las claves |

- `dryn check` incluye las comprobaciones de i18n.
- `dryn export` falla si algún idioma de `require_complete` está incompleto.
- Diseño completo en `i18n-spec.md`.

Reglas:

- Todos los comandos tienen `--help` claro y ejemplos.
- La salida para personas es legible. La salida para máquinas usa `--json`.
- Un comando que falla devuelve un código de salida distinto de cero.
- Los comandos no piden confirmación salvo acciones destructivas.
- Todos funcionan sin conexión si las dependencias y plantillas ya están en caché.
- Los mensajes del CLI usan el sistema de traducción de Dryn (inglés base, español incluido).

## 5. Ciclo de desarrollo

### Recarga en caliente **[Decidido]**

`dryn dev` usa la plantilla de perfil `dev` (ver `payload-spec.md`).

1. Observa los archivos del proyecto.
2. Recompila solo los módulos que cambiaron.
3. Envía los trozos de bytecode nuevos al runtime.
4. El runtime reemplaza el código sin reiniciar.
5. La app **conserva su estado** si los tipos del `state` no cambiaron.
6. Si cambiaron, reinicia ese componente y avisa por qué.

Metas:
- Menos de 200 ms desde guardar hasta ver el cambio en escritorio.
- Los errores de compilación aparecen sobre la ventana, sin cerrar la app.
- Los cambios en archivos de traducción también se recargan sin reiniciar.

### Dispositivos móviles **[Riesgo]**

Cómo llega la plantilla `dev` al teléfono:

- **Android por USB:** requiere `adb`. Es una herramienta externa.
- **Android por red:** el CLI muestra un código QR. El teléfono descarga e instala el APK.
- **iOS:** requiere certificado de Apple y herramientas del sistema. Es el caso más difícil.

Una vez instalada la plantilla `dev`, los cambios llegan por red local.
No hay que reinstalar con cada cambio.

**[Abierto]** Soporte de `adb` como opcional frente a instalación solo por red.
**[Abierto]** Flujo de desarrollo en iOS desde Linux y Windows.

## 6. Dryn Studio **[Decidido]**

### Qué es

- Un editor gráfico para todo el ciclo: escribir, diseñar, traducir, probar, depurar y exportar.
- Se construye con las crates del propio motor (`dryn-ui`, `dryn-render`).
- No usa web ni un navegador embebido.

### Vistas

| Vista | Función |
|---|---|
| Código | Editor de texto con resaltado, autocompletado y errores |
| Bloques | Editor visual de bloques sobre el AST |
| Diseño | Lienzo visual para armar la interfaz |
| Traducciones | Tabla para traducir la app (ver sección 6.1) |
| Dividida | Dos vistas a la vez (por ejemplo código y vista previa) |

- Código, Bloques y Diseño editan **el mismo archivo**.
- Cambiar de vista no pierde nada.
- Cada archivo recuerda su vista.
- **Traducciones** es una sección de primer nivel, al mismo nivel que Código, Bloques y Diseño.
  Edita los archivos `i18n/` del proyecto.

### Paneles

- **Archivos:** árbol del proyecto.
- **Vista previa:** la app corriendo con el runtime real, no una simulación.
  - Selector de plataforma (Android, iOS, Windows, Linux, macOS).
  - Selector de tamaño de pantalla y rotación.
  - Selector de tema claro y oscuro.
  - **Selector de idioma**, con interruptores de pseudo-localización y de derecha a izquierda.
  - Simulación de áreas seguras y teclado.
- **Propiedades:** edita las propiedades del widget seleccionado.
- **Inspector:** árbol de widgets, árbol semántico y valores de `state`.
- **Consola:** registros de la app y errores.
- **Red:** peticiones HTTP y WebSocket de la app, con su contenido.
- **Depurador:** puntos de parada, pasos, pila, variables, tareas e hilos.
- **Rendimiento:** tiempo de fotograma, CPU, memoria, objetos vivos y ciclos.
- **Exportar:** asistente para cada destino, firma y claves.
- **Ayuda:** documentación y ejemplos, con búsqueda.

### 6.1 Sección "Traducciones" **[Decidido]**

Diseño completo en `i18n-spec.md`, sección 7. Resumen:

- **Tabla:** filas = claves, columnas = idiomas. Edición en la celda.
  Navegación con teclado: ir a la siguiente traducción pendiente.
- **Filtros:** faltantes, desactualizadas, borradores, sin uso, errores de marcadores,
  por archivo, pantalla o componente. Búsqueda de texto.
- **Progreso:** barra por idioma y estado de "listo para publicar" según `require_complete`.
- **Panel de detalle:** texto original, descripción y contexto, longitud máxima,
  marcadores con tipo, **dónde se usa** (clic para ir al código, bloque o diseño),
  editor de plurales con las categorías que exige cada idioma y vista previa con valores de ejemplo.
- **Edición en contexto:** en la vista previa, clic en cualquier texto traducido para editar su traducción.
- **Detección de desbordes:** avisa cuando un texto traducido se corta, con captura de pantalla.
- **Asistente para agregar un idioma:** etiquetas, respaldo y categorías de plural.
- **Memoria de traducción y glosario:** sugiere traducciones ya usadas.
- **Revisión:** estados `draft`, `translated`, `approved`, `outdated`. Comentarios por clave. Funciona con Git.
- **Importar y exportar** (opcional): PO, XLIFF 2.x, CSV y JSON.
- **Traducción automática:** no viene integrada. Solo mediante un plugin con la clave del usuario.
  Studio nunca envía textos sin consentimiento explícito.
- Deshacer y rehacer. Accesible con teclado y lector de pantalla.
- Studio y el CLI usan este mismo sistema para sus propios textos.

### Construcción de Studio **[Decidido]**

- Fase inicial: Studio se escribe en **Rust**, usando directamente `dryn-ui`.
- Fase madura: partes de Studio pasan a **DScript** para probar el motor con un caso real.
- El editor de código es un widget complejo. Planifícalo como proyecto propio. **[Riesgo]**
- Reutiliza `dryn-text` para el texto y la edición.

### Estado del proyecto en Studio

- Guarda la disposición de paneles por proyecto y por usuario.
- No guarda datos fuera del equipo del usuario.
- **Sin telemetría por defecto.** Cualquier envío de datos pide consentimiento claro.

## 7. Editor de bloques **[Decidido]**

### Idea central

Un bloque es un **nodo del AST** de DScript.
El editor de bloques es una vista proyectada del AST.
No existe un segundo programa en bloques.

### Reglas

- Todo programa en DScript se puede ver como bloques.
- Todo programa en bloques se puede ver como DScript.
- La conversión no pierde comentarios ni orden.
- El código generado usa el formato canónico de `dryn fmt`.
- El AST guarda comentarios y líneas en blanco ("trivia") para volver al texto sin cambios inesperados.
- Una prueba automática verifica ida y vuelta: texto → bloques → texto.

### Los bloques son para apps reales

No es un juguete. Debe soportar programas grandes.

- **Módulos y archivos:** cada archivo es un lienzo, con navegación entre ellos.
- **Plegado:** cada bloque se pliega y se expande.
- **Búsqueda:** buscar bloques, nombres y usos.
- **Ir a definición** y **ver usos**.
- **Renombrar** con cambio en todo el proyecto.
- **Minimapa** y zoom.
- **Comentarios** como bloques.
- **Deshacer y rehacer** ilimitados.
- **Edición con teclado:** escribir el nombre de un bloque lo inserta. Funciona sin ratón.
- **Accesible:** navegable con teclado y lector de pantalla.

### Forma y tipos

- Los bloques solo se conectan si los tipos coinciden.
- Cada ranura muestra el tipo que espera.
- Los errores de tipo se ven sobre el bloque, con la misma explicación que en el código.
- Las construcciones privadas muestran un candado.
- Cada bloque de definición tiene un selector de visibilidad: privado, paquete o público.
- El `:` de apertura no se dibuja. La forma del bloque lo reemplaza.
- La indentación se muestra como anidamiento visual.

### Paleta

- Se agrupa por categorías: Estado, Control, Funciones, Texto, Listas, Red, Archivos, Interfaz, Tiempo, Errores, Concurrencia, Traducción.
- Tiene búsqueda con teclado.
- Muestra los bloques más usados primero.
- Muestra ayuda breve y un ejemplo para cada bloque.
- El bloque **"Texto traducido"** tiene selector de clave y vista previa.
  El bloque de texto literal tiene un interruptor **"traducible"**.

### Bloques generados desde firmas **[Decidido]**

Para no mantener tres cosas a la vez, los bloques **se generan automáticamente** desde:

- Las firmas de la biblioteca estándar.
- Los comentarios de documentación `##`.
- Los tipos declarados por el usuario.
- Las funciones `pub` de los paquetes.
- Los metadatos de las extensiones Rust.

Una función nueva aparece como bloque sin trabajo adicional.
Los bloques especiales (por ejemplo, `if` o `for`) tienen una forma definida a mano.

### Incrustable

- El editor de bloques es un widget reutilizable (`dryn-blocks`).
- Otras apps pueden incrustarlo. Por ejemplo, para dejar que sus usuarios automaticen tareas.

**[Abierto]** Estilo visual de los bloques para que no se parezcan a un juguete.
**[Abierto]** Rendimiento con archivos de miles de bloques.

## 8. Diseñador visual **[Decidido]**

- El lienzo muestra la app real corriendo.
- Arrastrar un widget desde la paleta agrega un nodo al `view:`.
- Mover, cambiar tamaño y alinear modifican las propiedades en el código.
- El diseñador **no tiene formato propio**. Edita el AST.
- Guías de alineación, distribución y espaciado.
- Vista por plataforma: editar `view on android, ios:` y `view on windows:` por separado.
- Si el diseñador no entiende una construcción (por ejemplo, un `for` complejo), la muestra como un bloque opaco editable en código.
- Botón para comparar variantes de plataforma lado a lado.
- Usa propiedades lógicas (`start`, `end`) y puede previsualizar derecha a izquierda.

## 9. Depuración y análisis

### Depurador

- Puntos de parada, condicionales y de registro.
- Paso a paso: entrar, saltar, salir.
- Ver variables, `state` y la pila.
- Ver tareas `spawn` y trabajos `offload`.
- Ver objetos `shared` y quién tiene el candado.
- Funciona en bloques: el bloque actual se resalta.
- Usa el protocolo DAP para editores externos.

### Análisis de memoria

- Cuenta de objetos `ref type` vivos.
- Detección de posibles fugas y ciclos reales.
- Línea de tiempo de la memoria.

### Rendimiento

- Tiempo de fotograma por etapa: VM, estilo, diseño, dibujo, GPU.
- Zonas redibujadas (modo "mostrar dibujo parcial").
- Costo de cada componente.
- Alerta cuando una app dibuja en reposo.

### Inspector

- Árbol de widgets con sus propiedades.
- Árbol semántico (accesibilidad), incluido `lang`.
- Edición de valores en vivo.
- Selección de un widget haciendo clic en la vista previa.

## 10. Mensajes de error **[Decidido]**

Todo error tiene:

- Un **código** (por ejemplo, `E0142`).
- La **ubicación** exacta, con el fragmento de código.
- Una **explicación** corta y clara.
- Una **sugerencia** de arreglo.
- Un enlace a `dryn explain E0142`.

Ejemplo:

```
error[E0142]: you cannot use `format_amount`, it is private
  --> src/other.ds:5:9
   |
 5 | account.format_amount(5)
   |         ^^^^^^^^^^^^^ declared without `pub` in account.ds:12
   |
help: add `pub` to the function, or use `Balance.show()`
```

Reglas:

- Los mensajes usan el sistema de traducción de Dryn. El inglés es la base y el español está incluido.
  El idioma se elige por el idioma del sistema.
- El aviso `W-i18n-hardcoded` marca textos visibles sin traducir en proyectos con varios idiomas.
- Nunca muestres un error interno sin contexto.
- Un fallo del compilador es un error de Dryn. Pide un reporte con datos útiles.
- Los errores en tiempo de ejecución muestran la pila con nombres de DScript.

## 11. Pruebas en DScript **[Propuesta]**

```
test "add":
    assert add(1, 2) == 3

test "counter goes up":
    let app = mount(Counter)
    app.find(Button "Add").click()
    assert app.find(Text).text == "Count: 1"
```

- `test "nombre":` declara una prueba.
- `assert` verifica una condición.
- `mount` crea un componente en un entorno sin ventana (render por CPU).
- Las pruebas de interfaz usan el árbol semántico para encontrar widgets.
- `dryn test` ejecuta todo y muestra un informe.
- Las pruebas de imagen comparan con imágenes de referencia.
- `mount` puede recibir un idioma, para probar vistas traducidas y de derecha a izquierda.

**[Abierto]** Sintaxis final de `test`, `mount` y `find`.

## 12. Gestor de paquetes **[Propuesta]**

- Dependencias declaradas en `dryn.toml` y fijadas en `dryn.lock`.
- Primera versión: paquetes desde repositorios Git y rutas locales.
- Después: un registro público.
- Solo se importan elementos `pub`. Esto da una API clara por diseño.
- Un paquete con extensiones nativas se marca de forma visible.
- Un paquete no obtiene permisos extra. Los permisos los declara la app.
- `dryn add` muestra la licencia y si el paquete incluye código nativo.
- Un paquete puede incluir sus propios catálogos de traducción (prefijo `paquete.clave`).
  La app puede sobrescribirlos en `i18n/overrides/`. **[Propuesta]**

**[Abierto]** Registro público: quién lo mantiene y cómo se modera.
**[Abierto]** Firma de paquetes y protección contra paquetes maliciosos.
**[Abierto]** Resolución de versiones.

## 13. Integración con editores externos **[Decidido]**

- `dryn-lsp` ofrece autocompletado, errores, definiciones, renombrar y formato.
- `dryn-dap` ofrece depuración.
- Una gramática de resaltado (por ejemplo, `tree-sitter`) para editores y GitHub. **[Propuesta]**
- Una extensión oficial para los editores más usados. **[Abierto]**

## 14. Documentación y aprendizaje

- `dryn doc` genera una referencia desde los comentarios `##`.
- La referencia solo incluye elementos `pub`.
- El libro oficial: guía paso a paso, de cero a una app publicada.
- Ejemplos oficiales ejecutables en Studio:
  - Bloc de notas.
  - Lista de tareas.
  - Cliente de chat.
  - Visor de contenido en lista infinita.
  - App con peticiones HTTP.
- Cada ejemplo está probado en CI. Un ejemplo roto bloquea la integración.
- La documentación está en inglés y español (ver `CLAUDE.md`, "Idiomas del proyecto").

## 15. Instalación y actualización

- Instaladores para Windows, macOS y Linux.
- Un único binario `dryn`. Studio se abre con `dryn studio`.
- Por ahora, cada versión publica en GitHub un ZIP con `dryn.exe` para Windows de 64 bits (registro 0026).
- `dryn doctor` revisa el entorno: versión, plantillas, claves y herramientas opcionales.
- Las actualizaciones piden confirmación.
- El proyecto declara su versión de Dryn. El CLI avisa si no coincide.

## 16. Crates **[Propuesta]**

| Crate | Responsabilidad |
|---|---|
| `dryn-cli` | Comandos |
| `dryn-fmt` | Formateador |
| `dryn-lsp` | Servidor de lenguaje |
| `dryn-dap` | Adaptador de depuración |
| `dryn-pkg` | Gestor de paquetes |
| `dryn-i18n` | Catálogos, plurales, formatos, locale |
| `dryn-blocks` | Editor de bloques (widget reutilizable) |
| `dryn-studio` | Aplicación Studio |
| `xtask` | Tareas del repositorio (`docs-sync`) |

Reglas:
- `dryn-cli`, `dryn-lsp` y `dryn-studio` comparten `dryn-dscript`.
- `dryn-blocks` solo depende del AST y de `dryn-ui`.
- Nada de lo que hace Studio queda fuera del CLI.

## 17. Pruebas obligatorias

- Ida y vuelta texto ↔ bloques ↔ texto, con cientos de programas de ejemplo.
- El formateador es idempotente: formatear dos veces da lo mismo.
- Recarga en caliente: casos con cambios de tipos y de estado.
- Mensajes de error: pruebas de instantáneas.
- `dryn-lsp`: pruebas con un cliente simulado.
- Los ejemplos oficiales compilan y pasan sus pruebas.
- Una prueba exporta cada ejemplo a cada destino disponible en CI.
- Pruebas de i18n (ver `i18n-spec.md`, sección 10):
  - Plurales de cada idioma contra los datos de CLDR.
  - Diseño en derecha a izquierda (pruebas de imagen).
  - Pseudo-localización: detecta cortes de texto.
  - Ida y vuelta de importar y exportar PO y XLIFF.
  - Resistencia a conflictos de Git (claves ordenadas).
  - Errores por marcadores o categorías de plural incorrectas.
  - `extract` es idempotente.
  - Cambio de idioma en caliente sin reiniciar.

## 18. Prototipos antes de construir **[Decidido]**

Orden sugerido para el agente de desarrollo:

1. **T1:** `dryn new`, `dryn check` y `dryn run` sobre un programa mínimo.
2. **T2:** formateador y ida y vuelta texto ↔ AST con comentarios.
3. **T3:** `dryn dev` con recarga en caliente en escritorio.
4. **T4:** vista de bloques de solo lectura para un archivo.
5. **T5:** edición en bloques con tipos y deshacer.
6. **T6:** `dryn-lsp` con errores y autocompletado básicos.
7. **T7:** Studio mínimo con editor, vista previa y consola.
8. **T8:** diseñador visual para un `Column` con tres widgets.

Cada prototipo termina con un informe corto de qué funcionó y qué falló.

## 19. Preguntas abiertas

- [ ] Flujo móvil de desarrollo: `adb` opcional, instalación por red, iOS.
- [ ] Estilo visual del editor de bloques.
- [ ] Rendimiento del editor de bloques con archivos grandes.
- [ ] Sintaxis final de pruebas.
- [ ] Registro público de paquetes y su seguridad.
- [ ] Extensiones oficiales para editores externos.
- [ ] Cuándo y cómo migrar partes de Studio a DScript.
- [ ] Idiomas de la interfaz de Studio más allá de inglés y español.
- [ ] Política de telemetría y reporte de fallos.
