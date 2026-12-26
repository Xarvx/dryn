<!-- source: docs/reports/m4-progress.md | hash: 311b826b2b10a228 -->

# Avance de M4

Fecha: 2026-12-26. Estado: **en curso.**

## Hecho

- `dryn-pack`: escribe y lee archivos `.dpk`. El lector comprueba versiones, límites y hashes; las pruebas cortan el archivo y cambian cada uno de sus bytes.
- `dryn-vm`: programas como bytes, con una versión. Una app exportada no lleva líneas ni nombres de funciones.
- `dryn-runtime` es también un programa: ejecuta la app que hay en su propio archivo. Abre apps con ventana y programas de consola. Un error se muestra en un diálogo del sistema.
- `cargo xtask template`: compila el runtime y deja la plantilla, con sus hashes y las licencias de lo que contiene, en `~/.dryn/templates` (o en `DRYN_HOME`).
- `dryn export windows [proyecto]`: escribe `build/windows/<nombre>.exe` y `THIRD-PARTY-LICENSES.txt`, con el nombre y la versión que muestra Windows. Dos exportaciones dan los mismos bytes.
- `dryn export linux [proyecto]`: escribe `build/linux/<nombre>.AppImage`, también desde Windows. Arranca por sí sola, sin el programa oficial de AppImage (registro 0027).
- `dryn build` escribe solo el `.dpk`, y `dryn inspect` muestra lo que contiene un `.dpk` o una app exportada y lo comprueba.
- Un `.exe` firmado encuentra su app: se salta la firma que va detrás. Probado con `signtool` y un certificado de prueba.
- Campos privados (pendiente de M2): cada acceso dice el tipo del valor. El verificador comprueba que el campo sea público o que la función sea un método de ese tipo, y la máquina comprueba que el valor sea de verdad de ese tipo. También se rechaza crear desde otro archivo un `type` con campos privados.
- `icon` en `dryn.toml`: lo muestran el `.exe` y la ventana. Sin él, muestran un icono sencillo de Dryn (registro 0024).
- Un trabajo de CI hace los archivos de una etiqueta, los firma y los deja en una release en borrador. Con él se publicó la versión preliminar `0.1.0-alpha.1` (registro 0026).
- `dryn export` descarga la plantilla la primera vez y comprueba su firma (registro 0025). Probado con la versión preliminar publicada: funcionan el `dryn.exe` del ZIP, un proyecto nuevo y el Bloc de notas. La primera exportación tardó 6 s con la descarga y la siguiente 0,2 s.
- Los programas llevan dentro el runtime de C (`crt-static`): sin él, el `.exe` pedía `VCRUNTIME140.dll`, que un Windows nuevo no tiene.

## Pruébalo

```
cargo xtask template
cargo run -p dryn-cli -- export windows examples/notes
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
| Exportar | 1,7 s para Linux y 2,3 s para Windows, con `dryn` compilado sin optimizar |
| Tamaño del `.exe` | 10,2 MB, por debajo de la meta de 15 MB. Eran 11,6 antes de compilar los programas como una sola pieza |
| Memoria en uso | 135 MB (117 privados); no trabaja en reposo |

Copiado solo a una carpeta vacía, abre y cierra bien. Si cambia un byte de la app, un diálogo dice que está dañada. Este equipo tiene las herramientas de desarrollo, así que **no** es uno limpio. La plantilla ya no contiene las carpetas del equipo que la compiló.

## Linux

Cada vez que se prepara una versión, `.github/try-linux.sh` prueba las apps exportadas en Ubuntu 22.04 y 26.04, sin pantalla. Si algo falla, no se publica nada:

- El Bloc de notas se abre 5 veces en Wayland y 5 en X11, dibuja su ventana y le dice su `id` al sistema.
- `unsquashfs`, 7-Zip y el propio Linux abren la imagen, y `desktop-file-validate` acepta los datos de la app.
- También arranca desde los archivos de su imagen, y desde una copia en memoria del programa solo, que es lo que hace AppImageLauncher.

A mano, en Ubuntu 26.04 con WSL 2, en Wayland:

| Qué | Resultado |
|---|---|
| Tamaño de la `.AppImage` | 13,0 MB, por debajo de la meta de 15 MB. Eran 16,1 antes de compilar los programas como una sola pieza. La plantilla son 4,5 MB de descarga |
| Memoria en uso | 77 MB (9 privados); no trabaja en reposo |
| El mismo proyecto exportado desde Windows y desde Linux | Los mismos bytes |

- 7-Zip abre la imagen sola, pero no la `.AppImage`: solo mira en los primeros 8 MB de un archivo. Gear Lever usa entonces `unsquashfs`.
- Necesita glibc 2.35 (Ubuntu 22.04 o posterior), porque se compila ahí.
- Con X11 necesita `libxkbcommon-x11`. Sin ella, la biblioteca de ventanas se cae (panic).
- En WSL, la primera ventana tras arrancarlo suele hacer caer su escritorio, y la app se cierra. Las siguientes se abren. Pasa cuando la biblioteca de ventanas redibuja la barra de título. Los escritorios de GitHub no lo hacen, así que parece un error de WSL.
- Sin probar: un equipo Linux real, una GPU real, la barra de título a la vista, los diálogos de abrir y guardar archivos, un lector de pantalla, y las herramientas que añaden una app al menú. De estas solo se repitió lo que hacen con el archivo.

## Sin hacer

- La plantilla de Linux todavía no está publicada: va con la próxima versión.
- `dryn inspect --json`.
- Firmar desde `dryn export`. Por ahora hace falta una herramienta externa, como `signtool`.
- El comando `dryn templates`.
- Plantillas `dev`, el nombre de la app en varios idiomas, y fuzzing con `cargo-fuzz`.
- El `.exe` no se ha probado en otro equipo ni con un antivirus. Sin firma, Windows puede avisar al descargarlo.
