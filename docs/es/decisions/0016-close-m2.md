<!-- source: docs/decisions/0016-close-m2.md | hash: 1dd4b0ce07f59a32 -->

# 0016 — M2 queda cerrado

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Todo lo que `docs/roadmap.md` pide para M2 está hecho, con dos huecos conocidos.

## Decisión

Se cierra M2 (lenguaje mínimo). Los huecos pasan adelante:

- El verificador de bytecode no comprueba el acceso a campos privados. Se hará en M4, cuando el bytecode se cargue por primera vez desde un archivo.
- El análisis de ciclos al compilar sigue **[Abierto]**; las fugas se avisan al ejecutar (registro 0014).

## Consecuencias

- Sigue M3 (interfaz mínima de escritorio). Sus bibliotecas siguen **[Abiertas]**.
- M1 continúa abierto para los prototipos que necesitan hardware (registro 0010).
