<!-- source: docs/reports/m1-i1-icu.md | hash: b9844f5b53626e10 -->

# Informe M1: I1, plurales y formatos con `icu4x`

Estado: **superado en parte**. Plurales, números, fechas y tamaño superados. La carga perezosa y la moneda no se han probado.
Código: `prototypes/i1-icu/` (desechable, fuera del workspace). Crate: `icu` 2.4.0 (Unicode-3.0, permitida).

## Resultado

| Criterio | Resultado |
|---|---|
| Las categorías de plural coinciden con CLDR | Superado. `en`: one/other. `es`: one/other y `many` para 1 000 000. `ar`: zero, one, two, few (3), many (11), other (100), las seis. `ja`: siempre other |
| Formato de números | `1,234,567` (en, ar, ja aquí), `1.234.567` (es) |
| Formato de fechas | `December 20, 2026`, `20 de diciembre de 2026`, árabe y `2026年12月20日` |
| Datos por debajo de 2 MB | Superado con margen. Un binario release (optimizado en tamaño, LTO, sin símbolos) con plurales, decimales y fechas de **todos** los idiomas pesa 996 KB. Los datos de cuatro idiomas serán una fracción |

## Sin cubrir (hay que hacerlo antes de cerrar I1)

1. **Carga perezosa desde el payload** (`icu_provider_blob` 2.4.0 existe, misma licencia). Aún no se ha probado.
   Necesita un blob de datos generado para los idiomas de la app (`icu_provider_export`), que es el paso previsto de `dryn export`.
2. Formato de **moneda**. Está en `icu_experimental`, que no es una API estable. Decidir si depender de ella,
   esperar o formatear moneda con una tabla propia pequeña.
3. **Medición del blob recortado.** Los 996 KB son un techo, no la medida de un blob recortado.

## Conclusión

No hay motivo para cambiar la decisión de usar `icu4x`. El presupuesto de 2 MB parece seguro. Siguiente paso (dentro de I1, pequeño):
generar un blob para `en`, `es`, `ar`, `ja`, cargarlo en ejecución y medir su tamaño exacto.
