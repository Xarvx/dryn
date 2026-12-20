<!-- source: docs/i18n-spec.md | hash: de02f229a151387f -->

# Internacionalización (i18n) de Dryn: especificación (borrador 0.1)

Ruta en el repositorio: `docs/i18n-spec.md`.

> Estado: borrador. **[Decidido]** = decisión tomada. **[Propuesta]** = sugerencia revisable.
> **[Abierto]** = pregunta pendiente. **[Riesgo]** = necesita un prototipo antes.

---

## 1. Objetivos **[Decidido]**

- Cualquier app de Dryn soporta varios idiomas desde el primer día.
- El flujo de traducción vive dentro de Dryn Studio. No exige hojas de cálculo.
- Los archivos son de texto, ordenados y fáciles de usar con Git.
- Todo lo que hace Studio se puede hacer desde el CLI.
- Importar y exportar formatos estándar es **opcional**, para traductores externos.

## 2. Datos del proyecto **[Decidido]**

Configuración en `dryn.toml`:

```
[i18n]
default = "en"                       # source language
languages = ["en", "es", "ar"]       # BCP 47 tags
fallback = { "es-MX" = "es" }        # regional fallbacks
require_complete = ["en", "es"]      # export fails if these are incomplete
```

Archivos: un archivo por idioma en `i18n/<tag>.toml`.

- El archivo del idioma **por defecto** es la fuente. Guarda el texto original y los metadatos.
- Los demás archivos guardan traducciones.
- Las claves se guardan **ordenadas**. Así los conflictos de Git son raros.

Archivo fuente `i18n/en.toml`:

```
[save_button]
text = "Save"
description = "Button that saves the current note"
max_length = 12

[greeting]
text = "Hello, {name}"
placeholders = { name = "text" }

[notes_count]
one = "{n} note"
other = "{n} notes"
placeholders = { n = "number" }
```

Archivo de traducción `i18n/es.toml`:

```
[save_button]
text = "Guardar"
state = "approved"            # draft | translated | approved | outdated
source_hash = "a1b2c3"        # hash of the source text when translated

[notes_count]
one = "{n} nota"
many = "{n} de notas"
other = "{n} notas"
state = "translated"
```

Reglas:

- `source_hash` detecta cuándo cambió el texto original. La traducción pasa a `outdated`.
- Forma corta permitida: `save_button = "Guardar"` equivale a `state = "translated"`.
- Las categorías de plural usan los nombres de CLDR: `zero`, `one`, `two`, `few`, `many`, `other`.
- Cada idioma debe tener **las categorías que CLDR exige para ese idioma**.
  Ejemplo: el árabe exige seis. El español exige `one`, `many` y `other`.
- Los marcadores como `{name}` deben coincidir con los de la fuente. Si no, hay un error.
- `{n:number}`, `{when:date.short}` y `{price:currency}` aplican formato por idioma.

## 3. Uso en DScript **[Decidido]**

```
Text t("greeting", name = user.name)
Text t"Save"                                  # translatable literal
Text t.plural("notes_count", n = total)
Text t.select("invite", who = gender)         # select by value (proposal)
Text t("title", lang = "ar")                  # force a language
```

Reglas:

- `t("key", ...)`: clave explícita. El compilador verifica que exista en la fuente.
- `t"Texto"`: literal traducible. La clave se deriva del texto, por ejemplo `save_3f2a`.
  `dryn i18n extract` lo agrega al archivo fuente. Studio permite **renombrar la clave
  conservando las traducciones** si se edita el texto original.
- Un texto literal normal (`Text "Save"`) **no** se traduce.
  Si el proyecto tiene más de un idioma, el compilador emite un **aviso**
  por cada texto visible sin traducir (`W-i18n-hardcoded`).
- Las claves dinámicas (`t(variable)`) se permiten, pero `extract` no las ve.
  `check` emite un aviso. **[Abierto]** sintaxis para declarar familias de claves.
- Los marcadores se verifican por tipo en compilación.
- El módulo `i18n` ofrece:
  - `i18n.locale`: idioma activo (reactivo).
  - `i18n.set_locale("es")`.
  - `i18n.available`: lista de idiomas de la app.
  - Formateadores: números, monedas, fechas, horas, tiempo relativo, listas y unidades.
- **[Propuesta]** `t.select` es una propuesta. No lo implementes sin aprobación.

## 4. Tiempo de ejecución **[Decidido]**

- Orden para elegir idioma: preferencia guardada por la app → lista de idiomas del sistema → idioma por defecto.
- Cadena de respaldo: `es-MX` → `es` → idioma por defecto.
- Cambiar de idioma actualiza la interfaz **sin reiniciar**.
- Una clave faltante usa el idioma por defecto. En depuración se marca visiblemente y se registra.
  En release nunca falla.
- Los catálogos se compilan a un formato binario compacto dentro del payload.
  No se analiza TOML en tiempo de ejecución. Las claves se convierten en identificadores numéricos.
- Los catálogos se cargan de forma perezosa por idioma.
- Los datos de formato regional (CLDR) van en el payload, **recortados a los idiomas de la app**.
  No van en la plantilla. Así el runtime no crece.
  Candidato: `icu4x` (licencia Unicode-3.0, permitida). Verifica tamaño y madurez.

## 5. Texto, diseño y accesibilidad

- **[Decidido]** El diseño usa **propiedades lógicas**: `start` y `end`, no `left` y `right`
  (`padding_start`, `margin_end`, `align = start`).
  Las propiedades físicas existen, pero se marcan como no espejables.
- **[Decidido]** En idiomas de derecha a izquierda, `Row` y los iconos direccionales se reflejan solos.
  Se puede desactivar por widget.
- El texto crece entre 30 % y 40 % al traducir. El diseño debe soportarlo.
- **[Decidido]** Un modo de **pseudo-localización** (texto acentuado y alargado) encuentra
  textos cortados y textos sin traducir.
- Cada texto puede llevar `lang`. Los lectores de pantalla usan la voz correcta.
- La fuente por defecto no cubre todas las escrituras.
  Define una cadena de respaldo por escritura (CJK, árabe, devanágari, etc.).
  **[Abierto]** paquetes de fuentes opcionales frente a fuentes del sistema.
- Salto de línea correcto para tailandés y escrituras CJK. Orden de listas y ordenación por idioma.

## 6. Metadatos de las plataformas al exportar

- Nombre de la app por idioma, en `dryn.toml`:
  `name = { en = "Notes", es = "Notas" }`.
- Los motivos de permisos (ver `services-spec.md`) pueden ser un mapa por idioma o una clave de `i18n`.
- Android: idiomas soportados y nombre localizado.
  **[Riesgo]** requiere recursos por idioma en el paquete (`resources.arsc`).
- iOS y macOS: `CFBundleLocalizations` y `InfoPlist.strings` por idioma.
- Linux: `Name[es]=` en el archivo `.desktop`.
- Windows MSI: idiomas del instalador. **[Abierto]**

## 7. Sección "Traducciones" de Studio **[Decidido]**

Es una sección de primer nivel, al mismo nivel que Código, Bloques y Diseño.

- **Tabla:** filas = claves, columnas = idiomas. Edición en la celda.
  Navegación con teclado: ir a la siguiente traducción pendiente.
- **Filtros:** faltantes, desactualizadas, borradores, sin uso, errores de marcadores,
  por archivo, pantalla o componente. Búsqueda de texto.
- **Progreso:** barra por idioma y estado de "listo para publicar" según `require_complete`.
- **Panel de detalle:** texto original, descripción y contexto, longitud máxima,
  marcadores con tipo, **dónde se usa** (clic para ir al código, bloque o diseño),
  editor de plurales con las categorías que exige cada idioma,
  y vista previa con valores de ejemplo.
- **Edición en contexto:** en la vista previa, un modo permite hacer clic en cualquier
  texto traducido y editar su traducción. Se guarda en el archivo.
- **Selector de idioma** en la vista previa, con interruptores de pseudo-localización y de
  derecha a izquierda.
- **Detección de desbordes:** Studio avisa cuando un texto traducido se corta o se sale
  de su espacio, con captura de pantalla del problema.
- **Asistente para agregar un idioma:** elige etiquetas, respaldo y crea las categorías de plural.
- **Memoria de traducción y glosario:** sugiere traducciones ya usadas.
  `i18n/glossary.toml` define términos que no se traducen (por ejemplo, nombres de marca).
- **Revisión:** estados `draft`, `translated`, `approved`, `outdated`. Comentarios por clave.
  Funciona con Git. No exige servidor.
- **Importar y exportar** (opcional): PO (gettext), XLIFF 2.x, CSV y JSON.
  Exportar solo lo pendiente. Importar con asignación de columnas.
- **Traducción automática:** **no** viene integrada (privacidad, uso sin conexión y costo).
  Solo se podrá agregar mediante un plugin con la clave del usuario.
  Studio **nunca** envía textos sin consentimiento explícito.
- Deshacer y rehacer. Accesible con teclado y lector de pantalla.
- Studio y el CLI usan este mismo sistema para sus propios textos.
- Los bloques incluyen un bloque "Texto traducido" con selector de clave y vista previa.
  El bloque de texto literal tiene un interruptor "traducible".

## 8. CLI **[Decidido]**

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

## 9. Paquetes y plugins

- Un paquete puede incluir sus propios catálogos con el prefijo de su nombre (`paquete.clave`).
- La app puede **sobrescribir** esas traducciones en `i18n/overrides/`. **[Propuesta]**
- Un plugin en Rust usa la API de `i18n` del host para textos visibles.

## 10. Pruebas obligatorias

- Plurales de cada idioma contra los datos de CLDR.
- Diseño en derecha a izquierda (pruebas de imagen).
- Pseudo-localización: detecta cortes de texto.
- Ida y vuelta de importar y exportar PO y XLIFF.
- Resistencia a conflictos de Git (claves ordenadas).
- Errores por marcadores o categorías de plural incorrectas.
- `extract` es idempotente.
- Cambio de idioma en caliente sin reiniciar.

## 11. Preguntas abiertas

- [ ] Texto enriquecido dentro de traducciones (negrita, enlaces).
- [ ] Sintaxis para familias de claves dinámicas.
- [ ] Fuentes por escritura: paquetes opcionales o del sistema.
- [ ] Proveedor de traducción automática por plugin.
- [ ] Nombre localizado de la app en Android (`resources.arsc`).
- [ ] Idiomas del instalador MSI.
- [ ] Ordenación y comparación de texto por idioma.
- [ ] Tamaño de los datos de `icu4x` y alternativas.
