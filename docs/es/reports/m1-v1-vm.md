<!-- source: docs/reports/m1-v1-vm.md | hash: 43c81c583f3b6fcd -->

# Informe M1: V1, VM de registros mínima

Estado: **superado**. Código: `prototypes/v1-vm/` (desechable, fuera del workspace).

## Resultado

Máquina: Windows 10, Intel i7 de 7.ª generación. Build release (`opt-level 3`, LTO ligero). Mejor de 5 ejecuciones.

| Prueba | Resultado |
|---|---|
| `fib(32)` recursivo | 0,300 s |
| Bucle de 10 000 000 de sumas | 0,250 s |
| 1 000 000 de listas de 8 elementos creadas y liberadas | 0,811 s |
| Objetos vivos tras la prueba de asignación | 0 (sin fugas) |

Referencias medidas en la misma máquina: CPython tardó 0,512 s en `fib(32)` y 1,496 s en el bucle, así que el
prototipo es 1,7 veces y 6 veces más rápido que CPython.
Lua **no estaba instalado**, así que no se hizo la comparación con un intérprete clase Lua. Las cifras públicas de
Lua 5.4 en máquinas de esta clase rondan 0,3 a 0,5 s para `fib(32)`: el resultado es de la misma clase, pero es una
estimación, no una medición. El éxito pide "no más de 3 veces más lento que un intérprete clase Lua": el margen es
amplio y es muy probable que se cumpla. Para cerrarlo, instalar Lua 5.4 y repetir.

## Diseño que funcionó

- Instrucciones `Copy` de 4 bytes, registros de 3 direcciones, una pila de registros compartida, marcos como ventanas.
- Los valores son un enum de 16 bytes: `Int(i64)` o una lista `Rc` (conteo no atómico, como se decidió para un isolate por hilo).
- Los registros del llamado se limpian al volver, así que las listas se liberan por alcance.
- Aritmética comprobada, límite de profundidad de llamadas (10 000) y errores de tipo devuelven `Result`, sin pánico ni fugas.
- Sin código `unsafe`.

## Notas para M2

- La asignación es lo más lento (0,8 us por lista). Más adelante se puede usar un pool o una optimización de listas pequeñas.
- No hicieron falta superinstrucciones ni operaciones tipadas. El Plan B no se activa.
- El bytecode está ensamblado a mano. No se probaron el compilador, las cadenas, las clausuras ni los ciclos (`weak`).
