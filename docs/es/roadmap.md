<!-- source: docs/roadmap.md | hash: 2cc7c6de99d6eac9 -->

# Hoja de ruta de Dryn (borrador 0.2)

Ruta sugerida en el repositorio: `docs/roadmap.md`.

> Estado: borrador. Se revisa al terminar cada hito.
> **[Decidido]** = decisión tomada.
> **[Propuesta]** = sugerencia revisable.
> **[Abierto]** = pregunta pendiente.
>
> Este documento **no da fechas**. No se conoce la velocidad del equipo.
> Los tamaños son relativos: **S** (pequeño), **M** (mediano), **L** (grande), **XL** (muy grande).

---

## 1. Estrategia **[Decidido]**

1. **Riesgo primero.** Prueba lo difícil con prototipos pequeños antes de construir encima.
2. **Rebanada vertical primero.** Haz que una app mínima corra de punta a punta antes de ampliar.
3. **Escritorio primero, móvil después.** Linux y Windows antes que Android, iOS y macOS.
4. **Una demo por hito.** Cada hito termina con algo que se puede ejecutar y mostrar.
5. **Formatos inestables hasta 1.0.** Payload, bytecode y sintaxis pueden cambiar antes de 1.0.
6. **Menos funciones, mejor terminadas.** Recorta alcance antes que bajar calidad.
7. **Mide siempre.** Cada hito reporta rendimiento, tamaño y consumo.

## 2. Mapa de hitos

| Hito | Nombre | Tamaño | Resultado |
|---|---|---|---|
| M0 | Cimientos del repositorio | S | Repositorio, CI y reglas listos |
| M1 | Prototipos de riesgo | L | Informes de viabilidad |
| M2 | Lenguaje mínimo | L | `dryn run hola.ds` en la terminal |
| M3 | UI mínima en escritorio | XL | App "Contador" con ventana |
| M4 | Empaquetado de escritorio | L | "Bloc de notas" exportado como `.exe` y AppImage |
| M5 | Ciclo de desarrollo | L | Recarga en caliente y servidor de lenguaje |
| M6 | Bloques y Studio mínimo | XL | Editar el mismo archivo en código y bloques |
| M7 | Red, datos, concurrencia e i18n | L | App "Lista de tareas" con HTTP, en varios idiomas |
| M8 | Android | XL | APK firmado de una app real |
| M9 | macOS, iOS e instaladores | XL | `.dmg`, `.ipa`, `.msi` |
| M10 | Variantes, accesibilidad y multimedia | XL | App estilo chat y feed |
| M11 | Versión 1.0 | L | Formatos estables y documentación completa |

Dependencias principales:

```
M0 → M1 → M2 → M3 → M4 → M5 → M6
                  │         └→ M7 → M8 → M9 → M10 → M11
                  └──────────────→ M7
```

- M6 y M7 pueden avanzar en paralelo si hay más de un agente.
- M8 depende de M4 (plantillas) y de M7 (red).
- M10 depende de M8 y M9.

## 3. Detalle de hitos

### M0 — Cimientos del repositorio **[S]**

Tareas:
- Workspace de Cargo con los crates vacíos de `CLAUDE.md`.
- `rust-toolchain.toml` con versión fija.
- CI para Linux, Windows y macOS: `fmt`, `clippy`, `test`, `cargo-deny`, `docs-sync`.
- Licencia, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, plantillas de incidencias.
- Carpeta `docs/` con las especificaciones y su espejo en español en `docs/es/`.
- Carpeta `docs/decisions/` con registros de decisión (ver sección 6).
- Archivo `deny.toml` para auditar licencias y dependencias.
- Crate `xtask` con `cargo xtask docs-sync`.

Salida:
- La CI pasa en las tres plataformas con un repositorio casi vacío.

### M1 — Prototipos de riesgo **[L]**

Objetivo: descubrir qué falla **antes** de construir. Cada prototipo termina con un informe.

**Render y texto** (de `render-spec.md`):
- P1: ventana con rectángulos y texto, GPU y CPU.
- P2: campo de texto con IME.
- P3: la misma escena en Android.
- P4: árbol semántico leído por un lector de pantalla.
- P5: lista virtualizada de 100 000 elementos.
- P6: CPU en reposo y memoria base.

**Empaquetado** (de `payload-spec.md`):
- S1: generar un manifiesto binario de Android y firmar un APK en Rust puro.
- S2: inyectar un payload al final de un `.exe` y parchear icono y metadatos.
- S3: reconstruir un AppImage con un payload nuevo.
- S4: generar un MSI sin herramientas de Windows.

**Lenguaje y VM**:
- V1: VM mínima de registros con enteros, funciones y conteo de referencias. Mide velocidad.
- V2: lexer con `INDENT` y `DEDENT` y bloques con `:`. Prueba casos difíciles.

**Idiomas (i18n)**:
- I1: plurales y formatos con `icu4x`, midiendo el tamaño de los datos y comparando con alternativas.

Salida:
- Un informe por prototipo: funciona, falla o funciona con cambios.
- Actualización de `CLAUDE.md` con las decisiones **[Riesgo]** resueltas.
- Plan B elegido para cada fallo (ver sección 5).

### M2 — Lenguaje mínimo **[L]**

Tareas:
- `dryn-dscript`: lexer, parser, AST con comentarios, resolución de nombres.
- Tipado estático con inferencia para el subconjunto básico.
- Visibilidad: privado, `pub(pkg)`, `pub`, con errores claros.
- Generación de bytecode y verificador.
- `dryn-vm`: ejecución, conteo de referencias, `type` y `ref type`, `weak`.
- `dryn-fmt`: formateador idempotente.
- Errores con código, ubicación y sugerencia.
- `dryn new`, `dryn check`, `dryn run`, `dryn fmt`.

Subconjunto de lenguaje:
- Variables, funciones, `if`, `for`, `while`, `match`, `type`, `enum`, `Text`, `List`, `Map`.
- Errores con `try` y `catch`.
- **Fuera de este hito:** `component`, `view`, `async`, `offload`, `shared`.

Salida:
- Pruebas de ida y vuelta texto ↔ AST.
- Pruebas de fugas: ningún `ref type` queda vivo sin razón.
- Demo: un programa de consola de unas 100 líneas.

Cambio de orden (registro 0010): M2 empezó mientras M1 sigue abierto por los prototipos que necesitan equipo.

M2 está cerrado (registro 0016).

### M3 — UI mínima en escritorio **[XL]**

Tareas:
- `dryn-platform`: ventana, eventos, entrada (Linux y Windows primero).
- `dryn-render`: lista de dibujo, backend GPU y backend CPU.
- `dryn-text`: forma de texto, fuente incluida, medición.
- `dryn-layout`: flex básico sobre la interfaz elegida. **Usa propiedades lógicas
  `start` y `end` desde el inicio.**
- `dryn-ui`: árbol de widgets, estado reactivo, eventos, foco. **El texto tiene la propiedad `lang`.**
- Widgets de fase 1: `Text`, `Button`, `TextField`, `Row`, `Column`, `Stack`, `Box`, `Scroll`.
- Lenguaje: `component`, `state`, `view`, `prop`, `on evento`.
- Árbol semántico (aunque aún no haya puente a lectores).
- Dibujo solo cuando algo cambia.

Por qué propiedades lógicas y `lang` ahora: son baratas al inicio y caras de corregir después.

Salida:
- Demo: app "Contador".
- Prueba de reposo: una app quieta no genera fotogramas.
- Pruebas de imagen con el backend CPU.
- Medición de memoria y arranque comparada con las metas de `render-spec.md`.

Cambio de orden (registro 0021): `async`, `await`, `spawn` y abrir y guardar archivos de texto vienen de M7, porque el Bloc de notas los necesita.

M3 está cerrado (registro 0022).

### M4 — Empaquetado de escritorio **[L]**

Tareas:
- `dryn-runtime`: runtime que lee el payload.
- `dryn-pack`: lector y escritor de `.dpk`, plantillas, `dryn export`.
- Destinos: Windows `.exe` (overlay), Linux AppImage.
- CI que construye las plantillas y las firma.
- Descarga, verificación y caché de plantillas.
- Prueba de determinismo: dos exportaciones, mismos bytes.
- Archivo de licencias de terceros incluido en cada exportación.
- `dryn inspect`.

Salida:
- Demo: "Bloc de notas" exportado a `.exe` y AppImage que abren en un equipo limpio.
- Tiempo de exportación en segundos, medido.
- Tamaño del runtime comparado con la meta.

### M5 — Ciclo de desarrollo **[L]**

Tareas:
- Plantilla de perfil `dev` con recarga en caliente.
- `dryn dev`: observador, compilación incremental, envío de trozos.
- Conservación de estado entre recargas.
- `dryn-lsp`: errores, autocompletado, definiciones, renombrar.
- Mejora de mensajes de error y `dryn explain`.
- `dryn doctor`.

Salida:
- Demo: editar un archivo y ver el cambio en menos de 200 ms.
- Un editor externo con soporte básico.

### M6 — Bloques y Studio mínimo **[XL]**

Tareas:
- `dryn-blocks`: vista de bloques de solo lectura, luego edición con tipos.
- Generación de bloques desde las firmas.
- `dryn-studio` mínimo: archivos, editor, vista previa, consola.
- Cambio entre código y bloques sobre el mismo archivo.
- Deshacer y rehacer.
- El Studio mínimo **prepara la sección "Traducciones"** (solo estructura).

Salida:
- Demo: construir el "Contador" solo con bloques y ver el DScript equivalente.
- Prueba de ida y vuelta con cientos de programas.

Notas:
- El editor de código como widget propio es un proyecto grande. Empieza simple.
- El diseñador visual completo **no** entra aquí.

### M7 — Red, datos, concurrencia e i18n **[L]**

Tareas:
- `async`, `await`, `spawn`, tareas cancelables.
- `offload`, canales, `shared type`, reglas de `Sendable`.
- Verificador de concurrencia en el compilador y la VM.
- `dryn-net`: HTTP, HTTPS, WebSocket con `tokio` y `reqwest`.
- `json`, `files`, `store`, `time`, `os`.
- Permisos declarados en `dryn.toml`.
- Widgets de fase 2: `List` virtualizada, `Dialog`, `Tabs`, `Navigation`.
- `dryn-i18n`: runtime, `t`, plurales, formatos.
- CLI `dryn i18n`.
- Sección "Traducciones" básica en Studio (tabla, filtros, agregar idioma).

Salida:
- Demo: "Lista de tareas" con sincronización HTTP, lista virtualizada y al menos dos idiomas.
- Pruebas de concurrencia: sin carreras de datos, sin bloqueos.

### M8 — Android **[XL]**

Tareas:
- Ventana, entrada y teclado en pantalla en Android.
- IME y selección de texto en móvil.
- Exportar `.apk` con manifiesto generado, alineado y firma de depuración y release.
- Instalación de la plantilla `dev` por red.
- Áreas seguras, rotación y ciclo de vida.
- Accesibilidad con TalkBack.

Salida:
- Demo: la "Lista de tareas" corriendo en un teléfono real, instalada desde un APK firmado.
- Medición de rendimiento y consumo en un dispositivo de gama baja.

### M9 — macOS, iOS e instaladores **[XL]**

Tareas:
- macOS: ventana, `.app`, `.dmg`, firma y notarización opcional.
- iOS: ventana, `.ipa`, firma con certificado del desarrollador.
- Windows: `.msi`.
- Linux: opciones adicionales si hacen falta.
- Accesibilidad con VoiceOver.

Salida:
- Demo: la misma app en cinco plataformas.
- Documento claro de qué exige cada plataforma al desarrollador.

Notas:
- iOS depende de herramientas y requisitos de Apple. Puede quedar con limitaciones.
- Una app iOS con plugins nativos exige compilación completa.

### M10 — Variantes, accesibilidad y multimedia **[XL]**

Tareas:
- `view on <plataforma>:` completo, con hasta 5 variantes.
- Modo `split` y `per-platform` en `dryn.toml`.
- Accesibilidad completa en todas las plataformas.
- Animaciones nativas, temas y estados visuales.
- Widgets de fase 3: `Canvas`, `Video`, `Audio`, `Camera`.
- Diseñador visual en Studio.
- Depurador, inspector, análisis de memoria y rendimiento.
- ABI de plugins nativos, SDK y `dryn plugin` (ver `plugins-spec.md`).
- Multimedia y servicios del sistema (ver `services-spec.md`).
- Antes de empezar: prototipos M-1 a M-6 de `services-spec.md`.
- i18n: edición en contexto, detección de desbordes, capturas, memoria de traducción,
  glosario, importar y exportar en la interfaz, pseudo-localización completa.

Salida:
- Demo: un "Chat" y un "Feed infinito" con vídeo.
- Auditoría de accesibilidad con lectores reales.

### M11 — Versión 1.0 **[L]**

Tareas:
- Congelar y documentar los formatos: sintaxis, bytecode, `.dpk`, `dryn.toml`.
- Libro oficial y ejemplos probados.
- Revisión de seguridad del lector de payload, la VM y el gestor de paquetes.
- Auditoría de dependencias y licencias.
- Pruebas de rendimiento contra las metas.
- Política de versiones y compatibilidad.
- Registro público de paquetes, si hay capacidad para mantenerlo.

Salida:
- Versión 1.0 publicada con instaladores firmados.

## 4. Qué NO hacer pronto **[Decidido]**

Estas funciones esperan hasta que lo anterior esté sólido:

- Registro público de paquetes.
- Diseñador visual completo.
- Soporte de iOS con plugins nativos.
- Desenfoque y efectos costosos.
- Varias ventanas y varias pantallas.
- Animaciones compartidas entre pantallas.
- Actualización del payload dentro de la app.
- Migrar Studio a DScript.

## 5. Registro de riesgos y Plan B

| Riesgo | Señal de alerta | Plan B |
|---|---|---|
| IME y teclado móvil insuficientes | P2 o P3 fallan | Capa propia por plataforma, con menos funciones al inicio |
| Firma y manifiesto de APK en Rust puro | S1 falla | Herramienta externa opcional (no obligatoria) |
| MSI sin Windows | S4 falla | Instalador propio simple, o MSI solo desde Windows |
| AppImage en Rust puro | S3 falla | Usar `mksquashfs` si está disponible, como opcional |
| iOS exige macOS y Apple | M9 | Documentar que iOS se exporta desde macOS |
| VM demasiado lenta | V1 mide mal | Superinstrucciones, tipos especializados, y a futuro compilación nativa |
| Runtime demasiado grande | M4 supera la meta | Funciones recortables por `feature`, compresión, `strip` y LTO |
| Editor de código propio muy costoso | M6 se retrasa | Editor simple al inicio, y usar editores externos con LSP |
| Dependencias abandonadas | Aviso en `cargo deny` | Reemplazo o fork con registro de decisión |
| Datos de `icu4x` demasiado grandes | I1 mide mal | Recortar datos por idioma de la app, o alternativas más ligeras |
| Alcance demasiado grande | Hitos que se alargan | Recortar según la sección 4 y priorizar la rebanada vertical |

## 6. Cómo trabaja el agente de desarrollo **[Decidido]**

### Ciclo de cada hito

1. Lee `CLAUDE.md` y las especificaciones relacionadas.
2. Divide el hito en tareas pequeñas.
3. Haz primero los prototipos y pruebas de riesgo del hito.
4. Implementa en cambios pequeños y verificables.
5. Escribe pruebas junto con el código.
6. Mide rendimiento y tamaño.
7. Redacta un informe corto del hito.
8. Actualiza los documentos si algo cambió.

### Registros de decisión

- Cada decisión importante se guarda en `docs/decisions/NNNN-title.md`.
- Contenido: contexto, opciones, decisión, consecuencias.
- Una desviación de una decisión **[Decidido]** exige un registro nuevo.
- El dueño del proyecto aprueba los cambios de lenguaje, formatos y alcance.

### Definición de terminado

Un cambio está terminado cuando:
- Compila sin avisos.
- `cargo fmt`, `cargo clippy -- -D warnings` y `cargo test --workspace` pasan.
- Tiene pruebas nuevas.
- Documenta su API pública.
- No rompe las pruebas de determinismo ni de reposo.
- Actualiza la documentación si cambió el comportamiento.
- Actualiza el espejo en español de todo documento que cambie.
- No agrega dependencias sin justificación.
- No agrega `unsafe` sin comentario de seguridad.
- Cada commit está firmado (`git commit -s`).

### Cambios al lenguaje

- Un cambio a la sintaxis o la semántica de DScript pasa por una propuesta escrita.
- La propuesta incluye ejemplos, impacto en bloques y costo de implementación.
- Se registra en `docs/dscript-spec.md` y en un registro de decisión.

## 7. Integración continua **[Propuesta]**

- Matriz: Linux, Windows y macOS.
- Pruebas de imagen con el backend CPU.
- Pruebas de determinismo de exportación.
- Pruebas de reposo y medición de memoria.
- Fuzzing programado del lector de `.dpk` y del parser.
- Emulador de Android desde M8.
- Informe de tamaño de las plantillas en cada integración.
- Publicación de plantillas firmadas en cada versión.
- Auditoría de licencias con `cargo-deny` y `cargo xtask docs-sync`.

## 8. Gobierno del proyecto

- **[Decidido]** Licencia: zlib. Propietario: Xarvox (registro `0001-license-zlib.md`).
- **[Decidido]** Nomenclatura: Dryn, DScript, Bloques, Dryn Studio (registro `0002-naming.md`).
- **[Decidido]** Contribuciones: se aceptan bajo zlib con DCO (`Signed-off-by`).
- **[Abierto]** Política de uso de la marca (logo y nombre en forks).
- **[Abierto]** Seguridad: un canal privado para reportar vulnerabilidades (contacto pendiente).
- **[Abierto]** Versiones: calendario de lanzamientos después de 1.0.
- **[Abierto]** Financiación y mantenimiento: cómo se sostiene el proyecto a largo plazo.

## 9. Preguntas abiertas

- [x] Licencia y propietario.
- [ ] Política de uso de la marca.
- [ ] Plataformas de la primera demo pública (Linux y Windows primero).
- [ ] Equipo: uno o varios agentes en paralelo, y cómo se reparten los hitos.
- [ ] Qué hitos requieren aprobación del dueño antes de pasar al siguiente.
- [ ] Alojamiento de la documentación. El repositorio y las plantillas van en GitHub (registro 0024).
- [x] Primer lanzamiento público: la versión preliminar `0.1.0-alpha.1` (registro 0026).
- [ ] Alcance de 0.1.0.
