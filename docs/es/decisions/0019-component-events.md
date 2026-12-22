<!-- source: docs/decisions/0019-component-events.md | hash: 58a18c2756c0051f -->

# 0019 — Un componente avisa a su padre con `event` y `emit`

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Un componente recibe datos con `prop`, pero `docs/dscript-spec.md` no daba ninguna forma de avisar a quien lo usa de que algo pasó.

## Opciones

1. `event` y `emit`, que se responden con el mismo `on` de un botón.
2. Una función pasada como `prop`. Sin palabras nuevas, pero habría dos formas de responder a un evento.

## Decisión

La opción 1.

```
pub component Tally:
    pub prop title: Text
    pub event removed

    view:
        Button "Remove {title}":
            on click: emit removed

# whoever uses it, in its own view
Tally title = "Apples":
    on removed: count -= 1
```

## Consecuencias

- Se lee como `on click` y da el mismo tipo de bloque.
- Un evento es privado por defecto, como todo lo demás. `pub event` deja que otros componentes lo escuchen.
- `event` y `emit` solo son especiales justo antes de un nombre. Siguen sirviendo como nombres de variables.

## Detalles elegidos al implementarlo

- La respuesta corre justo donde está el `emit`, y después sigue el componente.
- Un evento que nadie escucha se ignora.
- Una vista no puede emitir, ni siquiera a través de una función (`E0406`).
- Un evento todavía no lleva ningún valor. La sintaxis para enviarlo está **[Abierto]**.
