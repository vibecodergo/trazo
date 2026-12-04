# Trazo

Editor vectorial de escritorio escrito en Rust (eframe/egui con OpenGL + tiny-skia).
Dibuja rectángulos, elipses, líneas y rutas Bézier; organiza capas; guarda en un
formato JSON propio y exporta a SVG y PNG.

## Capturas

Capturas reales de la aplicación, generadas con `trazo --capturas` (ver más abajo).
El documento es una escena de ejemplo creada para ellas, no un trabajo real.

![Vista general](docs/capturas/01-vista-general.png)

Vista general: herramientas, capas, propiedades y barra de estado, con una forma seleccionada.

![Herramientas de formas](docs/capturas/02-herramientas-formas.png)

Rectángulo, elipse, línea y ruta Bézier recién creados con sus herramientas.

![Ruta Bézier en curso](docs/capturas/03-ruta-bezier-en-curso.png)

Ruta a medio dibujar: nodos, manejadores de los nodos suaves y vista previa del siguiente segmento.

![Marquesina](docs/capturas/04-seleccion-multiple-marquesina.png)

Selección múltiple arrastrando una marquesina en vacío.

![Tiradores de escalado](docs/capturas/05-tiradores-escalado.png)

Escalado de una forma arrastrando uno de los 8 tiradores.

![Panel de capas](docs/capturas/06-panel-capas.png)

Capas con una forma oculta (Sol), una bloqueada (Tejado) y otra renombrándose en línea.

![Panel de propiedades](docs/capturas/07-panel-propiedades.png)

Propiedades de la forma seleccionada con el selector de color de relleno abierto.

![Zoom](docs/capturas/08-zoom.png)

Zoom del 378 % con la rueda, anclado bajo el cursor.

![Exportar PNG](docs/capturas/09-dialogo-exportar-png.png)

Diálogo de exportación a PNG, con ruta y escala 1x o 2x.

![Cambios sin guardar](docs/capturas/10-dialogo-cambios-sin-guardar.png)

Confirmación al crear un documento nuevo con cambios sin guardar.

![Menú Archivo](docs/capturas/11-menu-archivo.png)

Menú Archivo, con sus atajos.

![Menú Editar](docs/capturas/12-menu-editar.png)

Menú Editar (Rehacer aparece desactivado porque no hay nada que rehacer).

## Compilar y ejecutar

```sh
cargo run --release                     # documento vacío
cargo run --release -- ejemplos/demo.trazo.json
cargo test
```

### Requisitos del sistema

- Rust estable con edición 2024 (1.85 o posterior).
- Una GPU o un driver con OpenGL 2.0+ / GLES 2.0+. Sin GPU sirve Mesa llvmpipe
  (renderizado por software).
- En Linux, además de las bibliotecas de X11 o Wayland:
  - `libxkbcommon-x11-0`: winit la carga en tiempo de ejecución y sin ella la
    ventana no arranca en X11;
  - `libegl1` y Mesa (`libgl1-mesa-dri`).

  En Debian/Ubuntu: `apt install libxkbcommon-x11-0 libegl1 libgl1-mesa-dri`.
- Para la prueba de humo sin pantalla: `xvfb`.

### Generar las capturas

```sh
xvfb-run -a -s "-screen 0 1280x800x24" cargo run --release -- --capturas docs/capturas
```

Abre la ventana real con la misma `TrazoApp` y el mismo `show_ui`, y la lleva a cada
estado inyectando eventos de ratón, teclado y rueda en `raw_input_hook`; en cada estado
pide una captura a egui y la guarda como PNG (`01-vista-general.png` ...
`12-menu-editar.png`). El documento y el nombre de archivo son ficticios, así que no
aparece ninguna ruta del sistema. Imprime `CAPTURAS OK <archivos>` o `CAPTURAS FAIL
<motivo>`, y termina el proceso directamente (ver «Problema conocido con Xvfb»).
Los clics reales de ratón se usan en el lienzo y en los menús; el renombrado en línea
de una capa se abre desde el código y se escribe con eventos de texto.

### Prueba de humo

```sh
xvfb-run -a -s "-screen 0 1280x800x24" cargo run -- --smoke <dir_salida> [archivo.trazo.json]
```

Abre la ventana real con el archivo dado (o con un documento de ejemplo construido
en código). Selecciona una forma, la duplica, deshace y rehace. Después escribe
`smoke.svg`, `smoke.png` y `screenshot.png` en `<dir_salida>` e imprime
`SMOKE OK svg=<bytes> png=<bytes> screenshot=<an>x<al>`. Si algo falla imprime
`SMOKE FAIL <motivo>` y sale con código 1. Tiene un límite de 20 s. La captura se
toma antes de exportar, y el proceso termina directamente tras imprimir el
resultado (ver «Problema conocido con Xvfb»).

## Uso

La ventana tiene cinco zonas:

- **Barra superior**: menús *Archivo* y *Editar*, y el nombre del archivo, con `*`
  si hay cambios sin guardar.
- **Herramientas** (izquierda): Seleccionar, Rectángulo, Elipse, Línea y Ruta.
- **Capas** (derecha, arriba): la forma de más arriba encabeza la lista.
  - El ojo muestra u oculta la forma; el candado la bloquea o desbloquea.
  - Clic selecciona, Mayús+clic añade a la selección y doble clic renombra (Enter
    confirma, Esc cancela).
  - Los botones de la cabecera llevan la selección al fondo, la bajan, la suben o
    la llevan al frente.
  - El campo «Buscar capa por nombre» filtra la lista por subcadena, sin distinguir
    mayúsculas; la ✕ de al lado (solo visible con texto) lo borra. Solo cambia lo que
    se ve en la lista: no modifica el documento, la selección ni el historial, y los
    botones de la cabecera siguen actuando sobre la selección aunque no se vea.
    Mientras se escribe en el campo los atajos de teclado no actúan.

    ![Búsqueda de capas](docs/capturas/17-busqueda-de-capas.png)
- **Propiedades** (derecha, abajo):
  - Con selección: X, Y, ancho y alto, relleno y trazo (color y grosor). Con varias
    formas, la geometría es la del rectángulo común y el estilo se aplica a todas.
  - **Opciones de trazo** (solo con trazo y grosor mayor que 0): **Patrón** (Continuo,
    Discontinuo, Punteado; con Raya y Hueco editables, en unidades de mundo), **Extremo**
    (Plano, Redondo, Cuadrado) y **Unión** (Inglete, Redonda, Bisel). Cada cambio es una
    entrada del historial, se aplica a toda la selección y lo heredan las formas nuevas.
    El grosor y el patrón no se escalan al escalar la forma. Se exportan al SVG
    (`stroke-dasharray`, `stroke-linecap`, `stroke-linejoin`) y al PNG.

    ![Opciones de trazo](docs/capturas/21-opciones-de-trazo.png)
  - Sin selección: tamaño de la mesa de trabajo y color de fondo.
- **Barra de estado**: mensajes (guardado, exportado, errores), número de formas
  seleccionadas, zoom y coordenadas del cursor en el mundo.

La **mesa de trabajo** (800 × 600 por defecto) es el área que se exporta.

### Lienzo

- **Rueda**: zoom centrado en el cursor.
- **Espacio + arrastrar** o **botón central**: desplazar la vista.
- **Rectángulo / Elipse**: arrastrar. Con Mayús queda un cuadrado o un círculo.
- **Línea**: arrastrar. Con Mayús se ajusta a múltiplos de 45°.
- **Ruta**:
  - Cada clic añade un nodo de esquina.
  - Clic y arrastre añade un nodo suave.
  - Clic en el primer nodo cierra la ruta.
  - Enter o doble clic la terminan abierta.
  - Esc cancela si hay menos de 2 nodos y, si no, la termina abierta.
- **Seleccionar**:
  - Clic selecciona; Mayús+clic añade o quita.
  - Arrastrar en vacío dibuja una marquesina; con Mayús suma a la selección.
  - Arrastrar una forma la mueve.
  - Los 8 tiradores escalan; con Mayús se conserva la proporción.

Tras crear una forma se vuelve a la herramienta Seleccionar con la forma nueva
seleccionada.

### Atajos

| Atajo | Acción |
|---|---|
| V, R, E, L, P | Seleccionar, Rectángulo, Elipse, Línea, Ruta |
| Ctrl+N / Ctrl+O | Nuevo / Abrir |
| Ctrl+S / Ctrl+Mayús+S | Guardar / Guardar como |
| Ctrl+E / Ctrl+Mayús+E | Exportar SVG / Exportar PNG |
| Ctrl+Z / Ctrl+Mayús+Z o Ctrl+Y | Deshacer / Rehacer |
| Ctrl+D | Duplicar (desplazado 10, 10) |
| Ctrl+C / Ctrl+X / Ctrl+V | Copiar / Cortar / Pegar formas (ver «Portapapeles») |
| Ctrl+Mayús+V | Pegar en el mismo sitio |
| Ctrl+K / Ctrl+Mayús+K | Mostrar reglas / Ajustar a las guías (menú Ver) |
| Ctrl+J / Ctrl+Mayús+J | Mostrar rejilla / Ajustar a la rejilla (menú Ver) |
| Ctrl+R / Ctrl+Mayús+R | Girar 90° a la derecha / a la izquierda |
| Mayús+H / Mayús+V | Voltear en horizontal / en vertical (la V sin Mayús sigue siendo Seleccionar) |
| Ctrl+G / Ctrl+Mayús+G | Agrupar / Desagrupar las formas seleccionadas |
| Supr o Retroceso | Eliminar |
| Ctrl+A | Seleccionar todo lo visible y desbloqueado |
| Flechas (Mayús) | Mover 1 (10) unidades |
| Esc | Deseleccionar o cancelar la ruta |
| Ctrl+0 | Ajustar la vista a la mesa de trabajo |

Los atajos no actúan mientras un campo de texto tiene el foco ni con un diálogo
abierto.

### Portapapeles

Copiar, Cortar y Pegar (menú Editar o Ctrl+C / Ctrl+X / Ctrl+V) trabajan con las
formas seleccionadas, que se guardan en un portapapeles interno de Trazo (en orden
de apilado, con grupos incluidos; no forma parte del documento ni del historial).
Pegar las coloca encima de todo, con ids nuevos y grupos nuevos, y las selecciona; si
ya hay una forma idéntica en ese sitio se desplazan 10, 10 (de nuevo en cada pegado
seguido). Cortar y Pegar son una entrada del historial; Copiar no. Con un campo de
texto enfocado o un diálogo abierto los atajos los usa el campo.

**Pegar en el mismo sitio** (Editar o Ctrl+Mayús+V) pega siempre con desplazamiento
cero, aunque ya haya una copia idéntica debajo; cada pegado es una entrada del
historial.

![Menú Editar con Pegar en el mismo sitio](docs/capturas/15-menu-editar-pegar-en-sitio.png)

**Limitación**: por defecto el SVG de la selección que Copiar envía al portapapeles
del sistema no sale de Trazo (solo se pega dentro de la aplicación). Compilando con
`cargo build --release --features portapapeles-sistema` queda en el portapapeles del
sistema como texto SVG; esa opción añade dependencias y hilos de fondo (ver D15).

### Alinear y distribuir

El menú **Objeto** alinea (izquierda, centro horizontal, derecha, arriba, centro
vertical, abajo) y distribuye (horizontal o verticalmente) la selección. Cada grupo
seleccionado cuenta como una unidad (formada por sus miembros seleccionados, visibles
y desbloqueados) y se mueve como bloque; cada forma suelta es otra. Las formas
ocultas o bloqueadas no cuentan ni se mueven, así que un grupo con un miembro
bloqueado, o elegido solo en parte desde Capas, puede quedar partido. Alinear necesita 2 o más
unidades y se hace respecto al rectángulo que las contiene; Distribuir necesita 3 o
más: ordena las unidades por su centro, deja fijas la primera y la última y reparte
las demás con huecos iguales; si no caben sin solaparse, reparte los centros de forma
uniforme entre el de la primera y el de la última. Las
entradas se desactivan cuando no aplican; cada operación es una entrada del historial.
No tienen atajos de teclado.

![Menú Objeto](docs/capturas/14-menu-objeto.png)

### Voltear

Objeto → «Voltear en horizontal» (Mayús+H) y «Voltear en vertical» (Mayús+V) espejan
la selección respecto al centro del rectángulo que contiene a todas las formas
visibles y desbloqueadas elegidas (se voltean como un bloque, no una a una). En las rutas se
espejan también las manijas de las curvas; rectángulos y elipses siguen siendo
rectángulos y elipses. Las formas ocultas y las bloqueadas no se tocan ni cuentan para el centro.
Voltear dos veces seguidas devuelve la forma original (salvo redondeo de coordenadas
muy grandes) y cada volteo es una entrada del historial; si no cambia nada (por
ejemplo, una sola forma simétrica en ese eje) no se crea entrada.

![Voltear en horizontal](docs/capturas/16-voltear-horizontal.png)

### Rejilla y ajuste

El menú **Ver** tiene «Mostrar rejilla» (Ctrl+J) y «Ajustar a la rejilla» (Ctrl+Mayús+J);
la entrada activa aparece resaltada. La rejilla (líneas cada 10 unidades) se dibuja
solo en pantalla, sobre la mesa de trabajo: no aparece en el PNG ni en el SVG, no
cambia el documento y se omite cuando las líneas quedarían a menos de 6 píxeles (zoom
muy alejado). Con el ajuste activado, al **crear** una forma (o un nodo de ruta) el
punto salta a la línea más cercana, al **mover** se ajusta el borde izquierdo, el
derecho o el centro (y lo mismo en vertical) del rectángulo de la selección, el que
menos tenga que corregirse, y al **escalar** se ajusta el punto del tirador. Solo
actúa a 6 píxeles de pantalla o menos de una línea. Mantener **Alt** durante el gesto
lo suspende. Son preferencias de la aplicación: no se guardan en el archivo ni cuentan
como cambios, y empiezan desactivadas en cada sesión. No hay (todavía) campo para
cambiar el tamaño de la rejilla ni guías.

![Menú Ver con rejilla y ajuste](docs/capturas/19-menu-ver-rejilla.png)

### Reglas y guías

«Mostrar reglas» (Ver, Ctrl+K) superpone una regla de 18 píxeles arriba y otra a la
izquierda del lienzo, con marcas en unidades de mundo cuyo paso se adapta al zoom (las
reglas tapan esa franja del lienzo, también los tiradores de la selección que queden debajo; al ocultarlas no queda ningún hueco). Arrastrar
desde la regla de arriba crea una **guía horizontal**; desde la de la izquierda, una
**guía vertical** (con cualquier herramienta; mientras se arrastra se ve su valor, y
con el ajuste a la rejilla activado cae en un múltiplo). Con la herramienta
**Seleccionar** se puede agarrar una guía (a 4 píxeles, con prioridad sobre la forma que
haya debajo, pero no sobre los tiradores de la selección) y moverla; soltarla sobre la
regla de su borde, o fuera del lienzo, la borra. Con otras herramientas las guías no se
mueven (así no estorban al dibujar). Cada creación, movimiento o borrado es una entrada
del historial y se guarda en el archivo (esquema 3). Las guías solo se ven en pantalla
(siguen visibles con las reglas ocultas): no aparecen en el PNG ni en el SVG. Con
«Ajustar a las guías» (Ctrl+Mayús+K) crear, mover y escalar imanta a las guías, igual
que a la rejilla (gana la corrección menor y Alt suspende el ajuste).

![Reglas y guías](docs/capturas/20-reglas-y-guias.png)

### Girar

Con una selección, un **tirador circular** aparece encima del borde superior de su
rectángulo: arrastrarlo gira la selección alrededor del centro de ese rectángulo; con
Mayús el ángulo avanza de 15° en 15°, y mientras se arrastra se muestra el ángulo. Todo
el arrastre es una entrada del historial. El menú Objeto tiene «Girar 90° a la derecha»
(Ctrl+R) y «Girar 90° a la izquierda» (Ctrl+Mayús+R). No actúa sobre formas ocultas ni
bloqueadas. Trazo no guarda un ángulo: se giran los puntos y las manijas de la forma.
Rectángulos y elipses siguen siéndolo con giros de 90°, 180° y 270°; con cualquier
otro ángulo se convierten en rutas (un rectángulo girado 30° deja de editarse como
rectángulo, pero se dibuja, se selecciona y se exporta igual).

![Girar con el tirador](docs/capturas/18-giro-con-tirador.png)

### Grupos

Con dos o más formas seleccionadas, Ctrl+G (o Editar → Agrupar) las reúne en un
grupo; Ctrl+Mayús+G (Editar → Desagrupar) lo deshace. Un clic o una marquesina en
el lienzo sobre un miembro selecciona el grupo entero, y mover o escalar actúa
sobre todos (las formas bloqueadas u ocultas del grupo no se tocan). Agrupar no
cambia el orden de apilado. Desde el panel Capas se sigue pudiendo elegir un
miembro suelto (para cambiar su estilo o nombre); una barra de color a la
izquierda de la fila indica que pertenece a un grupo. Un grupo es de un solo
nivel (no se anida) y si se queda con una sola forma se disuelve. Duplicar un
grupo crea otro grupo nuevo con las copias.

![Grupo seleccionado](docs/capturas/13-grupo-seleccionado.png)

### Deshacer y cambios sin guardar

Cada gesto es una entrada del historial (hasta 200): un arrastre en el lienzo o en
un campo numérico, un cambio de color, o la edición de un campo de Propiedades
(pasar a otro campo con Tab confirma el anterior). Nuevo, Abrir y cerrar la
ventana con cambios sin guardar piden confirmación («Descartar cambios» o
«Cancelar»).

## Archivos

- **`.trazo.json`**: JSON con `schema_version` (actual: 4), `app` y `document`.
  - La versión 2 añade los grupos: cada forma de un grupo lleva `"group": <id>`
    (el campo no aparece en las formas sueltas). Los archivos de la versión 1
    siguen abriéndose (se migran al abrirlos y se guardan como versión 4); una versión antigua
    de Trazo no abre los archivos v2.
  - La versión 3 añade las guías: `"guides": [{"axis": "horizontal"|"vertical", "pos": n}]`
    (el campo no aparece si no hay guías). Los archivos v1 y v2 siguen abriéndose y las
    guías no finitas se descartan al abrir. Una versión antigua de Trazo no abre los v3.
  - La versión 4 añade a `style` las opciones de trazo: `"cap": "round"|"square"`,
    `"join": "round"|"bevel"` y `"dash": [raya, hueco]`; cada campo solo aparece si no
    vale su valor por defecto (plano, inglete, continuo), así que un archivo sin
    opciones de trazo se ve igual que antes. Los archivos v1 a v3 siguen abriéndose sin
    cambios visuales; una versión antigua de Trazo no abre los v4.
  - Los colores se guardan como `"#rrggbb"` o `"#rrggbbaa"`.
  - Al abrir se rechazan versiones más nuevas que la soportada y documentos
    inválidos (ids duplicados, grosores negativos, coordenadas no finitas), con un
    mensaje claro.
- **SVG**:
  - `viewBox="0 0 ancho alto"`, con el fondo como `<rect>`.
  - Exporta solo las formas visibles, en orden.
  - Las opciones de trazo se escriben solo si no son las de por defecto
    (`stroke-dasharray="raya hueco"`, `stroke-linecap`, `stroke-linejoin`).
  - Cada forma lleva `id="shape-N"` y `data-name`; las de un grupo añaden
    `data-group="<id>"` (sin envolverlas en `<g>`, para no alterar el orden).
- **PNG**: se rasteriza la mesa de trabajo a escala 1x o 2x, con el mismo
  renderizador que el lienzo.

Abrir, guardar y exportar usan un diálogo propio con un campo de ruta (ver «No
implementado»). Si falta la extensión, se añade `.trazo.json`, `.svg` o `.png`.

## No implementado

Estas funciones no existen en esta versión:

- **Editar los nodos de una ruta ya creada**: una ruta se puede mover, escalar y
  cambiar de estilo, pero sus nodos y puntos de control no se pueden mover, añadir
  ni borrar después de terminarla.
- **Texto**.
- **Degradados, patrones, opacidad por forma y efectos** (sombras, desenfoque). El
  relleno y el trazo son colores sólidos; el canal alfa del color sí se respeta.
- **Alineación del trazo** (dentro/fuera del contorno): el trazo siempre va centrado
  sobre el contorno (`DECISIONES.md`, D24). Patrón, extremos y uniones sí existen.
- **Operaciones booleanas** entre formas.
- **Importar SVG** u otros formatos; solo se abre `.trazo.json`.
- **Selector de archivos nativo**: abrir, guardar y exportar usan un diálogo propio
  con un campo de ruta, para no depender de GTK ni del portal XDG (`DECISIONES.md`,
  D5).
- **Varios documentos o mesas de trabajo** a la vez.
- **Archivos recientes y guardado automático**.
- **Preferencias, tema claro e idiomas** distintos del español.

## Fuera de alcance

No forman parte del proyecto y no están previstos: colaboración en tiempo real,
componentes o símbolos, auto-layout, plugins, texto avanzado (tipografía, párrafos,
texto en ruta) y almacenamiento o sincronización en la nube. Trazo no usa la red.

## Rendimiento medido

Medido en un contenedor Linux con 4 núcleos, sin GPU (Mesa llvmpipe bajo Xvfb),
compilación `--release`. Los tiempos son de CPU en ese equipo; con otro hardware
cambian.

| Medida | 100 formas | 1000 formas | 5000 formas |
|---|---|---|---|
| Rasterizado completo del lienzo, 1280×800, todo a la vista | 6,4 ms | 59,6 ms | 297 ms |
| Rasterizado completo, 1600×1000 | 8,1 ms | 73,4 ms | 381 ms |
| Frame de interfaz con el ratón en movimiento (sin re-rasterizar) | — | 0,24 ms | — |
| Frame durante el zoom con la rueda (textura anterior escalada) | — | 0,27 ms | — |
| Frame al mover la forma de arriba | — | 2,7 ms | 2,8 ms |
| Frame al mover la forma del fondo | — | 6,5 ms | 6,7 ms |
| Memoria extra del historial lleno (200 instantáneas) | +0 MB | +17 MB | +134 MB |

Otras cifras: binario release de 9,09 MB; RSS máximo de 130 MB en la prueba de humo
(casi todo es Mesa llvmpipe); 0 % de CPU en reposo (eframe solo repinta con
entrada); ningún hilo propio (los hilos extra son del driver de Mesa).

Cómo se consigue:

- El lienzo se rasteriza con tiny-skia solo cuando cambian el documento, la
  cámara o el tamaño; si no, se reutiliza la textura.
- Se descartan las formas cuyo rectángulo (con el trazo) no toca la vista. Ayuda
  con zoom alto; con todo el documento a la vista no reduce el trabajo.
- Durante el paneo y el zoom con la rueda se dibuja la textura anterior
  desplazada y escalada; el lienzo se re-rasteriza al soltar o 120 ms después del
  último paso de la rueda.
- Al mover o escalar, las formas que quedan por debajo y por encima de la
  selección se rasterizan una vez al empezar el gesto; en cada frame solo se
  dibuja la selección y se compone.
- La lista de capas solo maqueta las filas visibles.

**Límite práctico**: hasta unas 1000 formas la interacción es fluida. Los
re-rasterizados completos (al soltar un paneo o zoom, al cambiar un color, al
deshacer) cuestan unos 60 ms con 1000 formas y 300 ms con 5000, a la vista y en
este equipo sin GPU.

### Problema conocido con Xvfb

Bajo Xvfb, winit 0.30 puede entrar en pánico al cerrar
(`window.rs: inner_position_physical`, `unwrap` sobre un error `BadWindow`).
Lo provoca egui-winit, que consulta la posición de la ventana en cada frame; el
código de Trazo no la pide. Por eso el modo de humo termina el proceso
directamente tras escribir sus resultados, en lugar de cerrar la ventana.

## Estructura

- `src/geom.rs`, `model.rs`, `view.rs`: geometría, modelo del documento y cámara.
- `src/hit.rs`, `ops.rs`: hit-testing y operaciones puras sobre el documento.
- `src/history.rs`, `io.rs`: deshacer/rehacer por instantáneas y formato de archivo.
- `src/render.rs`, `export_svg.rs`, `export_png.rs`: rasterizado y exportación.
- `src/app/`: interfaz egui.
  - `canvas.rs`: lienzo.
  - `panels.rs`: capas y propiedades.
  - `dialogs.rs`: diálogos.
  - `icons.rs`: iconos dibujados con el `Painter`.
  - `theme.rs`: tema.
  - `smoke.rs`: modo de humo.
  - `capturas.rs`: modo de capturas (`--capturas`).
  - `tests.rs`: pruebas de la interfaz sin ventana.
- `tests/`: pruebas de integración.

## Seguir desarrollando

Para continuar el desarrollo con un asistente de IA (prompt inicial, mapa de la
arquitectura, reglas, hoja de ruta): [CONTINUAR_CON_IA.md](CONTINUAR_CON_IA.md).

## Licencia

MIT, ver [LICENSE](LICENSE).
