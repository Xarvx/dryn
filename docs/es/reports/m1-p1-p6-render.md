<!-- source: docs/reports/m1-p1-p6-render.md | hash: 0bc720a09c55aadf -->

# Informe M1: P1 (ventana, rectángulos, texto, GPU y CPU) y P6 (reposo y memoria base)

Estado: **P1 superado en parte, P6 superado sobre el prototipo de ventana.** Código: `prototypes/p1-render/` (desechable).
Máquina: Windows 10, Intel i7 de 7.ª generación, GTX 1060 e Intel HD 630. Crates: `tiny-skia` 0.12.0 (BSD-3-Clause),
`wgpu` 31.0.1, `fontdue` 0.9.5, `winit` 0.30.13, `softbuffer` 0.4.8, `pollster`, `bytemuck`. Todas las licencias están permitidas.

## Resultados de P1

| Criterio | Resultado |
|---|---|
| Ambos backends dibujan la misma escena | Superado. Rectángulos redondeados (con un círculo y uno translúcido) y texto, rasterizados una vez con `fontdue` y compuestos por ambos backends |
| Salida de CPU idéntica byte a byte entre dos ejecuciones | Superado (mismo hash, también en una escena solo de formas sin texto) |
| Salida de CPU idéntica entre Linux y Windows | **No probado.** Aquí no hay máquina Linux. El hash de la escena solo de formas, `98f0017f198c2bd2`, queda registrado en la salida de `tests/cpu.rs` para que la CI en Linux y macOS lo compare |
| GPU dentro de una tolerancia documentada | Superado. Diferencia máxima por canal 35 de 255, media 0,022, sobre 614 400 canales; solo 476 canales difieren en más de 8 (bordes de las esquinas redondeadas: curvas cúbicas en CPU, distancia con signo en GPU). Lado a lado las dos imágenes se ven iguales |
| Vuelve a CPU si falla la GPU | Superado. Sin ningún backend permitido, `render_with_fallback` devuelve el fotograma de CPU y el motivo |

### Hallazgos

- La prueba de GPU se ejecutó en la **Intel HD 630** con Vulkan, porque la preferencia de energía por defecto elige el
  adaptador de bajo consumo. La GTX 1060 no se probó. Hace falta un ajuste del producto para "qué GPU usar".
- La colocación de glifos es simple (anchos de avance, sin shaping, sin bidireccional, sin kerning). Prueba la composición,
  no la calidad del texto. Eso es trabajo de P2. No se probó `cosmic-text` ni `parley`.
- El determinismo del texto entre plataformas necesita una **fuente incluida en el repositorio**. La prueba usa una fuente
  del sistema (`DRYN_TEST_FONT` o Segoe UI), así que su hash cambia por máquina. Incluirla exige decidir la licencia de la fuente:
  Noto Sans o Inter están bajo la SIL OFL, que no está en la lista de licencias permitidas para dependencias. **Pregunta para
  Xarvox** (en la respuesta final de esta tarea).
- La demo de ventana presenta píxeles de CPU con `softbuffer`. **No se presentó el resultado de la GPU en una superficie de ventana**;
  el backend GPU dibuja fuera de pantalla y lee el resultado. El camino con superficie es el siguiente paso de P1.
- `wgpu` 31 tiene cambios de API respecto a tutoriales antiguos (sin argumento `trace`, `Option` en layouts de bind group y buffers de vértices,
  `get_mapped_range` devuelve un `Result`). Hay que contar con cambios al actualizar.

## Resultados de P6 (prototipo de ventana, backend de CPU)

| Criterio | Objetivo | Resultado |
|---|---|---|
| Fotogramas en reposo | cero | 0 fotogramas en 15 s |
| CPU en reposo | cerca de 0 % | 0,0 ms de tiempo de CPU en 15 s |
| Memoria base | por debajo de 40 MB | 36,4 MB de memoria de trabajo (26,7 MB privada) |
| Arranque en frío | por debajo de 300 ms | unos 130 ms desde `main` hasta el primer fotograma presentado (incluye cargar la fuente y crear la ventana). Medir el proceso entero desde PowerShell dio 605 ms, sobre todo por la creación del proceso y el script de sondeo; toma 130 ms más el inicio del proceso como cifra real y vuelve a medir con una herramienta mejor |

El bucle de eventos usa `ControlFlow::Wait` y solo redibuja bajo petición, como dice la decisión de `docs/render-spec.md`.
La memoria queda cerca del presupuesto incluso con una escena trivial: cuentan el archivo de fuente del sistema y la superficie de la ventana.
P5 y un contexto de GPU real la subirán. Hay que vigilar esta cifra.

## Lo que sigue abierto en P1

1. Ejecutar el hash de la escena solo de formas en Linux (CI).
2. Presentar el fotograma de GPU en una ventana (superficie de `wgpu`) y probar que la superficie falle al iniciarse.
3. Elegir el adaptador de GPU (preferencia de alto rendimiento) y comparar con la GTX 1060.
4. Decidir la fuente de pruebas y su licencia.

## Conclusión

Ningún hallazgo cambia un punto **[Decidido]**. Dibujar con dos backends desde una escena funciona, el comportamiento en reposo
es correcto y el respaldo funciona. La afirmación de determinismo por plataforma del backend de CPU aún no está probada.
