<!-- source: docs/reports/m1-p5-list.md | hash: af8f421f646eaa4b -->

# Informe M1: P5, lista virtualizada de 100 000 elementos

Estado: **superado en tiempo de cómputo; la memoria casi no crece, pero no es exactamente plana** (ver hallazgos).
Código: `prototypes/p5-list/` (desechable). Crates: `taffy` 0.17.0 (MIT), `fontdue` y `p1-render` para el backend de CPU.
Máquina: Windows 10, Intel i7 de 7.ª generación. Build release. No se usó ventana: se mide el trabajo por fotograma
(diseño, construcción de la escena, dibujo en CPU), no la presentación ni el vsync.

## Qué se construyó

- Filas de distinta altura: avatar, título, un cuerpo que se parte en 1 o más líneas y una etiqueta de hora.
  Cada fila visible se calcula con un árbol flex en `taffy` (fila que contiene una columna, hijos fijos y con crecimiento).
- Un árbol de Fenwick guarda las alturas de las filas, así que "posición de la fila i" y "fila en la posición y" cuestan `O(log n)`.
- Las filas no vistas usan una altura estimada de 64 px. Una fila la mide `taffy` la primera vez que se hace visible y su
  altura real reemplaza la estimación. El contenido de la fila sale de una función, así que no se guardan datos de elementos.
- Los mapas de bits de glifos se guardan en caché por carácter y tamaño.

## Resultados (3 000 fotogramas desplazados en una vista de 480 x 640, y luego 200 saltos)

| Filas | Diseño y escena, p50 / p99 / máx | Con dibujo en CPU, p50 / p99 / máx | Saltar a una fila y dibujar un fotograma, p50 / máx | Nodos de diseño por fotograma |
|---|---|---|---|---|
| 1 000 | 0,24 / 0,45 / 0,65 ms | 0,98 / 1,56 / 3,2 ms | 0,26 / 0,54 ms | 72 |
| 100 000 | 0,24 / 0,44 / 0,65 ms | 0,97 / 1,56 / 10,8 ms | 0,45 / 0,90 ms | 120 |
| 1 000 000 | 0,24 / 0,45 / 1,14 ms | 0,98 / 1,51 / 5,7 ms | 0,43 / 0,87 ms | 120 |

Velocidad de la estructura sola: 1 millón de actualizaciones de altura en 12 ms; 1 millón de búsquedas de "fila en la posición" en 112 ms (unos 0,11 us cada una).

Memoria (bytes que añade la lista, contados con un envoltorio del asignador; incluye unos 17 MB de la fuente analizada):

| Filas | Crecimiento respecto a 1 000 filas |
|---|---|
| 100 000 | +1,2 MB |
| 1 000 000 | +12,6 MB |

## Frente a los criterios

- **60 fps:** el trabajo por fotograma queda muy por debajo de 16 ms (p99 de 1,6 ms con dibujo en CPU). Apareció un valor atípico de 10,8 ms una vez
  en 3 000 fotogramas con 100 000 filas (primera rasterización de glifos o una ráfaga de mediciones). Aun así cabe en el presupuesto.
- **La memoria crece con los elementos visibles, no con el total:** los nodos de diseño y la escena dependen solo de las filas visibles (72 a 120 nodos
  por fotograma, sea cual sea el total). Pero el árbol de alturas y las marcas cuestan **unos 12 bytes por fila**, así que la memoria sí crece de forma lineal con
  el número, solo que muy despacio (12 MB para un millón de filas). Una estructura dispersa (guardar solo las filas medidas y estimar el resto)
  la dejaría plana. Hay que decidir si 12 bytes por fila es aceptable. La redacción del criterio ("no proporcional") no se cumple de forma estricta.
- **Saltar a un índice es instantáneo:** menos de 1 ms, incluido dibujar un fotograma.
- **El diseño se recalcula solo en el rango afectado:** solo se calculan las filas visibles; cada fila se mide una vez.

## Hallazgos

- **Saltos de la barra de desplazamiento:** como las filas sin medir usan una estimación, la altura total cambia al medirse las filas
  (6,45 millones de px con 100 000 filas tras 2 114 mediciones). El control de la barra y el contenido bajo él pueden moverse.
  Este prototipo no ancla la primera fila visible cuando cambian las alturas por encima de ella; es un problema conocido de las listas virtuales y necesita
  una regla en `docs/render-spec.md` (anclaje del desplazamiento).
- Crear un árbol nuevo de `taffy` por cada fila en cada fotograma fue lo bastante rápido (0,24 ms para unas 10 filas). Reutilizar nodos no
  hace falta por ahora.
- La medición de texto es un ajuste de palabras voraz con los mismos anchos de glifo simples de P1. El shaping real (P2) costará más por
  fila; hay que volver a medir entonces.
- Sin cubrir: imágenes de tamaño variable, selección entre filas, foco de teclado y accesibilidad de filas virtualizadas (P4 debe
  resolver "elemento 5 000 de 100 000" para lectores de pantalla), reordenación e inserciones animadas.

## Conclusión

Ningún cambio en un punto **[Decidido]**. Una lista virtualizada sobre `taffy` cumple el presupuesto de fotograma con mucho margen.
Hay que añadir a la spec de render: una regla de anclaje del desplazamiento y la decisión sobre la memoria por fila.
