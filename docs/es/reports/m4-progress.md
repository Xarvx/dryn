<!-- source: docs/reports/m4-progress.md | hash: 5d01f0cb395ac050 -->

# Avance de M4

Fecha: 2026-12-22. Estado: **en curso.**

## Hecho

- `dryn-pack`: escribe y lee archivos `.dpk`. El lector comprueba versiones, límites y hashes; las pruebas cortan el archivo y cambian cada uno de sus bytes.
- `dryn-vm`: programas como bytes, con una versión. Una app exportada no lleva líneas ni nombres de funciones.
- `dryn-runtime` es también un programa: ejecuta la app que hay al final de su propio archivo. Abre apps con ventana y programas de consola. Un error se muestra en un diálogo del sistema.
- `cargo xtask template`: compila el runtime y deja la plantilla, con sus hashes y las licencias de lo que contiene, en `~/.dryn/templates` (o en `DRYN_HOME`).
- `dryn export windows [proyecto]`: escribe `build/windows/<nombre>.exe` y `THIRD-PARTY-LICENSES.txt`, con el nombre y la versión que muestra Windows. Dos exportaciones dan los mismos bytes.
- Los programas llevan dentro el runtime de C (`crt-static`): sin él, el `.exe` pedía `VCRUNTIME140.dll`, que un Windows nuevo no tiene.

## Pruébalo

```
cargo xtask template
cargo run --release -p dryn-cli -- export windows examples/notes
```

## Reglas provisionales

Los documentos no las dicen; esperan aprobación:

- El destino se llama `windows` y da un `.exe` para procesadores de 64 bits.
- El resultado va a `build/<destino>` dentro del proyecto, una carpeta que `dryn new` ya ignora.
- Solo se puede exportar un proyecto, y su `dryn.toml` necesita `id` y `version`. Una versión son de uno a cuatro números.
- `DRYN_HOME` cambia la carpeta `~/.dryn`.
- La ventana de una app empieza en 800 x 600. `dryn.toml` todavía no puede cambiarlo.
- Una app solo la puede ejecutar un runtime con su misma versión de bytecode.
- El índice del `.dpk` es CBOR. El bytecode usa `postcard`.

## Frente a la especificación

- La cabecera del `.dpk` decía 64 bytes, pero sus campos sumaban 62. La parte reservada es ahora de 8 bytes en vez de 6.
- `docs/payload-spec.md` pide un trozo de bytecode por cada módulo, cargado cuando haga falta. Por ahora hay **uno para todo el programa**: es pequeño, y los trozos separados hay que enlazarlos al arrancar.

## Medidas

Windows 10, un i7 de 7.ª generación, para el Bloc de notas:

| Qué | Resultado |
|---|---|
| Exportar | De 1,3 a 1,5 s, con `dryn` compilado sin optimizar |
| Tamaño del `.exe` | 11,6 MB, por debajo de la meta de 15 MB. La app en sí son 989 bytes |
| Memoria en uso | 143 MB (117 privados); no trabaja en reposo |

Copiado solo a una carpeta vacía, abre y cierra bien. Si cambia un byte de la app, un diálogo dice que está dañada. Este equipo tiene las herramientas de desarrollo, así que **no** es uno limpio. La plantilla contiene además rutas del equipo que la compiló, dentro de mensajes de Rust; la CI tendrá que quitarlas.

## Sin hacer

- AppImage, y `dryn inspect` y `dryn build`.
- El verificador no comprueba el acceso a campos privados. El registro 0016 lo dejó para M4.
- El icono: `dryn.toml` aún no tiene forma de nombrar uno. La app muestra el de Windows.
- Firmar. Una firma se escribe después del payload, y el lector todavía no la salta: **un `.exe` firmado no encontraría su app.**
- Plantillas publicadas, descargadas y firmadas, y la CI que las hace. Dónde se publican está **[Abierto]**.
- Plantillas `dev`, el nombre de la app en varios idiomas, y fuzzing con `cargo-fuzz`.
- El `.exe` no se ha probado en otro equipo ni con un antivirus. Sin firma, Windows puede avisar al descargarlo.
