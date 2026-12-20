<!-- source: docs/decisions/0001-license-zlib.md | hash: 8c4ef832d85ed301 -->

# 0001 — Licencia zlib y propietario

- Estado: **Accepted**
- Fecha: 2026-12-20
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Dryn es de código abierto y público.
El runtime de Dryn va incrustado en cada app que los usuarios exportan.
El propietario prefería zlib. MIT u otra licencia era aceptable si la dirección del proyecto lo exigía.

## Opciones

| Opción | Ventajas | Costos |
|---|---|---|
| zlib | No exige aviso de licencia en los binarios. Uso comercial libre. Simple | Sin concesión explícita de patentes |
| MIT | Muy conocida | Exige el aviso en las copias. Afecta a cada app exportada |
| MIT + Apache-2.0 | Cubre patentes. Estándar en Rust | Dos textos. Avisos exigidos en los binarios |
| Copyleft (GPL, MPL) | Protege el código abierto | Ata a las apps exportadas. Choca con el objetivo |

## Decisión

Usar **zlib** (SPDX: `Zlib`).
Titular de los derechos: "Xarvox and the Dryn contributors".

## Consecuencias

- Cada archivo fuente empieza con `// SPDX-License-Identifier: Zlib`.
- Cada `Cargo.toml` declara `license = "Zlib"`.
- Las dependencias deben usar una licencia compatible. La lista permitida está en `CLAUDE.md`.
- `dryn export` incluye un archivo de licencias de terceros en cada app.
- No hay concesión explícita de patentes. El propietario lo acepta.
- La licencia no concede derechos de marca. "Dryn", "DScript" y "Xarvox" están reservados.
- Cambiar la licencia después exige el acuerdo de todos los contribuyentes.
  Por eso se exige un certificado de origen del desarrollador (DCO) desde el primer día.
