<!-- source: docs/decisions/0020-field-label-and-placeholder.md | hash: c771d5f32492a053 -->

# 0020 — `label` y `placeholder` de un campo de texto

- Estado: **Aceptada**
- Fecha: 2026-12-22
- Decidido por: Xarvox (dueño del proyecto)

## Contexto

Todo widget debe tener un nombre para los lectores de pantalla (`docs/render-spec.md`, sección 10). Un `Button` usa su texto, pero un `TextField` no tenía forma de decir para qué sirve.

## Decisión

```
TextField value = name label = "Name" placeholder = "Your name":
    on change new: name = new
```

- `label`: el nombre que dice un lector de pantalla. No se ve en la pantalla.
- `placeholder`: una pista en gris que se ve mientras el campo está vacío.
- Un campo sin `label` compila, con el aviso `W0002`.

## Consecuencias

- El compilador ya puede dar avisos, que `dryn check` y `dryn run` muestran. No hacen fallar un comando.
- `placeholder` no cuenta como nombre: desaparece al escribir.
- La misma regla puede servir para `TextArea` y otros widgets sin texto propio.
