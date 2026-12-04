# Trazo

Editor vectorial de escritorio escrito en Rust (eframe/egui con OpenGL + tiny-skia).
Dibuja rectángulos, elipses, líneas y rutas Bézier; organiza capas; guarda en un
formato JSON propio y exporta a SVG y PNG.

## Compilar y ejecutar

```sh
cargo run --release                     # documento vacío
cargo run --release -- ejemplos/demo.trazo.json
cargo test
```

En Linux hacen falta las bibliotecas de sistema habituales de una ventana X11 o
Wayland con OpenGL (Mesa, `libxkbcommon-x11`).

### Prueba de humo

```sh
xvfb-run -a -s "-screen 0 1280x800x24" cargo run -- --smoke <dir_salida> [archivo.trazo.json]
```

Abre la ventana real con el archivo dado (o con un documento de ejemplo construido
en código). Selecciona una forma, la duplica, deshace y rehace. Después escribe
`smoke.svg`, `smoke.png` y `screenshot.png` en `<dir_salida>` e imprime
`SMOKE OK svg=<bytes> png=<bytes> screenshot=<an>x<al>`. Si algo falla imprime
`SMOKE FAIL <motivo>` y sale con código 1. Tiene un límite de 20 s.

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
- **Propiedades** (derecha, abajo):
  - Con selección: X, Y, ancho y alto, relleno y trazo (color y grosor). Con varias
    formas, la geometría es la del rectángulo común y el estilo se aplica a todas.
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
| Supr o Retroceso | Eliminar |
| Ctrl+A | Seleccionar todo lo visible y desbloqueado |
| Flechas (Mayús) | Mover 1 (10) unidades |
| Esc | Deseleccionar o cancelar la ruta |
| Ctrl+0 | Ajustar la vista a la mesa de trabajo |

Los atajos no actúan mientras un campo de texto tiene el foco ni con un diálogo
abierto.

## Archivos

- **`.trazo.json`**: JSON con `schema_version` (actual: 1), `app` y `document`.
  - Los colores se guardan como `"#rrggbb"` o `"#rrggbbaa"`.
  - Al abrir se rechazan versiones más nuevas que la soportada y documentos
    inválidos (ids duplicados, grosores negativos, coordenadas no finitas), con un
    mensaje claro.
- **SVG**:
  - `viewBox="0 0 ancho alto"`, con el fondo como `<rect>`.
  - Exporta solo las formas visibles, en orden.
  - Cada forma lleva `id="shape-N"` y `data-name`.
- **PNG**: se rasteriza la mesa de trabajo a escala 1x o 2x, con el mismo
  renderizador que el lienzo.

### Limitación conocida

Abrir, guardar y exportar usan un diálogo propio con un campo de ruta, no el
selector de archivos del sistema. Así se evitan dependencias de GTK o del portal
XDG (ver `DECISIONES.md`, D5). Si falta la extensión, se añade `.trazo.json`,
`.svg` o `.png`.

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
  - `tests.rs`: pruebas de la interfaz sin ventana.
- `tests/`: pruebas de integración.
