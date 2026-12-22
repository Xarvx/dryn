<!-- source: docs/decisions/0021-tasks-and-files.md | hash: a9665a16559bbdca -->

# 0021 — Tareas y el módulo `files`

- Estado: **Propuesta**
- Fecha: 2026-12-22
- Propuesto por: agente de desarrollo. Xarvox aprobó empezar esta parte antes de M7 y que la ventana no se congele mientras lee o guarda. Los detalles de abajo esperan aprobación.

## Contexto

El Bloc de notas (M4) necesita abrir y guardar archivos, pero `async`, `await`, `spawn` y `files` estaban previstos para M7. Además, la especificación se contradecía:

- La sección 12 dice que los archivos se esperan con `await`. El ejemplo del Bloc de notas los leía y escribía sin él, lo que congelaría la ventana.
- El ejemplo usaba `try` en funciones que no declaran `fails`. El lenguaje lo rechaza.

## Decisión

- Una parte de M7 pasa a M3: `async fn`, `await`, `spawn llamada()`, `spawn:` y cuatro funciones de `files`.

| Función | Da |
|---|---|
| `await files.pick_open()` | `Text?`: una ruta, o `none` si el usuario cancela |
| `await files.pick_save()` | `Text?`: una ruta, o `none` si el usuario cancela |
| `await files.read_text(path)` | `Text`, o falla con `files.FileError` |
| `await files.write_text(path, text)` | Nada, o falla con `files.FileError` |

- Las cuatro necesitan `await`. `FileError` tiene un `message`.
- Una tarea empieza cuando termina el evento que la lanzó, antes de volver a describir la vista.
- Una tarea recibe una copia de las variables que la rodean. El `state` lo usa directamente.
- Una tarea no tiene a quién dar un error: debe tratarlo dentro con `try:` y `catch`, o con `or`. Si no, el programa no compila.
- `files` es un nombre del lenguaje: no se puede importar un archivo `files.ds` del proyecto.
- Los archivos se leen y escriben de uno en uno, en orden, en un hilo propio. Al cerrar la ventana se espera a lo que se está guardando.
- Los diálogos son los del sistema, mediante `rfd` (MIT). `pollster` (MIT o Apache-2.0), que `wgpu` ya usaba, los espera.

## Alternativas

- `files.read_text()` sin `await`, como en el ejemplo anterior: más simple de escribir, pero un disco lento o una carpeta de red congela la ventana.
- Código propio para los diálogos de cada sistema: sin dependencia, pero mucho más código, con `unsafe`.

## Consecuencias

- El ejemplo del Bloc de notas de la especificación trata sus errores con `try:` y `catch`.
- `Task[T]`, `.cancel()`, `offload`, los canales y `shared` siguen en M7.
- Un programa de consola todavía no puede esperar a `files` (`R0008`).
- Solo se lee texto UTF-8.
