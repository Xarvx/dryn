<!-- source: docs/reports/m1-i1-icu.md | hash: 8b44bcf8a29e49f8 -->

# Informe M1: I1, plurales y formatos con `icu4x`

Estado: **superado**, salvo la moneda (ver abajo). Plurales, números, fechas, tamaño recortado y carga desde un blob superados.
Código: `prototypes/i1-icu/` (desechable, fuera del workspace). Crate: `icu` 2.4.0 (Unicode-3.0, permitida).

## Resultado

| Criterio | Resultado |
|---|---|
| Las categorías de plural coinciden con CLDR | Superado. `en`: one/other. `es`: one/other y `many` para 1 000 000. `ar`: zero, one, two, few (3), many (11), other (100), las seis. `ja`: siempre other |
| Formato de números | `1,234,567` (en, ar, ja aquí), `1.234.567` (es) |
| Formato de fechas | `December 20, 2026`, `20 de diciembre de 2026`, árabe y `2026年12月20日` |
| Datos por debajo de 2 MB | Superado con margen. Un binario release (optimizado en tamaño, LTO, sin símbolos) con plurales, decimales y fechas de **todos** los idiomas pesa 996 KB. Los datos de cuatro idiomas serán una fracción |

## Blob recortado y carga (medido)

- El blob se generó con `icu4x-datagen` 2.4.0 (`--format blob`), solo con los marcadores que usa el binario del
  prototipo (`--markers-for-bin`) y solo `en`, `es`, `ar`, `ja`.
- Tamaño: **235 322 bytes** (unos 230 KB), o unos **26 KB** comprimido con zlib. Muy por debajo del presupuesto de 2 MB
  (plurales, decimales y fechas largas; deja margen para otros formatos).
- `prototypes/i1-icu/src/bin/blob.rs` lee el blob desde bytes en ejecución (`BlobDataProvider`) y da los mismos
  resultados de plural, número y fecha que la versión con datos compilados. Un idioma que no está en el blob (`fr`)
  devuelve un error, sin pánico. Como el proveedor toma bytes planos, el blob puede ser una sección del payload `.dpk`.

## Sin cubrir

1. El formato de **moneda** está en `icu_experimental`, que no es una API estable. Decidir si depender de ella,
   esperar o formatear moneda con una tabla propia pequeña.
2. Solo se comprobaron fechas largas (`YMD::long`) y decimales. Hora, tiempo relativo y listas no se han probado.

## Conclusión

No hay motivo para cambiar la decisión de usar `icu4x`. El presupuesto de 2 MB es seguro con mucho margen y la carga
desde el payload funciona. El paso `dryn export` ejecutará la librería datagen para los idiomas de la app.
