<!-- source: docs/reports/m1-s2-s3-packaging.md | hash: bb65199f0fa25f9e -->

# Informe M1: S2 (inyectar un payload en un `.exe` de Windows) y S3 (reconstruir un AppImage)

Estado: **S2 superado salvo la prueba de antivirus. S3 superado solo en la lógica: nunca se ejecutó en Linux.**
Código: `prototypes/s2-exe/` y `prototypes/s3-appimage/` (desechables). Máquina: Windows 10.

## S2: `.exe` con overlay, icono e información de versión

Crate: `editpe` 0.2.4 (BSD-2-Clause, permitida; `cargo deny` licencias ok para todo el árbol).
La plantilla es un programa Rust pequeño que lee el overlay de su propio ejecutable. El inyector añade el
overlay y reescribe los recursos.

| Criterio | Resultado |
|---|---|
| El ejecutable sigue funcionando | Superado. El `.exe` modificado arranca e imprime su payload |
| Lee su overlay mediante la cola | Superado. Cola: `payload`, longitud (u64), hash FNV-1a (u64), magia `DRYNPAY1`. Un hash o magia incorrectos significan "sin payload" |
| Recursos de icono y versión | Superado. Windows informa versión 1.2.3.4, producto, empresa y descripción; el icono extraído es el entregado (anillo azul, comprobado como imagen) |
| Salida determinista | Superado. Dos inyecciones dan bytes idénticos. Inyectar sobre un `.exe` ya inyectado también da bytes idénticos (idempotente) |
| Sin aviso de antivirus | **No probado.** Windows Defender está desactivado en esta máquina (`MpCmdRun` informa "Product/Feature disabled") |
| Tamaño | Plantilla 121 KB, resultado 143 KB para un payload de 23 bytes y un icono de 256 px |

Notas:

- El overlay queda después de la última sección, así que el cargador de Windows lo ignora. El coste es que **la firma Authenticode debe hacerse
  después de inyectar** (la firma cubre el archivo y un overlay añadido lo cambia). Coincide con la regla de `CLAUDE.md`.
- `editpe` leyó y reconstruyó el directorio de recursos sin romper el archivo. Redimensiona una imagen de icono a varias resoluciones
  (la característica `images` trae el crate `image`; revisar tamaño y licencias cuando esto entre en `dryn-pack`).
- Solo se probó una plantilla compilada por Rust MSVC. Los runtimes reales de Dryn serán más grandes y quizá se compilen distinto (por ejemplo con un
  manifiesto propio); hay que repetir la prueba entonces. `editpe` no soporta ejecutables empaquetados con UPX.
- Faltan una prueba real de antivirus y de la advertencia de SmartScreen para un exe sin firmar, en una máquina con Defender activado.

## S3: reconstruir un AppImage sin `mksquashfs`

Crate: `backhand` 0.25.5 (MIT/Apache-2.0). La prueba construye un "AppImage" de sustitución: una cabecera ELF mínima (como runtime) seguida de una
imagen SquashFS. La reconstrucción localiza el inicio de SquashFS por el final de la tabla de secciones ELF (la regla de AppImage tipo 2), lee la
imagen, reemplaza `payload.dpk` y escribe una imagen nueva tras el mismo runtime.

| Criterio | Resultado |
|---|---|
| Reemplazar el contenido y leerlo de vuelta | Superado (también con un payload aleatorio de 5 MB) |
| Bytes reproducibles | Superado. La misma entrada da la misma salida, y reconstruir una imagen ya reconstruida no cambia nada (marcas de tiempo a 0, un solo propietario) |
| Entrada inválida o truncada | Devuelve un error, sin pánico |
| Funciona con el runtime oficial | Superado. Con el `runtime-x86_64` oficial (type2-runtime, 944 632 bytes, descargado con permiso de Xarvox y fuera del repo), el desplazamiento de SquashFS calculado desde la tabla de secciones ELF es exactamente el tamaño del runtime, y la reconstrucción deja intactos los bytes del runtime |
| Funciona en un Linux limpio | **No probado.** Aquí no hay máquina Linux ni WSL, así que nunca se ejecutó un AppImage reconstruido |

Hallazgos:

- **Licencia:** `backhand` trae `xxhash-rust` 0.8.21 con licencia **BSL-1.0** (Boost Software License). Xarvox aprobó BSL-1.0
  (registro 0005), así que `cargo deny` ya la acepta.
- Por defecto `backhand` compila desde el código fuente bibliotecas de compresión en C (`liblzma`/xz y `zstd`), así que necesita un compilador de C. Los AppImage reales
  usan zstd o xz, así que hacen falta algunas. Las opciones solo en Rust (solo gzip) no podrían leer la mayoría de las imágenes.
- Reescribir lee la imagen completa, así que exportar una app grande cuesta memoria y tiempo proporcionales al tamaño. No se midió con una imagen grande.
- Un AppImage real puede tener datos extra tras SquashFS (una sección de firma o de información de actualización). El de sustitución no los tiene.

## Conclusión

Las dos ideas funcionan en principio con crates permitidos o casi permitidos. Antes de cerrar S2 y S3: prueba de antivirus y ejecución en Linux de un AppImage real
reconstruido (VM limpia). El Plan B de S3 (`mksquashfs` como herramienta opcional) no hace falta por ahora.
