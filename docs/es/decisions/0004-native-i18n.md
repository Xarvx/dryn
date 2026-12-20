<!-- source: docs/decisions/0004-native-i18n.md | hash: c28176299a72c649 -->

# 0004 — Soporte nativo de varios idiomas

- Estado: **Accepted**
- Fecha: 2026-12-20
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Traducir una app suele exigir hojas de cálculo o herramientas externas.
El propietario quiere el flujo completo centralizado en Dryn.

## Opciones

| Opción | Ventajas | Costos |
|---|---|---|
| i18n nativo con sección propia en Studio | Un solo flujo, archivos de texto amigables con Git, sin herramientas externas | Más trabajo en Studio y CLI |
| Solo biblioteca o plugin | Menos trabajo en el núcleo | Cada app lo resuelve distinto |
| Solo servicios externos | Herramientas existentes | Dependencia de terceros, privacidad, costo |

## Decisión

Dryn soporta varios idiomas de forma nativa.
Studio tiene una sección de primer nivel "Traducciones".
Importar y exportar PO, XLIFF, CSV y JSON es opcional.
La traducción automática no viene integrada.

## Consecuencias

- Nuevo crate `dryn-i18n` y nuevo documento `docs/i18n-spec.md`.
- El diseño usa propiedades lógicas (`start`, `end`) desde M3.
- Los catálogos se compilan dentro del payload. Los datos regionales se recortan a los idiomas de la app.
- Ver `docs/i18n-spec.md` para el diseño completo y las preguntas abiertas.
