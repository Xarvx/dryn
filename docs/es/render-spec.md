<!-- source: docs/render-spec.md | hash: 1faab2ba25090fcb -->

# Renderizador, diseño e interfaz de Dryn (borrador 0.2)

Ruta sugerida en el repositorio: `docs/render-spec.md`.

> Estado: borrador. Todo puede cambiar.
> **[Decidido]** = decisión tomada.
> **[Propuesta]** = sugerencia revisable.
> **[Abierto]** = pregunta pendiente.
> **[Riesgo]** = punto técnico difícil. Haz un prototipo antes de construir encima.
>
> Los nombres de crates son **candidatos**. El agente de desarrollo debe comparar
> versión, mantenimiento, licencia y tamaño antes de elegir.

---

## 1. Objetivo

- Dibujar la interfaz sin web, sin HTML y sin CSS.
- Dar el **mismo resultado visual** en todas las plataformas.
- Gastar **casi nada** cuando la app está quieta.
- Mantener 60 fotogramas por segundo, o más, en uso normal.
- Soportar texto complejo, entrada de texto y accesibilidad desde el diseño.
- Permitir una vista distinta por plataforma sin cambiar el motor.
- Soportar cualquier idioma y dirección de escritura desde el diseño.

## 2. Principios

1. **Dibuja solo cuando algo cambió.** No hay bucle de dibujo continuo.
2. **Actualiza lo mínimo.** Un cambio de estado toca solo lo afectado.
3. **El texto manda.** El texto y la entrada de texto son la parte más difícil.
4. **Accesibilidad desde el inicio.** No es un añadido final.
5. **Una API de dibujo, varios backends.** GPU primero, CPU como respaldo.
6. **Resultados reproducibles.** Las pruebas de imagen deben ser deterministas.

## 3. Arquitectura general **[Decidido]**

```
 DScript / blocks
        │  (reactive state)
        ▼
 ┌───────────────┐
 │    UI tree    │  widget nodes + semantics
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │     Style     │  theme + properties + states
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │    Layout     │  only subtrees marked dirty
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │  Display list │  immutable, with per-node cache
 └───────┬───────┘
         ▼
 ┌───────────────┐
 │ Render backend│  GPU (wgpu) or CPU (fallback)
 └───────────────┘
```

### Hilos

- El **hilo de interfaz** ejecuta la VM, el estado, el estilo, el diseño y la lista de dibujo.
- El **hilo de render** recibe la lista de dibujo y la envía a la GPU.
- La lista de dibujo es inmutable. Se comparte con `Arc`.
- Esto separa la lógica del dibujo. Un cálculo lento no congela el desplazamiento ya animado.

### Planificación de fotogramas

- La app duerme hasta que llega un evento.
- Un evento puede ser: entrada, red, temporizador, animación activa.
- Una animación pide el siguiente fotograma. Sin animación, no hay fotogramas.
- Los fotogramas se sincronizan con la pantalla (vsync).
- Si nada cambió, no se envía nada a la GPU.
- Esto es la clave del bajo consumo. Mídelo en cada versión.

### Dibujo parcial (damage)

- Cada nodo conoce su rectángulo.
- Un cambio marca el rectángulo afectado como sucio.
- El backend redibuja solo esas zonas cuando la plataforma lo permite.
- Si no lo permite, redibuja todo con la lista en caché.

## 4. Backends de render **[Decidido]**

La interfaz común:

```rust
pub trait RenderBackend {
    fn resize(&mut self, size: PhysicalSize, scale: f32);
    fn render(&mut self, list: &DisplayList, damage: &[Rect]) -> Result<(), RenderError>;
    fn capture(&mut self) -> Result<Image, RenderError>;   // for tests
}
```

| Backend | Uso | Candidatos |
|---|---|---|
| GPU | Por defecto | `wgpu` (Vulkan, Metal, DirectX 12, OpenGL) |
| CPU | Respaldo y pruebas deterministas | `tiny-skia` u otro rasterizador propio |

- El backend CPU debe existir desde el principio.
- Las pruebas de imagen usan el backend CPU. Así son reproducibles.
- El runtime elige el backend al arrancar. Si la GPU falla, cae al CPU.
- Un indicador de depuración muestra el backend activo.

**[Abierto]** Dibujo vectorial: ¿`vello`, `lyon` u otra opción propia?
Compara calidad, madurez y soporte móvil.

### Primitivas de dibujo

- Rectángulos con esquinas redondeadas (por campo de distancia en el sombreador).
- Bordes, sombras, degradados.
- Rutas vectoriales (líneas, curvas, rellenos).
- Imágenes con escala y recorte.
- Texto (glifos desde un atlas).
- Recorte (clip) rectangular y redondeado.
- Opacidad y capas.
- Desenfoque: opcional y costoso. **[Abierto]**

## 5. Texto **[Riesgo]**

El texto es la parte más grande del trabajo. Planifica un crate propio, `dryn-text`.

### Responsabilidades

- Cargar fuentes (incluidas, del sistema y del usuario).
- Dar forma al texto (shaping): ligaduras, marcas, escrituras complejas.
- Soportar texto bidireccional (árabe, hebreo).
- Salto de línea, alineación, elipsis, límites de líneas.
- Fuentes de respaldo por carácter faltante (fallback).
- Emojis a color.
- Medir texto para el diseño.
- Edición: cursor, selección, composición IME, deshacer.
- Dibujar glifos con un atlas en la GPU.

### Candidatos

| Función | Candidatos |
|---|---|
| Forma y diseño de texto | `cosmic-text`, `parley`, `rustybuzz` |
| Rasterizado de glifos | `swash`, `fontdue`, `ab_glyph` |
| Descubrir fuentes | `fontdb`, `fontique` |

### Reglas

- Incluye una fuente por defecto con licencia abierta. Así el texto es igual en todas partes.
- Las fuentes del sistema son opcionales. Pueden romper la coherencia visual.
- El mismo texto con la misma fuente debe producir los mismos glifos en cualquier plataforma.
- Cachea glifos y mediciones. Evita medir dos veces lo mismo.
- Usa subpíxeles solo si la plataforma lo soporta bien. **[Abierto]**

### Idioma del texto y fuentes de respaldo **[Decidido]**

- Todo widget de texto tiene una propiedad `lang` (etiqueta BCP 47). Por defecto es el idioma activo de la app.
- `lang` se usa para: elecciones de forma (por ejemplo variantes CJK), salto de línea,
  guionado y la voz de los lectores de pantalla (ver sección 10).
- La fuente por defecto no cubre todas las escrituras.
  Define una **cadena de fuentes de respaldo por escritura** (CJK, árabe, devanágari, etc.).
  **[Abierto]** paquetes de fuentes opcionales frente a fuentes del sistema.
- El salto de línea debe ser correcto para tailandés y escrituras CJK.
- La ordenación y el orden de listas dependen del idioma (ver `i18n-spec.md`).

## 6. Diseño (layout) **[Decidido]**

### Modelo

- Diseño tipo **flex** y **grid**, sin CSS.
- Candidato de implementación: `taffy`, detrás de una interfaz propia.
- La interfaz propia permite reemplazarlo si hace falta.

### Contenedores

| Widget | Función |
|---|---|
| `Row` | Elementos en fila |
| `Column` | Elementos en columna |
| `Stack` | Elementos apilados, uno sobre otro |
| `Grid` | Cuadrícula con filas y columnas |
| `Wrap` | Fila que salta de línea |
| `Scroll` | Contenido desplazable |
| `Spacer` | Espacio flexible |

### Propiedades de tamaño

| Propiedad | Valores |
|---|---|
| `width`, `height` | Número, `fill`, `fit`, porcentaje |
| `min_width`, `max_width` (y de alto) | Número |
| `padding`, `margin` | Número o por lado |
| `gap` | Número |
| `align` | `start`, `center`, `end`, `stretch` |
| `justify` | `start`, `center`, `end`, `between`, `around` |
| `grow`, `shrink` | Número |

- `fill` ocupa el espacio restante.
- `fit` se ajusta al contenido.

### Propiedades lógicas y derecha a izquierda **[Decidido]**

- El diseño usa **propiedades lógicas**: `start` y `end`, no `left` y `right`.
  Ejemplos: `padding_start`, `padding_end`, `margin_start`, `margin_end`, `align = start`.
- Las propiedades físicas (`left`, `right`) existen, pero se marcan como **no espejables**.
- La dirección de escritura viene del idioma activo (`ltr` o `rtl`).
- En idiomas de derecha a izquierda, `Row` y los iconos direccionales (flechas, botones de volver)
  se reflejan solos. Se puede desactivar por widget (`mirror = false`).
- El desplazamiento y los gestos siguen la dirección de escritura.
- El texto crece entre 30 % y 40 % al traducir. El diseño debe soportarlo:
  evita anchos fijos para el texto, prefiere `fit`, `min_width` y el salto de línea.

### Pseudo-localización y detección de desbordes **[Decidido]**

- Un modo de **pseudo-localización** reemplaza los textos por versiones acentuadas y alargadas.
  Encuentra textos cortados y textos sin traducir.
- El diseño reporta **desbordes**: un texto que se corta o se sale de su espacio.
  Studio lo muestra con una captura (ver `tooling-spec.md`).
- Un interruptor fuerza derecha a izquierda en la vista previa para probar el espejo.

### Unidades

- La unidad base es el **píxel lógico** (dp). No depende de la densidad.
- El motor aplica el factor de escala de la pantalla.
- Los tamaños de texto se escalan con la preferencia de accesibilidad del sistema.

### Adaptación a pantallas

- Áreas seguras: muescas, barras de sistema, esquinas redondeadas.
- Teclado en pantalla: el motor desplaza o recorta la vista.
- Rotación y cambio de tamaño de ventana.
- Clases de tamaño: `compact`, `medium`, `expanded`.
- Ejemplo:

```
view:
    if size_class == compact:
        Column:
            ...
    else:
        Row:
            ...
```

- Para diferencias grandes, usa `view on <plataforma>:` (ver `dscript-spec.md`).

### Rendimiento del diseño

- Un cambio recalcula solo el subárbol afectado.
- Las listas largas usan **virtualización**: solo existen los elementos visibles.
- Una lista de 100 000 elementos debe desplazarse a 60 fps. **[Propuesta]** como meta.

## 7. Estilo y temas **[Propuesta]**

No hay CSS. El estilo se declara con propiedades y temas.

### Propiedades directas

```
Button t"Save":
    color = theme.primary
    radius = 8
    padding = 12
```

### Temas

```
pub theme Dark:
    primary = Color("#6C8CFF")
    surface = Color("#1B1B1F")
    text = Color("#EDEDF2")
    radius = 8
    font = "Inter"
```

- Un tema es un conjunto de valores con nombre (tokens).
- El tema se aplica a toda la app o a un subárbol.
- Cambiar el tema actualiza lo que lo usa.
- Soporta modo claro y oscuro, y seguir al sistema.

### Estados visuales

```
Button t"Send":
    color = theme.primary
    when hover:
        color = theme.primary_hover
    when pressed:
        color = theme.primary_pressed
    when disabled:
        opacity = 0.5
```

- Estados: `hover`, `pressed`, `focused`, `disabled`, `selected`.
- Los cambios de estado visual no pasan por la VM en cada fotograma.

### Estilos reutilizables

```
style Danger:
    color = theme.error
    radius = 4

Button t"Delete":
    style = Danger
```

**[Abierto]** Sintaxis final de `theme`, `style` y `when`.

## 8. Animación **[Decidido]**

Las animaciones no deben ejecutar la VM en cada fotograma.

```
Box:
    opacity = animate(visible, duration = 200.ms, curve = ease_out)
    x = spring(offset, stiffness = 300, damping = 25)
```

- `animate` y `spring` crean un **descriptor de animación**.
- El motor interpola el valor de forma nativa, sin VM.
- La VM solo cambia el valor objetivo.
- Soporta curvas, resortes, secuencias y transiciones de entrada y salida.
- Soporta animaciones compartidas entre pantallas. **[Abierto]**
- Las animaciones se pausan si la app no está visible.
- Respeta la preferencia del sistema "reducir movimiento".

Crate sugerido: `dryn-anim`.

## 9. Entrada **[Riesgo]**

### Dispositivos

- Puntero: ratón, lápiz, tacto, con varios puntos.
- Teclado físico y teclado en pantalla.
- Portapapeles, arrastrar y soltar.
- Rueda del ratón y gestos del trackpad.

### Gestos

- Toque, doble toque, pulsación larga.
- Arrastre, deslizamiento, pellizco, rotación.
- Desplazamiento con inercia.
- Reconocedores de gestos con reglas de conflicto (por ejemplo, desplazar frente a arrastrar).

### Foco y teclado

- Un orden de foco claro.
- Navegar con `Tab`, flechas y atajos.
- Atajos de teclado por plataforma (`Ctrl` o `Cmd`).
- Anillo de foco visible.

### Física de desplazamiento

- Por defecto, cada plataforma usa su física propia (rebote en iOS, brillo de borde en Android).
- Se puede forzar una física única para coherencia total.

**[Abierto]** Física por plataforma o única por defecto.

### Entrada de texto con IME **[Riesgo]**

- Composición de texto (chino, japonés, coreano, y otros).
- Teclado en pantalla en Android e iOS.
- Cursor, selección, doble toque para seleccionar, lupa en móvil.
- Autocorrección, sugerencias y contraseña (ocultar texto).
- Deshacer y rehacer.
- Menú contextual (copiar, pegar).

**Antes de decidir la biblioteca de ventanas:**
- Prueba el soporte de IME y teclado en pantalla en escritorio y móvil.
- Candidato: `winit`.
- Si el soporte móvil no alcanza, escribe una capa propia por plataforma.

## 10. Accesibilidad **[Decidido]**

- Cada widget tiene un **rol** y una **etiqueta** semántica.
- El árbol semántico se construye junto al árbol de UI.
- Puente: `AccessKit` (registro 0017).
- Lectores objetivo:

| Plataforma | Lector |
|---|---|
| Windows | Narrator, NVDA |
| macOS, iOS | VoiceOver |
| Android | TalkBack |
| Linux | Orca |

- Cada widget del motor debe declarar su semántica. Un widget sin semántica no se acepta.
- Soporta tamaño de texto del sistema, alto contraste y reducir movimiento.
- Los widgets personalizados (`Canvas`) deben permitir declarar semántica a mano.
- Una prueba compara el árbol semántico esperado.
- **Idioma del texto:** cada texto puede llevar `lang`. El árbol semántico lo expone para que
  los lectores de pantalla usen la voz correcta. Sin `lang`, se usa el idioma activo de la app.

## 11. Widgets del motor **[Propuesta]**

### Fase 1 (núcleo)

`Text`, `Image`, `Icon`, `Button`, `TextField`, `TextArea`, `Checkbox`, `Switch`,
`Slider`, `Radio`, `Row`, `Column`, `Stack`, `Scroll`, `Spacer`, `Box`.

### Fase 2

`List` (virtualizada), `Grid` (virtualizada), `Tabs`, `Dialog`, `Menu`, `Tooltip`,
`Dropdown`, `Progress`, `Spinner`, `Navigation` (pila de pantallas).

### Fase 3

`Canvas` (dibujo libre), `Video`, `Audio`, `Camera`, `Map`, `Chart`.

### Reglas

- Los widgets del motor están hechos con las mismas primitivas que usa el usuario.
- El usuario puede crear sus propios widgets con `component`.
- El usuario puede dibujar a mano con `Canvas`.

### `Canvas`

```
Canvas width = 200 height = 100:
    on draw c:
        c.fill_rect(0, 0, 200, 100, Color.blue)
        c.draw_text("Hello", 10, 50)
```

- `Canvas` usa la misma lista de dibujo que el resto.
- El dibujo del usuario se ejecuta solo cuando cambia.

## 12. Integración con el sistema

- Ventanas: tamaño, posición, pantalla completa, varias ventanas en escritorio.
- Menús nativos del sistema en escritorio (macOS, Windows, Linux).
- Bandeja del sistema y notificaciones.
- Diálogos nativos: abrir archivo, guardar, elegir color.
- Portapapeles, arrastrar y soltar.
- Modo oscuro del sistema y color de acento.
- Ciclo de vida móvil: pausa, reanudar, memoria baja.

Los diálogos de archivos y los menús del sistema usan **componentes nativos**.
El resto de la interfaz usa el renderizador propio.

## 13. Metas de rendimiento **[Propuesta]**

Estas cifras son metas iniciales. Mídelas y ajústalas con datos reales.

| Métrica | Meta |
|---|---|
| CPU con la app quieta | ~0 % |
| Memoria de una app vacía en escritorio | Menos de 150 MB con la GPU, 40 MB con la CPU (registro 0018) |
| Arranque en frío de una app simple | Menos de 300 ms |
| Tiempo de fotograma en uso normal | Menos de 8 ms (para 120 Hz) |
| Lista virtualizada de 100 000 elementos | 60 fps estables |
| Tamaño del runtime en escritorio | Menos de 15 MB |

- Cada versión mide estas métricas en CI.
- Una regresión notable bloquea la integración.

## 14. Crates **[Propuesta]**

| Crate | Responsabilidad |
|---|---|
| `dryn-render` | Lista de dibujo, backends GPU y CPU, atlas, imágenes |
| `dryn-text` | Fuentes, forma de texto, edición, IME |
| `dryn-layout` | Interfaz de diseño sobre `taffy` |
| `dryn-anim` | Interpolación, resortes, curvas |
| `dryn-ui` | Widgets, estado, estilo, foco, gestos, semántica |
| `dryn-platform` | Ventanas, eventos, IME, puentes de accesibilidad |

Reglas de dependencia:
- `dryn-render` no conoce widgets.
- `dryn-layout` no conoce el dibujo.
- `dryn-ui` no conoce una plataforma concreta.
- Todo el código específico de plataforma vive en `dryn-platform`.

## 15. Pruebas obligatorias

- **Imágenes de referencia:** el backend CPU renderiza escenas y se comparan con imágenes guardadas.
- **Diseño:** pruebas de casos conocidos y pruebas de propiedades, incluido el espejo de derecha a izquierda.
- **Texto:** casos de escrituras complejas, bidireccional y emojis.
- **Entrada:** simulación de eventos, gestos y composición IME.
- **Accesibilidad:** comparación del árbol semántico, incluido `lang`.
- **Rendimiento:** pruebas con `criterion` y medición de tiempo de fotograma.
- **Reposo:** prueba de que una app quieta no genera fotogramas.
- **Pseudo-localización:** detecta textos cortados.
- **Fuzzing:** entradas de texto y archivos de imagen dañados.

## 16. Prototipos antes de construir **[Decidido]**

El agente de desarrollo debe hacer estos prototipos pequeños, en este orden:

1. **P1:** ventana de escritorio con rectángulos redondeados y texto, con GPU y con CPU.
2. **P2:** campo de texto con cursor, selección y composición IME.
3. **P3:** la misma escena en Android, con teclado en pantalla.
4. **P4:** árbol semántico leído por un lector de pantalla.
5. **P5:** lista virtualizada de 100 000 elementos a 60 fps.
6. **P6:** medir CPU en reposo y memoria base.

Cada prototipo termina con un informe corto: qué funcionó, qué falló y qué se recomienda.
Si un prototipo falla, se revisa la decisión antes de seguir.

### Puntos fijados por los prototipos de M1

- **[Decidido]** (registro 0017) Bibliotecas: `winit`, `wgpu`, `tiny-skia` con `softbuffer`, `cosmic-text`, `taffy`, `accesskit`; fuente incluida Noto Sans.
- **[Decidido]** (registro 0009) El adaptador por defecto es la GPU de bajo consumo; un ajuste de proyecto pide alto rendimiento.
- **[Decidido]** (registro 0018) Las apps dibujan con la GPU por defecto; un ajuste de proyecto pide la CPU. **[Abierto]** su nombre.
- **[Decidido]** (registro 0009) En Windows el backend de `wgpu` por defecto es Direct3D 12.
- **[Decidido]** (registro 0009) Las listas virtuales pueden costar unos 12 bytes de memoria por fila.
- **[Decidido]** (registro 0008) La fuente por defecto puede usar la SIL OFL 1.1.
- **[Propuesta]** Las listas virtuales anclan la primera fila visible cuando cambian las alturas medidas por encima.
- **[Propuesta]** Izquierda y Derecha mueven el cursor en orden visual en texto bidireccional.
- **[Propuesta]** El campo de texto resalta el segmento que el IME está convirtiendo.

## 17. Preguntas abiertas

- [ ] Curvas vectoriales libres. Las formas simples usan sombreadores propios (registro 0017).
- [x] Biblioteca de texto: `cosmic-text` (registro 0017).
- [x] Biblioteca de ventanas: `winit` (registro 0017).
- [ ] Soporte de IME en móvil.
- [ ] Física de desplazamiento por plataforma o única.
- [ ] Desenfoque y efectos costosos.
- [ ] Sintaxis final de temas, estilos y estados.
- [ ] Renderizado de subpíxeles en texto.
- [ ] Animaciones compartidas entre pantallas.
- [ ] Soporte de vídeo, cámara y audio: biblioteca por plataforma.
- [ ] Soporte de varias ventanas y varias pantallas.
- [ ] Modo sin GPU: calidad y rendimiento aceptables.
- [ ] Fuentes de respaldo por escritura: paquetes opcionales o del sistema.
