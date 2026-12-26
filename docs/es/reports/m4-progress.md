<!-- source: docs/reports/m4-progress.md | hash: c513dcf40d388df0 -->

# Avance de M4

Fecha: 2026-12-26. Estado: **en curso.**

## Hecho

- `dryn-pack`: escribe y lee archivos `.dpk`. El lector comprueba versiones, límites y hashes; las pruebas cortan el archivo y cambian cada uno de sus bytes.
- `dryn-vm`: programas como bytes, con una versión. Una app exportada no lleva líneas ni nombres de funciones.
- `dryn-runtime` es también un programa: ejecuta la app que hay al final de su propio archivo. Abre apps con ventana y programas de consola. Un error se muestra en un diálogo del sistema.
- `cargo xtask template`: compila el runtime y deja la plantilla, con sus hashes y las licencias de lo que contiene, en `~/.dryn/templates` (o en `DRYN_HOME`).
- `dryn export windows [proyecto]`: escribe `build/windows/<nombre>.exe` y `THIRD-PARTY-LICENSES.txt`, con el nombre y la versión que muestra Windows. Dos exportaciones dan los mismos bytes.
- `dryn build` escribe solo el `.dpk`, y `dryn inspect` muestra lo que contiene un `.dpk` o un `.exe` exportado y lo comprueba.
- Un `.exe` firmado encuentra su app: se salta la firma que va detrás. Probado con `signtool` y un certificado de prueba.
- Campos privados (pendiente de M2): cada acceso dice el tipo del valor. El verificador comprueba que el campo sea público o que la función sea un método de ese tipo, y la máquina comprueba que el valor sea de verdad de ese tipo. También se rechaza crear desde otro archivo un `type` con campos privados.
- `icon` en `dryn.toml`: lo muestran el `.exe` y la ventana. Sin él, muestran un icono sencillo de Dryn (registro 0024).
- Un trabajo de CI hace los archivos de una etiqueta, los firma y los deja en una release en borrador. Con él se publicó la versión preliminar `0.1.0-alpha.1` (registro 0026).
- `dryn export` descarga la plantilla la primera vez y comprueba su firma (registro 0025). Probado con la versión preliminar publicada: funcionan el `dryn.exe` del ZIP, un proyecto nuevo y el Bloc de notas. La primera exportación tardó 6 s con la descarga y la siguiente 0,2 s.
- Los programas llevan dentro el runtime de C (`crt-static`): sin él, el `.exe` pedía `VCRUNTIME140.dll`, que un Windows nuevo no tiene.

## Pruébalo

```
cargo xtask template
cargo run --release -p dryn-cli -- export windows examples/notes
```

## Reglas

Las reglas que aquí eran provisionales se aceptaron con el registro 0023. Ahora están en `docs/payload-spec.md`.

## Frente a la especificación

- La cabecera del `.dpk` decía 64 bytes, pero sus campos sumaban 62. La parte reservada es ahora de 8 bytes en vez de 6.
- `docs/payload-spec.md` pide un trozo de bytecode por cada módulo, cargado cuando haga falta. Por ahora hay **uno para todo el programa**: es pequeño, y los trozos separados hay que enlazarlos al arrancar. Aceptado en el registro 0023.

## Medidas

Windows 10, un i7 de 7.ª generación, para el Bloc de notas:

| Qué | Resultado |
|---|---|
| Exportar | De 1,3 a 1,5 s, con `dryn` compilado sin optimizar |
| Tamaño del `.exe` | 11,6 MB, por debajo de la meta de 15 MB. La app en sí son 989 bytes |
| Memoria en uso | 143 MB (117 privados); no trabaja en reposo |

Copiado solo a una carpeta vacía, abre y cierra bien. Si cambia un byte de la app, un diálogo dice que está dañada. Este equipo tiene las herramientas de desarrollo, así que **no** es uno limpio. La plantilla ya no contiene las carpetas del equipo que la compiló.

## Linux, a prueba

`cargo xtask template` hace también la plantilla de Linux de 64 bits. No se publica, y `dryn export linux` no existe: cómo se empaqueta la app sigue abierto (ver "Linux" en `docs/payload-spec.md`). Para la prueba, el payload va detrás del programa, como en Windows.

| Dónde | Resultado |
|---|---|
| Ubuntu 26.04 en WSL 2, con Wayland | El Bloc de notas se abre y muestra lo mismo que en Windows. 78 MB en uso (9 privados), sin trabajo en reposo |
| Ubuntu 22.04 y 26.04 en GitHub, sin pantalla, con Wayland y X11 | `.github/try-linux.sh` abre 5 veces el Bloc de notas en cada uno y mira lo que muestra X11 |

- El programa ocupa 16,9 MB, por encima del objetivo de 15 MB. Comprimido, 5,2 MB.
- Necesita glibc 2.35 (Ubuntu 22.04 o posterior), porque se compila ahí.
- Con X11 necesita `libxkbcommon-x11`. Sin ella, la biblioteca de ventanas se cae (panic).
- Una GPU que es solo un programa (Mesa tiene una) ya no dibuja ventanas, y sin GPU la ventana conserva lo que ya la dibujaba.
- En WSL, la primera ventana tras arrancarlo suele hacer caer su escritorio, y la app se cierra. Las siguientes se abren. Pasa cuando la biblioteca de ventanas redibuja la barra de título. Los escritorios de GitHub no lo hacen, así que parece un error de WSL.
- Sin probar: un equipo Linux real, una GPU real, la barra de título a la vista, los diálogos de abrir y guardar archivos, y un lector de pantalla.

## Sin hacer

- AppImage.
- `dryn inspect --json`.
- Firmar desde `dryn export`. Por ahora hace falta una herramienta externa, como `signtool`.
- El comando `dryn templates`.
- Plantillas `dev`, el nombre de la app en varios idiomas, y fuzzing con `cargo-fuzz`.
- El `.exe` no se ha probado en otro equipo ni con un antivirus. Sin firma, Windows puede avisar al descargarlo.
