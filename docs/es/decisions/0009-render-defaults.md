<!-- source: docs/decisions/0009-render-defaults.md | hash: a1c3daa8980c941d -->

# 0009 — Valores por defecto de render tras M1

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Los prototipos P1, P5 y M-3 dejaron tres elecciones abiertas (`docs/reports/m1-summary.md`).

## Decisión

1. Por defecto el motor usa la **GPU de bajo consumo**. Un ajuste de proyecto pide alto rendimiento.
2. En Windows el backend de `wgpu` por defecto es **Direct3D 12**, que la ruta de vídeo necesita. El backend de CPU sigue como respaldo.
3. Las listas virtuales pueden costar unos **12 bytes de memoria por fila**. Una estructura dispersa puede venir después.

## Consecuencias

- `docs/render-spec.md` recoge estos puntos.
- `symphonia` en el producto sigue sin decidir hasta M10, tras probar los decodificadores del sistema (sigue vigente el registro 0006).
