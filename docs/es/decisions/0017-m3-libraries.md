<!-- source: docs/decisions/0017-m3-libraries.md | hash: f237bf6f0ad313e4 -->

# 0017 — Bibliotecas para la interfaz de escritorio (M3)

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`docs/render-spec.md` enumeraba candidatas. Los prototipos P1, P2, P4, P5 y P6 de M1 probaron la mayoría.

## Decisión

| Pieza | Biblioteca | Probada en M1 |
|---|---|---|
| Ventana y entrada | `winit` 0.30 | Sí |
| Dibujo en la GPU | `wgpu` (ya estaba decidido) | Sí, fuera de pantalla |
| Respaldo en CPU | `tiny-skia`, mostrado con `softbuffer` | Sí |
| Formas en la GPU | Sombreadores propios sencillos | Sí |
| Texto | `cosmic-text` | Sí |
| Layout | `taffy`, detrás de una interfaz propia | Sí |
| Lectores de pantalla | `accesskit` | Sí, en Windows |
| Fuente incluida | Noto Sans, latina | No |

## Consecuencias

- No se usan `vello` ni `lyon`. Las curvas libres siguen **[Abierto]** hasta que un widget las necesite.
- Falta demostrar: mostrar en una ventana un cuadro de la GPU, el límite de memoria con GPU y el cursor en texto de derecha a izquierda.
- El teclado móvil en `winit` sigue **[Abierto]**.
