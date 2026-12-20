<!-- source: docs/icons-style.md | hash: ee6aea6133a76e4f -->

# Guía de estilo de iconos de Dryn Studio (borrador 0.1)

Ruta en el repositorio: `docs/icons-style.md`.

> Estado: borrador. **Xarvox revisa cada tanda de iconos y esta guía cambia con sus comentarios.**
> El agente de iconos trabaja para el agente principal y sigue esta guía. Si la guía y una petición
> se contradicen, el agente pregunta al agente principal. No elige en silencio.

## 1. Objetivo

Un conjunto de iconos coherente para todo Dryn Studio y la documentación del CLI.
Los iconos deben leerse bien a 16 px, verse nítidos a 24 px y mantenerse tranquilos junto a código denso.
Dryn prioriza el rendimiento y evita la "magia oculta": los iconos son simples, geométricos y predecibles.

## 2. Formato y archivos

- SVG 1.1 plano, escrito a mano. Sin imágenes ráster, sin fuentes incrustadas, sin `<style>`, sin scripts, sin filtros.
- Ubicación: `assets/icons/studio/<name>.svg`. Los nombres van en `kebab-case`, en inglés, por significado
  (`view-blocks.svg`, no `puzzle.svg`).
- Cada archivo empieza con el comentario `<!-- SPDX-License-Identifier: Zlib -->`.
- `viewBox="0 0 24 24"`, sin `width` ni `height` fijos.
- Color: `stroke="currentColor"` y `fill="none"`. La interfaz pinta los iconos con el color del tema.
  Nunca fijes un color. Una forma de acento rellena usa `fill="currentColor"`.
- No hace falta `role="img"` en los archivos; la interfaz pone las etiquetas de accesibilidad. Añade un `<title>` con el nombre en inglés.
- Mantén los trazados cortos. Prefiere primitivas (`rect`, `circle`, `line`, `path`) a trazados largos.
  Sin transformaciones; incorpora las coordenadas a las formas.

## 3. Rejilla y geometría

- Área útil: 20 x 20 dentro de la caja de 24 x 24 (2 px de margen). Mantén el centro visual en (12, 12).
- Grosor de trazo: **1,75**. El mismo en todos los iconos.
- `stroke-linecap="round"` y `stroke-linejoin="round"` en el grupo raíz.
- Radio de esquina de los rectángulos: 2 (controles pequeños) o 3 (contenedores grandes).
- Alinea los trazos a la rejilla de medio píxel cuando se pueda, para que 24 px se vea nítido.
- Separación mínima entre dos trazos: 2 px.
- Ángulos: múltiplos de 45 grados siempre que sea posible.
- Límite de detalle: como máximo 4 formas distintas por icono. Si necesita más, simplifica la idea.

## 4. Lenguaje visual

- **Primero contorno.** Por defecto solo contorno. Se permite una forma pequeña rellena por icono como acento
  (un punto, un triángulo de reproducir) para dar un punto focal.
- **Metáforas:** usa metáforas universales (carpeta, lupa, engranaje). Para conceptos de Dryn:
  - Bloques: una pila de dos o tres rectángulos redondeados con uno desplazado (un bloque que encaja).
  - Código: paréntesis angulares `< >` con una barra.
  - Diseño: un marco rectangular con un cursor pequeño o tiradores en las esquinas.
  - Traducciones: dos bocadillos superpuestos o un par de letras simple; nunca una bandera.
  - Recarga en caliente: una flecha circular con la punta sin rayo. Sin relámpago (evita la "magia").
  - Exportar: una caja con una flecha que sale.
  - Plataformas: formas de dispositivo neutras (móvil, monitor). Sin logotipos de marcas.
- **Sin banderas** para idiomas. Sin formas de marcas ni de marcas registradas. Sin texto ni letras dentro de los iconos,
  salvo el icono de traducción, que puede usar un par de glifos simple dibujado con trazos.
- **Dirección:** los iconos con dirección (atrás, adelante, deshacer, rehacer, enviar) reciben una variante
  espejada con el sufijo `-rtl` solo si el espejo es necesario por significado. Lístalos en la hoja.
- **Estados:** la interfaz cambia el color para hover, pulsado y desactivado. No dibujes variantes de estado.
- **Iconos de estado** (info, aviso, error, éxito): mismo estilo de contorno, distinto glifo; el color
  viene del tema, nunca del archivo.

## 5. Lista de calidad (el agente la ejecuta antes de entregar)

1. XML válido. Se abre en un navegador sin errores.
2. Mismo grosor de trazo, terminaciones y uniones que todos los demás iconos.
3. Nada fuera del área útil, salvo terminaciones redondas que toquen el borde de la caja de 24.
4. Legible a 16 px y a 24 px (renderiza ambos y míralos).
5. Distinto de cualquier otro icono del conjunto a 16 px (no hay dos iconos que se parezcan).
6. Sin colores fijos, sin transformaciones, sin elementos sobrantes.
7. El nombre coincide con el significado. Aparece en la hoja con su propósito.

## 6. Entrega

Cada tanda llega con:

- los archivos SVG en `assets/icons/studio/`;
- una hoja de vista previa `assets/icons/studio/_preview.html`, una página estática que muestra cada icono a 16, 24 y 48 px,
  sobre fondo claro y oscuro, con su nombre (es una ayuda de desarrollo, no un archivo del producto);
- una nota corta con los iconos, sus significados y cualquier duda sobre una metáfora.

Xarvox revisa la tanda y da comentarios. El agente principal los incorpora a esta guía
(sección 7) antes de la siguiente tanda.

## 7. Registro de comentarios

- Tanda 1 (2026-12-20): a Xarvox le gusta el conjunto. No pidió cambios. Las reglas actuales se mantienen.

## 8. Primera tanda (pedida)

Vistas y secciones: `view-code`, `view-blocks`, `view-design`, `view-translations`, `view-split`.
Acciones: `run`, `stop`, `hot-reload`, `export`, `save`, `undo`, `redo`, `search`, `settings`, `add`, `close`.
Paneles: `files`, `preview`, `console`, `network`, `debugger`, `performance`, `inspector`.
Estado: `info`, `warning`, `error`, `success`.
