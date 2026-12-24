<!-- source: docs/decisions/0025-signed-templates.md | hash: 4da14a9cf0d2e471 -->

# 0025 — Plantillas firmadas por GitHub, y su descarga (M4)

- Estado: **Aceptada**
- Fecha: 2026-12-23
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

`dryn export` mete las apps en una plantilla que descarga. Una plantilla falsa metería código ajeno en todas las apps.

## Decisión

- Una clave Ed25519 firma las plantillas y nada más.
- Su mitad secreta es un secreto del repositorio en GitHub, y solo la usa el trabajo que publica versiones. Xarvox guarda una copia fuera del repositorio.
- `dryn` lleva la mitad pública (`crates/dryn-pack/assets/templates.pub`).
- `dryn export` descarga la primera vez la plantilla de su propia versión. Comprueba la firma antes de mirar nada más.

Detalles técnicos, elegidos por el agente de desarrollo:

- El secreto está en el entorno `release` de GitHub, que solo acepta etiquetas `v*`.
- `SHA256SUMS.sig` es la firma de `SHA256SUMS`, hecha con `openssl`. Los nombres de la lista llevan la versión, así que una plantilla vieja no puede pasar por nueva.
- `aws-lc-rs` comprueba la firma. `reqwest` ya la usa para HTTPS. Sus licencias están en la lista permitida.
- La descarga solo usa HTTPS y tiene un límite de tamaño. Respeta `HTTPS_PROXY`.

## Alternativas

- Firmar a mano en el ordenador de Xarvox: más seguro si alguien entra en la cuenta de GitHub, pero es trabajo en cada versión.

## Consecuencias

- Quien controle la cuenta de GitHub puede firmar plantillas. La cuenta necesita la verificación en dos pasos.
- Si la clave se pierde o la roban, hace falta una versión nueva de `dryn` con otra clave. Las instaladas siguen con la vieja.
- Las apps exportadas no crecen: solo `dryn` lleva la red y la firma.
