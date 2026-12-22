<!-- source: docs/dscript-spec.md | hash: 86f930a98683c63c -->

# DScript: especificación (borrador 0.4)

Ruta sugerida en el repositorio: `docs/dscript-spec.md`.

> Estado: borrador. Todo puede cambiar.
> **[Decidido]** = decisión tomada.
> **[Abierto]** = pregunta pendiente.
>
> Cambios de la versión 0.4:
> - Se agrega el texto traducible y el módulo `i18n` (sección 14).
> - Se agrega el diagnóstico `W-i18n-hardcoded` y el bloque "Texto traducido".
> - Todos los ejemplos usan identificadores y textos en inglés.
>
> Cambios de la versión 0.3:
> - Se define el modelo de hilos y `shared` (sección 12).
> - Se aclara que `spawn` es una tarea cooperativa, no un hilo.
>
> Cambios de la versión 0.2:
> - Los bloques se abren con `:`.
> - Se agrega visibilidad real: privado por defecto, `pub` para exponer.

---

## 1. Filosofía

- Lee como texto simple. Escribe poco.
- La indentación define los bloques.
- Todo bloque se abre con `:` al final de la línea.
- No uses `;`. No uses `{}` para bloques.
- Usa palabras claras en lugar de símbolos raros.
- Los tipos se infieren. Escríbelos solo si ayudan.
- La interfaz es parte del lenguaje.
- No hay recolector de basura. La memoria se libera en puntos predecibles.
- Lo privado es privado. El compilador lo impone.
- Cada construcción tiene un bloque visual equivalente.

## 2. Reglas léxicas

- Indentación: 4 espacios. Las tabulaciones son un error.
- Fin de línea termina la instrucción.
- Una línea que termina en `:` abre un bloque.
- El bloque es el conjunto de líneas más indentadas que siguen.
- Un bloque corto puede ir en la misma línea: `if listo: salir()`.
- Para continuar una línea, termina con `,`, `+`, `and`, `or` o un paréntesis abierto.
- Comentario de línea: `# texto`.
- Comentario de documentación: `## texto`. Aparece en la ayuda del editor.
- Texto: `"hola"`. Interpolación: `"Hola {nombre}"`.
- Texto multilínea: `"""..."""`.
- Texto traducible: `t"..."` y `t("clave")` (ver sección 14).
- Nombres: `snake_case` para valores y funciones. `PascalCase` para tipos y componentes.
- Un guion bajo inicial (`_x`) **no** da privacidad. Solo silencia el aviso de "no usado".
- Las palabras clave están en inglés. Los mensajes del editor y del compilador usan el sistema
  de traducción de Dryn (ver `i18n-spec.md`).

**[Abierto]** Palabras clave en español como alias opcional.

### Reglas precisas **[Decidido]** (registro 0007)

1. La sangría es exactamente de 4 espacios por nivel. Un tabulador en el código es un error. Otro ancho es un error.
2. Una línea que termina en `:` (sin contar un comentario final) abre un bloque. La siguiente línea lógica está exactamente un nivel más adentro.
   Una línea que no abre un bloque no puede ir seguida de una más sangrada.
3. Los saltos de línea dentro de `()`, `[]` y `{}` nunca terminan una sentencia. Fuera de ellos, una línea que termina en `,`, `+`, `and`
   u `or` continúa en la siguiente. `-`, `*` y `/` no continúan una línea.
4. Las líneas en blanco y las que solo tienen un comentario nunca afectan a la estructura.
5. `{expr}` dentro de un texto puede contener textos anidados (hasta 64 niveles). Una llave literal se escribe `\{`.
6. El texto con comillas triples conserva su contenido, tabuladores y saltos de línea sin cambios.
7. Los identificadores siguen Unicode UAX #31 (más `_`) y se comparan tras normalizar a NFC.
8. CRLF equivale a LF. Un `\r` suelto es un error. Una marca de orden de bytes inicial se ignora.

## 3. Variables y constantes

```
let name = "Ann"          # does not change
var count = 0             # changes
const MAX = 100           # compile-time constant

count += 1
let age: Int = 30         # optional explicit type
```

- `let` es inmutable. Es la opción por defecto.
- `var` es mutable.
- `const` se evalúa al compilar.
- En `nombre: Tipo`, los `:` indican un tipo. No abren bloque.

## 4. Tipos básicos

| Tipo | Ejemplo | Nota |
|---|---|---|
| `Int` | `42` | 64 bits con signo |
| `Float` | `3.14` | 64 bits |
| `Bool` | `true`, `false` | |
| `Text` | `"hola"` | UTF-8 |
| `List[T]` | `[1, 2, 3]` | |
| `Map[K, V]` | `{"a": 1}` | Único uso de `{}` para datos |
| `T?` | `Text?` | Valor o `none` |
| `Bytes` | `b"..."` | Datos binarios |
| `Time`, `Duration` | `5.seconds` | |

- No hay `null` oculto. Solo existe `none` en tipos `T?`.
- No hay conversión implícita entre `Int` y `Float`.

## 5. Control de flujo

```
if age >= 18:
    show("adult")
elif age >= 13:
    show("teen")
else:
    show("child")

for item in items:
    show(item)

for i in 0..10:          # 0 to 9
    show(i)

while count < MAX:
    count += 1

match value:
    0:
        show("zero")
    1..9:
        show("few")
    _:
        show("many")
```

- `if let` abre un valor opcional:

```
if let p = path:
    show(p)
else:
    show("no path")
```

- `break` y `continue` funcionan como en Python.
- Cada rama de `match` termina en `:`.
- `match` debe cubrir todos los casos. El compilador lo verifica.

- `not x` niega un `Bool`. Une más débil que las comparaciones y más fuerte que `and`. **[Decidido]** (registro 0011)
- Un caso de `choice` con datos se compara con `nombre(a, b):`. **[Decidido]** (registro 0011)
- `items.len()` da el número de elementos de una lista, como `Int`. **[Decidido]** (registro 0012)
- Un `Map` da `V?` al leer `m[clave]`, y tiene `m[clave] = valor`, `m.remove(clave)`, `m.len()` y `for clave in m:` (claves en el orden en que se añadieron). Las claves son `Int`, `Text`, `Bool` o un `enum`; los valores no pueden ser opcionales. **[Decidido]** (registro 0015)
- Un `type` con exactamente un campo puede crearse sin nombrarlo: `FileError("missing")`. **[Decidido]** (registro 0013)
- `print(valor)` escribe una línea en la consola. **[Decidido]** (registro 0011)
- Escapes en textos: `\n`, `\t`, `\r`, `\"`, `\\`, `\{`, `\}`. **[Decidido]** (registro 0011)

## 6. Funciones

```
fn add(a: Int, b: Int) -> Int:
    return a + b

fn greet(name: Text, loud = false):
    ...

let r = add(1, 2)
greet("Ann", loud = true)
```

- Los parámetros llevan tipo. El retorno se infiere si es evidente.
- `->` indica el tipo de retorno.
- Los parámetros con valor por defecto son opcionales.
- Los argumentos con nombre usan `=`.
- Una función corta cabe en una línea: `fn doble(x: Int) -> Int: return x * 2`.
- Una función anónima usa `fn(...)`: `lista.map(fn(x): x * 2)`.

## 7. Tipos propios

### `type`: valor

```
type Point:
    pub x: Float
    pub y: Float

    pub fn distance(self) -> Float:
        return (x * x + y * y).sqrt()

let p = Point(x = 1.0, y = 2.0)
```

- `type` es un **valor**. Se comporta como un número.
- Asignar un `type` crea una copia lógica.
- La copia real ocurre solo al modificar (copy-on-write).
- No tiene identidad. Dos puntos iguales son iguales.

### `ref type`: objeto con identidad

```
ref type Connection:
    pub url: Text
    opened = false           # private

    pub fn open(mut self):
        opened = true

    drop:
        close()              # runs on release
```

- `ref type` es un **objeto** compartido por referencia.
- Tiene identidad. Dos referencias pueden apuntar al mismo objeto.
- `drop:` es el destructor. Es opcional.

### `enum` y `choice`

```
enum State:
    loading
    ready
    error

choice Result:           # enum with data
    ok(Text)
    failure(Int, Text)
```

### Reglas de `self`

- `self` es solo lectura.
- `mut self` permite modificar.
- Dentro del tipo, los campos se usan sin escribir `self.`.

## 8. Visibilidad: público y privado **[Decidido]**

DScript separa lo público de lo privado.
El compilador impone la separación. No es una convención.

### Niveles

| Nivel | Palabra | Quién lo ve |
|---|---|---|
| Privado | (ninguna) | Solo el código que lo declara |
| Paquete | `pub(pkg)` | Todo el paquete, nada fuera |
| Público | `pub` | Cualquier paquete |

- **Privado es el valor por defecto.**
- Para exponer algo, escribe `pub`.

### Qué significa "privado"

- En un archivo, un elemento privado se ve solo dentro de ese archivo.
- En un `type`, `ref type` o `component`, un miembro privado se ve solo dentro de ese tipo.
- Un archivo hermano **no** ve lo privado de otro archivo.

### Dónde aplica

- Funciones, métodos y funciones anónimas con nombre.
- Campos de `type` y `ref type`.
- `const`, `type`, `ref type`, `enum`, `choice` y `component`.
- `state` y `prop` de un componente.
- Funciones declaradas en `extern rust`.

### Ejemplo

```
# file: account.ds

pub type Balance:
    pub currency: Text
    amount: Int                # private: nobody outside Balance touches it

    pub fn show(self) -> Text:
        return "{format_amount(amount)} {currency}"

fn format_amount(n: Int) -> Text:  # private to the file
    return "{n / 100}.{n % 100}"

pub(pkg) fn audit(b: Balance):     # visible across the package
    ...
```

```
# file: other.ds

import account

let b = account.Balance(currency = "MXN")   # ERROR: missing private field `amount`
account.format_amount(5)                    # ERROR: `format_amount` is private
```

### Reglas del compilador

- Un acceso a algo privado es un **error de compilación**.
- El mensaje indica el elemento, su ubicación y cómo exponerlo.
- Un tipo con campos privados solo se construye mediante una función pública.
- Una función `pub` no puede exponer en su firma un tipo privado.
- `from x import y` solo importa nombres `pub`.
- Un módulo interno de la biblioteca estándar no es importable por el usuario.
- No hay reflexión que salte la visibilidad.
- Un componente solo expone como `prop` lo que declara `pub prop`.

### Qué garantiza y qué no garantiza

La visibilidad protege la **estructura del código**.
Evita usos accidentales y obliga a respetar las APIs.

También se verifica al cargar el bytecode:
- El verificador de la VM rechaza accesos a miembros privados entre módulos.
- Así un paquete ajeno no puede saltarse la regla con bytecode manipulado.

No es seguridad total:
- Alguien con acceso al payload puede leer o cambiar el bytecode de su propia copia.
- La privacidad no oculta secretos. No guardes claves dentro de la app.
- Esto sigue la sección 8 de `CLAUDE.md`: Dryn no promete datos seguros.

### Bloques

- Cada bloque de definición muestra un selector: privado, paquete o público.
- Un elemento privado se ve con un candado cerrado.
- Un bloque no puede usar un elemento privado de otro archivo. La ranura lo rechaza.

**[Abierto]** ¿Se necesita `protected` para herencia? DScript no tiene herencia en v1.
**[Abierto]** ¿`pub(pkg)` debe llamarse `pub(package)` o `internal`?

## 9. Memoria sin recolector de basura **[Decidido]**

DScript usa **liberación determinista por alcance y conteo de referencias**.
No existe un recolector que pause el programa.

### Reglas

1. Los valores simples (`Int`, `Float`, `Bool`) viven en la pila.
2. `Text`, `List`, `Map` y los `type` usan **copy-on-write**.
   - Copiar es barato.
   - Modificar copia solo si hay otro dueño.
3. Los `ref type` usan **conteo de referencias**.
   - Cuando el conteo llega a cero, se llama a `drop` y se libera.
   - La liberación ocurre en un punto exacto y visible.
4. Un valor local se libera al salir de su bloque.
5. No hay liberación manual. No existe `free`.

### Ciclos

Los ciclos con conteo de referencias causan fugas.
DScript los previene con herramientas del lenguaje:

```
ref type Node:
    pub children: List[Node]
    pub parent: weak Node?       # weak reference
```

- `weak T` no mantiene vivo el objeto.
- Leer un `weak` devuelve `T?`. Es `none` si el objeto murió.
- El compilador analiza el grafo de tipos.
- Si detecta un posible ciclo entre `ref type`, emite un **error** con la solución.
- Un ciclo real que el compilador no vio se reporta en modo depuración.

### Hilos

- Un `ref type` no cruza hilos.
- Para compartir entre hilos, usa `shared type`. Ver sección 12.
- El conteo es **no atómico** dentro de un hilo. Es rápido.
- El conteo es **atómico** solo en objetos `shared` y en datos que cruzan hilos.

- `dryn run` avisa de los objetos que nunca se liberaron (`W0001`). **[Decidido]** (registro 0014)

**[Abierto]** Reglas exactas del análisis de ciclos.

## 10. Errores

Los errores son valores. No hay excepciones ocultas.

```
fn read(path: Text) -> Text fails FileError:
    ...

# propagate the error
let content = try read("a.txt")

# handle the error
try:
    let c = read("a.txt")
    show(c)
catch e:
    show("failed: {e.message}")

# default value
let c = read("a.txt") or ""
```

- `fails Tipo` declara el error posible.
- `try expr` propaga el error al llamador.
- `try:` con `catch e:` maneja el error en el lugar.
- `expr or valor` da un valor por defecto.
- Un error no manejado se ve en la ventana de depuración.
- `fail FileError("no existe")` lanza un error.

## 11. Asincronía

```
async fn download(url: Text) -> Text fails NetError:
    let r = await http.get(url)
    return r.body

fn on_press():
    spawn:
        let t = await download("https://example.com")
        text = t
```

- `async fn` declara una función asíncrona.
- `await` espera sin bloquear la interfaz.
- `spawn:` lanza una **tarea cooperativa**. No crea un hilo.
- Una tarea corre en el hilo de la interfaz. Cede el control en cada `await`.
- `spawn llamada()` es la forma corta de una sola llamada.
- `spawn` devuelve un `Task[T]`. Puedes esperarlo con `await` o cancelarlo con `.cancel()`.
- Las tareas se cancelan si su componente se destruye.
- **[Decidido]** (registro 0021) Una tarea empieza cuando termina el evento que la lanzó. Recibe una copia de las variables que la rodean, y trata sus errores dentro.
- **[Decidido]** (registro 0021) `files.pick_open()`, `files.pick_save()`, `files.read_text(path)` y `files.write_text(path, text)` necesitan `await`. Las dos últimas fallan con `files.FileError`, que tiene un `message`.
- Para trabajo pesado de CPU, usa `offload` (sección 12).

## 12. Concurrencia: hilos y `shared` **[Decidido]**

### Principios

1. **El código de interfaz corre en un solo hilo.** Ahí viven `state`, `view` y los eventos.
2. **El trabajo pesado va a otros hilos con `offload`.**
3. **Los hilos no comparten memoria por defecto.** Se envían datos, no referencias.
4. **Compartir memoria es explícito.** Se hace con `shared type`.
5. **Las carreras de datos son imposibles.** El compilador las rechaza.
6. **El usuario básico casi nunca ve esto.** `await` y `spawn` bastan.

### Los tres niveles de concurrencia

| Necesidad | Herramienta | ¿Crea hilo? |
|---|---|---|
| Esperar red, archivos, temporizadores | `async` / `await` / `spawn` | No |
| Cálculo pesado sin congelar la interfaz | `offload` | Sí (de un grupo) |
| Estado compartido entre hilos | `shared type` | No aplica |

Un usuario básico usa solo la primera fila.
La mayoría de las apps no necesita más.

### `offload`: trabajo pesado en otro hilo

```
async fn filter_all(images: List[Bytes]):
    let result = await offload:
        var output = []
        for img in images:
            output.push(apply_filter(img))
        return output
    photos = result
```

- `await offload:` ejecuta el bloque en un hilo de un grupo.
- La interfaz sigue fluida mientras el bloque corre.
- Al terminar, la ejecución **vuelve sola al hilo de la interfaz**.
- No hay que marcar nada para volver. `fotos = resultado` es seguro.
- También existe la forma de función: `await offload(fn(): calcular(datos))`.
- El valor de `return` es el resultado de `await`.
- El bloque es **síncrono**. No puede usar `await`. **[Decidido para v1]**
- Si el bloque falla, `await` lanza `TaskError`. Se maneja con `try`.
- El tamaño del grupo depende de los núcleos. En móvil es más pequeño.
- Se puede cancelar: el bloque revisa `task.cancelled()` entre pasos.

### Qué entra y sale de un `offload`

Los datos **se envían**. No se comparten.

- Un valor `let` usado dentro del bloque se **captura por copia lógica**.
  - La copia es barata gracias a copy-on-write.
- Un `var` usado dentro del bloque es un **error**.
  - Copia el valor a un `let` antes del bloque.
- El valor de `return` se **mueve** de vuelta al hilo de la interfaz.
- Un `state` no puede usarse dentro del bloque. Es un **error**.
  - El mensaje dice: "devuelve el valor y asígnalo fuera del bloque".
- Un widget o un `view` no puede usarse dentro del bloque.

### Tipos enviables (`Sendable`)

Solo los valores **enviables** cruzan entre hilos.
El compilador lo calcula solo. El usuario no escribe nada.

**Son enviables:**
- `Int`, `Float`, `Bool`, `Text`, `Bytes`, `Time`, `Duration`.
- `List`, `Map` y `T?` cuyos elementos son enviables.
- Un `type`, `enum` o `choice` cuyos campos son enviables.
- Un `shared type`.
- Los extremos de un canal.
- Un `Task`.

**No son enviables:**
- Un `ref type`.
- Un `weak` de un `ref type`.
- Un `state`, un widget o un componente.
- Una función anónima que captura algo no enviable.
- Un recurso del sistema, salvo que se declare `shared`.

Si intentas enviar algo no enviable, el compilador da un error con la razón y la solución.

### Canales: enviar mensajes entre hilos y tareas

```
let (tx, rx) = channel[Int]()

spawn:
    for await n in rx:
        progress = n

let r = await offload:
    var out = []
    for i in 0..100:
        out.push(work(i))
        tx.send(i)
    return out
tx.close()
```

- `channel[T]()` devuelve un par `(tx, rx)`.
- `tx.send(v)` envía un valor. No bloquea. Mueve el valor.
- `await rx.recv()` recibe un valor. Devuelve `T?`. `none` si el canal se cerró.
- `for await v in rx:` recibe hasta que el canal se cierra.
- El canal se cierra con `tx.close()` o cuando se liberan todos los `tx`.
- `channel[T](capacidad)` crea un canal con límite. Si se llena, `send` falla con `Full`.
- `tx` se puede copiar para varios emisores. `rx` es único.

Este es el patrón recomendado para **mostrar progreso**.

### `shared type`: memoria compartida segura

Usa `shared type` cuando varios hilos deben leer y escribir el mismo objeto.

```
shared type Cache:
    data: Map[Text, Text] = {}

    pub fn read(self, key: Text) -> Text?:
        return data[key]

    pub fn store(mut self, key: Text, value: Text):
        data[key] = value

let cache = Cache()

let r = await offload:
    cache.store("a", "1")
    return cache.read("a")
```

- `shared type` es un `ref type` con **conteo atómico** y **candado automático**.
- El usuario no escribe candados. El lenguaje los pone.
- Un método con `self` toma un candado de **lectura**. Varios lectores a la vez.
- Un método con `mut self` toma un candado de **escritura**. Uno a la vez.
- El candado se toma al entrar al método y se suelta al salir.
- Un `shared type` es enviable. Se envía una referencia, no una copia.
- Los campos deben ser enviables.
- Un campo no puede devolver una referencia interna al exterior.

### Reglas de seguridad de `shared`

1. **Un método de `shared` no puede usar `await`.**
   - Mantener un candado durante una espera causa bloqueos.
   - El compilador lo prohíbe.
2. **Un método de `shared` no puede llamar a métodos de otro `shared type`.**
   - Esto evita los interbloqueos (deadlocks) por orden de candados.
   - Llamar a otros métodos del mismo objeto es válido.
3. **Un método de `shared` no puede recibir funciones anónimas.**
   - Una función ajena podría tomar otros candados.
4. **Los candados se liberan aunque haya un error.**
5. **La visibilidad se mantiene.** Los campos privados siguen privados.

Si necesitas algo más complejo, usa canales.

### La interfaz y los hilos

- Todo `state` se modifica **solo** desde el hilo de la interfaz.
- Una tarea `spawn` corre en ese hilo, así que puede modificar `state`.
- Un bloque `offload` no puede modificar `state`.
- Un evento (`on click:`) corre en el hilo de la interfaz.
- Un `shared type` no es reactivo. Para reflejarlo en la vista, copia el valor a un `state`.

### Garantías

- No hay carreras de datos. El compilador y el verificador de la VM lo comprueban.
- No hay interbloqueos por orden de candados en código sin llamadas anidadas entre `shared`.
- No hay pausas de recolección. Cada hilo libera su memoria por conteo.
- Un error en un hilo no tumba la app. Llega como `TaskError` a quien espera.

### Límites

- Un bucle infinito dentro de `offload` no se puede detener por la fuerza.
  - La cancelación es cooperativa.
- Los canales sin límite pueden crecer sin control. Usa capacidad si el emisor es rápido.
- Un `offload` muy corto cuesta más de lo que ahorra. Úsalo para trabajos de más de ~16 ms.

**[Abierto]** ¿Permitir `await` dentro de `offload` en una versión futura?
**[Abierto]** ¿Permitir llamadas anidadas entre `shared` con un orden declarado?
**[Abierto]** ¿Se necesita un tipo `atomic[Int]` simple para contadores?
**[Abierto]** Prioridad de tareas y hilos de fondo en móvil.

## 13. Componentes, estado e interfaz

### Componente

```
pub component Counter:
    state count = 0

    view:
        Column gap = 8:
            Text t("counter_label", n = count)
            Button t"Add":
                on click:
                    count += 1
```

- `component` agrupa estado, lógica y vista.
- `state` declara un valor reactivo. Es privado por defecto.
- Cambiar un `state` actualiza solo lo que lo usa.
- `view:` describe la interfaz.
- Un widget con hijos o eventos termina en `:`.
- Un widget sin hijos no lleva `:`. Ejemplo: `Text "hola"`.
- Las propiedades usan `nombre = valor`.
- `on evento:` define un manejador.
- Un componente se usa como un widget: `Counter`.

### Campos de texto **[Decidido]** (registro 0020)

```
TextField value = name label = "Name" placeholder = "Your name":
    on change new: name = new
```

- `value` es el texto que muestra. Cada edición ejecuta `on change` con el texto nuevo.
- `label` es su nombre para los lectores de pantalla. No se ve. Sin él, el compilador da el aviso `W0002`.
- `placeholder` es la pista que muestra mientras está vacío. No sustituye a `label`.
- `TextArea` es igual, con varias líneas. `fill = true` ocupa el espacio que queda.

### Propiedades y datos derivados

```
pub component Card:
    pub prop title: Text
    pub prop color = Color.blue

    let short = title.take(20)        # derived, private

    view:
        Box color = color:
            Text short
```

- `prop` recibe datos del padre. Debe ser `pub` para usarse desde fuera.
- `let` dentro de un componente es un valor derivado.
- `watch cuenta:` ejecuta un bloque cuando `cuenta` cambia.

### Eventos de un componente **[Decidido]** (registro 0019)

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

- `event` declara algo que el componente puede contar a quien lo usa. Debe ser `pub` para oírse desde fuera.
- `emit` lo envía. La respuesta corre justo ahí; después sigue el componente.
- Un evento que nadie escucha se ignora.
- Una vista no puede emitir. Emite desde un manejador o una función.
- **[Abierto]** Cómo lleva un valor un evento.

### Control en la vista

```
view:
    if loading:
        Spinner
    else:
        for note in notes:
            Text note.title
```

### Reglas precisas de la interfaz **[Decidido]** (registro 0022)

Lo que el ejemplo del bloc de notas y las secciones anteriores no dicen:

- Si `entry` no nombra un componente, la app es el único `pub component` del archivo. Dos son un error (`E0405`).
- `entry = "main"`, sin componente, sigue siendo válido para un programa de consola.
- La app no puede tener `prop` (`E0409`): nadie le daría un valor.
- Un componente no puede cambiar sus `prop`.
- Un componente conserva su estado mientras se muestre en el mismo sitio. En un `for`, el sitio es su posición: quitar el primer elemento mueve los estados. Una forma de dar una clave a cada uno está **[Abierto]**.
- Si `name` tiene varios idiomas, el título usa el `default` de `[i18n]`.
- `TextField value = text:` siempre muestra `value`. Cada edición ejecuta `on change new:`, y el texto solo se queda si la app lo guarda, como en el ejemplo del Bloc de notas de la especificación. `value` es obligatorio.
- `on change:` puede omitir el nombre del valor nuevo.
- En un `TextField`, los saltos de línea pegados se vuelven espacios, Tab selecciona todo el texto y Enter todavía no hace nada.
- En un `TextArea`, Enter empieza una línea. Tab pasa al siguiente widget en vez de escribir una tabulación, para que el teclado siempre pueda salir.
- `fill = true` ocupa el espacio que queda a lo largo del padre y todo el que hay a lo ancho. Existe en `TextArea` y en los widgets que contienen otros. Sin él ni `height`, un `TextArea` muestra cuatro filas.
- `Color("#2563EB")` es un color: `#` y seis dígitos, escritos en el programa (si no, `E0232`). Por ahora solo `Box` tiene `color` y `radius`. `Color.blue`, que usa la especificación, espera una lista de nombres y sus valores.
- `Box` coloca a sus hijos como una `Column`.
- `Stack` coloca a todos sus hijos con `align` (a lo ancho) y `justify` (de arriba abajo). El último queda encima, y un color oculta al puntero lo que hay detrás.
- `Scroll` solo se mueve arriba y abajo. Es tan alto como su contenido, hasta el espacio que tiene. Si está en su final, la rueda mueve el `Scroll` que lo rodea.
- Cada paso de la rueda mueve 60 píxeles lógicos.
- El cursor de texto no parpadea, así que una app en reposo no dibuja nada.
- Izquierda y Derecha siguen el orden del texto, no el visual, en texto bidireccional (`docs/render-spec.md` tiene el orden visual como propuesta).
- El texto de un botón nunca se parte dentro de una palabra: a su lado, un texto largo cede.
- Una vista tiene un solo widget arriba del todo (`E0404`).
- Una vista no puede cambiar el estado, ni siquiera a través de una función (`E0406`).
- Un componente no escribe `self`: usa sus estados y funciones por su nombre.
- Un error en ejecución cierra la app y muestra el error.

### Variantes por plataforma

```
view:
    Column:
        Text "Hello"

view on android, ios:
    Column:
        Text "Hello mobile"

view on windows, linux, macos:
    Row:
        Text "Hello desktop"
```

- `view:` sin `on` es la vista por defecto.
- `view on <plataformas>:` reemplaza la vista en esas plataformas.
- Hay hasta 5 variantes: `android`, `ios`, `windows`, `linux`, `macos`.
- Además existen los grupos `mobile` y `desktop`.
- La lógica no cambia. Solo cambia la vista.

## 14. Texto traducible **[Decidido]**

El diseño completo está en `i18n-spec.md`. Resumen del lado del lenguaje:

```
Text t("greeting", name = user.name)
Text t"Save"                                  # translatable literal
Text t.plural("notes_count", n = total)
Text t.select("invite", who = gender)         # select by value (proposal)
Text t("title", lang = "ar")                  # force a language
```

- `t("clave", ...)`: clave explícita. El compilador verifica que exista en el catálogo fuente.
- `t"Texto"`: literal traducible. La clave se deriva del texto, por ejemplo `save_3f2a`.
  `dryn i18n extract` lo agrega al archivo fuente.
- Un literal normal (`Text "Save"`) **no** se traduce.
  Si el proyecto tiene más de un idioma, el compilador emite el aviso
  `W-i18n-hardcoded` por cada texto visible sin traducir.
- Las claves dinámicas (`t(variable)`) se permiten, pero `extract` no las ve.
  `check` emite un aviso. **[Abierto]** sintaxis para declarar familias de claves.
- Los marcadores se verifican por tipo en compilación.
- `t.select` es una **[Propuesta]**.
- El módulo `i18n` ofrece `i18n.locale` (idioma activo, reactivo),
  `i18n.set_locale("es")`, `i18n.available` y formateadores de números,
  monedas, fechas, horas, tiempo relativo, listas y unidades.
- En bloques: un bloque "Texto traducido" con selector de clave y vista previa.
  El bloque de texto literal tiene un interruptor "traducible".

## 15. Módulos y paquetes

```
import ui
import files
import net.http as http
from my_app.utils import format_name
```

- Un archivo es un módulo.
- Una carpeta con `dryn.toml` es un paquete. **[Abierto]**
- `import` no ejecuta código con efectos secundarios.
- Solo se importan elementos `pub` (o `pub(pkg)` dentro del paquete).

## 16. Interoperabilidad con Rust

```
extern rust "my_extension":
    pub fn fast_hash(data: Bytes) -> Bytes
```

- `extern rust` declara funciones implementadas en una extensión Rust.
- La extensión es opcional y se compila como plugin.
- Rust solo puede llamar a elementos `pub` de DScript.
- Los tipos se convierten por reglas fijas.

Los detalles de la ABI, el SDK y la distribución están en `plugins-spec.md`.

## 17. Biblioteca estándar inicial

| Módulo | Contenido |
|---|---|
| `ui` | Widgets, colores, tema, animaciones |
| `files` | Leer, escribir, diálogos de archivo |
| `net.http` | Peticiones HTTP y HTTPS |
| `net.ws` | WebSocket |
| `json` | Leer y escribir JSON |
| `time` | Fechas, duraciones, temporizadores |
| `store` | Base de datos local simple |
| `os` | Plataforma, rutas, portapapeles, notificaciones |
| `math`, `text`, `list` | Utilidades |
| `media.image`, `media.audio`, `media.video`, `media.camera` | Multimedia (ver `services-spec.md`) |
| `perm`, `notify`, `sys`, `sensors`, `secure` | Servicios del sistema (ver `services-spec.md`) |
| `i18n` | Idiomas, traducción y formatos regionales (ver `i18n-spec.md`) |

No hay módulo de criptografía propio. Usa una extensión o un servicio externo.

## 18. Bloques ↔ DScript

Cada bloque corresponde a un nodo del AST.
Un programa en bloques y su DScript generan el mismo AST.

| DScript | Bloque |
|---|---|
| `let` / `var` | Bloque de variable |
| `if` / `elif` / `else` | Bloque en forma de C con ramas |
| `for` / `while` | Bloque de bucle |
| `fn` | Bloque de definición con selector de visibilidad |
| `Text "..."` | Bloque de widget con ranuras |
| `t("key")` / `t"..."` | Bloque "Texto traducido" con selector de clave y vista previa |
| `on click:` | Bloque de evento |
| `emit removed` | Bloque que envía un evento |
| `state` | Bloque de estado |
| `try:` / `catch e:` | Bloque de manejo de errores |

Reglas:

- El editor puede mostrar un archivo como código, bloques o ambos.
- El AST conserva comentarios y orden. Convertir no pierde nada.
- Un bloque no puede expresar algo que DScript no pueda.
- Un bloque inválido no se puede conectar. El tipo lo impide.
- Las ranuras de bloque muestran el tipo esperado.
- El `:` no aparece en los bloques. La forma del bloque lo reemplaza.
- El bloque de texto literal tiene un interruptor "traducible".

## 19. Compilación a bytecode

Etapas:

1. Lexer con tokens `INDENT` y `DEDENT`. Un `:` final marca la apertura.
2. Parser a AST.
3. Resolución de nombres.
4. Verificación de visibilidad.
5. Inferencia y verificación de tipos.
6. Análisis de ciclos de `ref type`.
7. Análisis de concurrencia: tipos enviables, capturas de `offload` y reglas de `shared`.
8. Verificación de traducciones: claves, marcadores y categorías de plural (`W-i18n-hardcoded`).
9. Generación de bytecode tipado.
10. Empaquetado en el payload (ver sección 6.1 de `CLAUDE.md`).

Reglas:

- El bytecode lleva versión.
- El bytecode conserva la visibilidad de cada miembro.
- El verificador de la VM revisa tipos y visibilidad al cargar.
- El bytecode es el mismo en todas las plataformas.
- Cada hilo tiene su **propio montón** (isolate) con conteo no atómico.
- Solo los objetos `shared` y los buffers enviados cruzan entre montones.
- Esos objetos usan conteo atómico. Un bit en su cabecera lo indica.
- El verificador de la VM comprueba que solo valores enviables crucen hilos.
- La VM es de registros. **[Decidido]** (registro 0011)
- El estado reactivo se compila como un grafo de dependencias.
- La vista se compila a un árbol de nodos con actualizaciones puntuales.

## 20. Ejemplo: bloc de notas

```
import ui
import files

pub component Notepad:
    state text = ""
    state path: Text? = none
    state problem = ""

    async fn open():                        # private
        if let p = await files.pick_open():
            try:
                text = await files.read_text(p)
                path = p
            catch e:
                problem = e.message

    async fn save():                        # private
        let target = path or await files.pick_save()
        if let d = target:
            try:
                await files.write_text(d, text)
                path = d
            catch e:
                problem = e.message

    view:
        Column:
            Row gap = 8:
                Button t"Open":
                    on click:
                        spawn open()
                Button t"Save":
                    on click:
                        spawn save()
                Text path or t"Untitled"
            if problem != "":
                Text problem
            TextArea value = text fill = true:
                on change v:
                    text = v
```

Notas del ejemplo:

- Solo `Notepad` es público. Las funciones y el estado son privados.
- `ruta or await files.pick_save()` da un valor por defecto asíncrono.
- `spawn` evita bloquear la interfaz.
- Una tarea trata sus errores con `try:` y `catch`: no tiene a quién dárselos.
- Los textos usan `t"..."`, así que la app es traducible.

## 21. Ejemplo: petición HTTP

```
pub component Weather:
    state data: Text? = none
    state loading = false

    async fn load():
        loading = true
        try:
            let r = await http.get("https://api.example.com/weather")
            data = r.body
        catch e:
            data = t("error_prefix", message = e.message)
        loading = false

    view:
        Column:
            Button t"Load":
                on click:
                    spawn load()
            if loading:
                Spinner
            else:
                Text data or t"No data"
```

## 22. Preguntas abiertas

- [ ] ¿Aliases de palabras clave en español?
- [ ] ¿Genéricos definidos por el usuario? Sintaxis y alcance.
- [ ] ¿Interfaces o rasgos (`trait`)? ¿Se necesitan en v1?
- [ ] Nombre final de `pub(pkg)`.
- [ ] Definición de paquete y `dryn.toml`.
- [ ] Ajustes del modelo de hilos: `await` en `offload`, `atomic`, prioridades.
- [ ] Reglas del análisis de ciclos.
- [x] VM de registros (registro 0011).
- [ ] Sintaxis final de `watch`, `prop` y animaciones.
- [ ] Formato de estilos y temas.
- [ ] Manejo de recursos (imágenes, fuentes) en el payload.
- [ ] Pruebas: sintaxis de `test` en DScript.
- [ ] Gestor de paquetes y paquetes de la comunidad.
- [ ] Sintaxis para familias de claves de traducción dinámicas.
