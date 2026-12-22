<!-- source: docs/reports/m1-summary.md | hash: 7fdf6d3278cc7672 -->

# Resumen de M1: resultados de los prototipos y decisiones pendientes

Fecha: 2026-12-22. Estado: **M1 no está terminado.** Todo lo que se puede ejecutar en la máquina de desarrollo (Windows 10) ya se ejecutó.
El resto necesita equipos o cuentas que no hay. El detalle está en cada informe de `docs/reports/`.

## 1. Resultados

| Id | Qué se probó | Resultado | Dato o límite principal |
|---|---|---|---|
| V2 | Lexer por indentación | **Superado** | 74 casos difíciles, fuzzing sin fallos graves (panics) |
| V1 | VM de registros | **Superado** | `fib(32)` 0,30 s. La comparación con Lua es una estimación (Lua no instalado) |
| I1 | Plurales y formatos (`icu4x`) | **Superado**, moneda sin probar | 235 KB de datos para `en`, `es`, `ar`, `ja` |
| P1 | Rectángulos y texto, GPU y CPU | **En parte** | Sin probar el determinismo en Linux ni mostrar fotogramas de GPU en una ventana |
| P6 | Costo en reposo | **Superado** | 0 fotogramas en reposo, 36 MB (presupuesto 40 MB), unos 130 ms hasta el primer fotograma |
| P2 | Campo de texto con IME | **En parte** | El japonés funciona; el cursor falla con texto de derecha a izquierda; sin IME chino ni de Linux |
| P4 | Lector de pantalla | **Superado en Windows** | Cambio de idioma no concluyente (no hay voces instaladas) |
| P5 | Lista de 100 000 elementos | **Superado** | p99 de 1,6 ms por fotograma; unos 12 bytes de memoria por fila |
| S2 | Payload en `.exe` | **Superado**, sin prueba de antivirus | Determinista, el icono y la información de versión funcionan |
| S3 | Reconstruir AppImage | **Solo la lógica** | Nunca se ejecutó en Linux |
| M-1 | Reproducción de audio | **Superado** | 0 cortes en 10 minutos, latencia de unos 30 ms |
| M-2 | Imagen grande, reducida | **Superado para JPEG base** | Pico de 11 MB en vez de 225 MB |
| M-3 | Vídeo H.264 como textura de GPU | **Superado en Windows, en parte** | Sin copias en CPU, cerca del 1 % de un núcleo; sincronización A/V sin probar |

Ningún resultado cambia un punto **[Decidido]**. Ningún criterio de fallo del plan detuvo una línea de trabajo. El problema del cursor en P2 viene del
movimiento en orden lógico del propio prototipo; el movimiento de cursor que ofrece `cosmic-text` no se probó.

## 2. Aún sin ejecutar

| Elemento | Necesita |
|---|---|
| P3 (render y teclado en Android), S1 (APK), M-4, M-5 (parte Android), M-6 | Un móvil Android con depuración USB |
| Ejecución de S3, determinismo de P1, IME de Linux en P2 | Una máquina Linux o virtual |
| S4 (MSI), prueba de antivirus de S2 | Una máquina Windows limpia con Defender activo |
| Parte iOS de M-5, comprobaciones de macOS | Un Mac, un iPhone y una cuenta de desarrollador de Apple |

El mayor riesgo que queda es **P3** (teclado y composición en Android).

## 3. Decisiones para Xarvox

Xarvox aceptó las recomendaciones 1 a 7 el 2026-12-22 (registros 0007 a 0010) y aprobó empezar M2. El punto 8 sigue abierto.

| # | Pregunta | Recomendación y razón | Hace falta antes de |
|---|---|---|---|
| 1 | ¿Aceptas las 8 reglas del lexer del informe V2? | **Aceptar.** Están probadas y no contradicen nada | M2 |
| 2 | ¿Permitir identificadores no ASCII (por ejemplo `año`)? | **Permitir**, siguiendo el estándar de identificadores de Unicode (UAX #31). Dryn apunta a varios idiomas | M2 |
| 3 | ¿Permitir la licencia SIL OFL solo para fuentes? | **Permitir**, solo para fuentes incluidas. Hace falta para una fuente de prueba y texto idéntico en toda plataforma | M3 |
| 4 | ¿Aceptar unos 12 bytes de memoria por fila de lista? | **Aceptar.** 1,2 MB para 100 000 filas; una estructura dispersa puede venir después | M3 |
| 5 | ¿Qué GPU por defecto? | **La de bajo consumo**, con un ajuste de proyecto para alto rendimiento. Cumple el principio 2 | M3 |
| 6 | ¿Usar Direct3D 12 como backend de `wgpu` por defecto en Windows? | **Sí.** La ruta de vídeo lo necesita, y un solo backend es menos que probar | M3 |
| 7 | ¿Usar `symphonia` (MPL-2.0) en el producto? | **Decidir en M10**, tras probar los decodificadores del sistema | M10 |
| 8 | Dirección de contacto para el código de conducta y avisos de seguridad | Sin más recomendación que: no tu correo personal. Sirve un alias del proyecto o los reportes privados de GitHub | Publicar el repositorio |

## 4. Cambios en las especificaciones que salen de los resultados

Se registrarán con la regla R-CAMBIOS cuando se aprueben:

- `docs/dscript-spec.md`: las reglas del lexer (decisiones 1 y 2).
- `docs/render-spec.md`: anclaje del desplazamiento en listas virtuales, movimiento visual del cursor en texto bidireccional, resaltado del segmento que el IME está convirtiendo.
- `docs/services-spec.md`: decodificar imágenes al tamaño mostrado con una caché con presupuesto; la función de audio nunca bloquea ni reserva memoria; la ruta de vídeo en Windows.

## 5. Siguiente paso sugerido

M2 (lenguaje mínimo) solo depende de V1 y V2, que pasaron, y no necesita equipo nuevo. Podría empezar mientras M1 sigue abierto por lo del móvil
y Linux. Esto cambia el orden de los hitos de `docs/roadmap.md`, así que necesita tu aprobación.
