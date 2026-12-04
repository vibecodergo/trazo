# Continuar el desarrollo de Trazo con una IA

Este documento es autocontenido: se puede pegar o entregar entero a cualquier
asistente de IA (Claude, ChatGPT, Copilot...) para seguir desarrollando Trazo sin más
contexto. Lo que afirma se ha comprobado contra el código del repositorio; si algo no
coincide, manda el código.

## 1. Prompt inicial (copiar y pegar)

```text
Vas a continuar el desarrollo de "Trazo", un editor vectorial de escritorio escrito
en Rust (eframe/egui 0.38 + tiny-skia 0.12), con la interfaz en español. El repositorio
es https://github.com/vibecodergo/trazo (licencia MIT).

Antes de escribir código, lee en este orden: CONTINUAR_CON_IA.md (este archivo),
README.md, DECISIONES.md, INFORME.md, PLAN.md y la estructura de src/ (src/lib.rs,
src/model.rs, src/ops.rs, src/app/mod.rs). Luego ejecuta `cargo test` para comprobar
que todo está en verde antes de tocar nada.

Reglas innegociables (detalladas en la sección 4 de CONTINUAR_CON_IA.md):
1. Un solo rasterizador (tiny-skia) para el lienzo y para el PNG exportado.
2. Toda modificación del documento pasa por `TrazoApp::edit()`; cada gesto del usuario
   es una única entrada del historial.
3. Si cambias el formato de archivo, sube `io::SCHEMA_VERSION` y escribe la migración.
4. Sin `request_repaint` continuo, sin hilos ni procesos de fondo.
5. Las formas bloqueadas no reciben cambios geométricos.
6. Regla de relleno non-zero en hit-test, render y SVG.
7. Los modos `--smoke` y `--capturas` terminan con `std::process::exit`.
8. No copies la interfaz, los iconos ni los nombres de Figma ni de otros productos.
9. Identidad visual: tema oscuro, acento matcha #8fb573, sin gradientes ni animaciones,
   iconos dibujados en código.
10. Cada dependencia nueva se justifica en DECISIONES.md.

Forma de trabajar: fases pequeñas; cada fase compila y pasa `cargo test` y
`cargo clippy --all-targets`; escribe la prueba antes de dar algo por hecho; actualiza
README.md (sección «No implementado»), DECISIONES.md e INFORME.md; nunca añadas
botones o menús que no hagan nada; ejecuta `cargo fmt` solo sobre src/ (con tests/ ha
dado problemas). Empieza por el primer punto de la hoja de ruta (sección 7) salvo que
yo te pida otra cosa. Responde en español.
```

## 2. Qué es Trazo y estado actual

Editor vectorial de escritorio (Linux probado; eframe permite otras plataformas, sin
verificar). Dibuja rectángulos, elipses, líneas y rutas Bézier; capas (orden z,
ocultar, bloquear, renombrar); propiedades (posición, tamaño, relleno, trazo);
deshacer/rehacer; guardar y abrir `.trazo.json`; exportar SVG y PNG (1x o 2x).
Estado: las fases 0 a 8 del `PLAN.md` están hechas, con revisión del supervisor
(`docs/revision-supervisor.md`) y binario de entrega en `dist/`.

Lo que NO hace (ver «No implementado» en el README): editar nodos de una ruta ya
creada, rotación, portapapeles (solo Ctrl+D duplica), texto, degradados,
opacidad por forma, efectos, discontinuos y extremos de trazo, guías, rejilla, ajuste,
alinear y distribuir, booleanas, importar SVG, selector de archivos nativo (hay un
diálogo propio con campo de ruta, D5), varios documentos, archivos recientes,
autoguardado, preferencias y tema claro. Fuera de alcance: colaboración, componentes,
auto-layout, plugins, texto avanzado y nube.

## 3. Mapa de la arquitectura

Todo lo comprobable vive en la biblioteca (`src/lib.rs` declara `export_png`,
`export_svg`, `geom`, `history`, `hit`, `io`, `model`, `ops`, `render`, `view` y `app`);
`src/main.rs` solo arranca. Las coordenadas son «de mundo» (`f32`); la mesa de trabajo
es (0,0)-(width,height).

### Núcleo (`src/*.rs`)

- **`geom.rs`**: geometría mínima propia. `Vec2 { x, y }`, `Rect { min, max }`
  (`from_points`, `from_xywh`, `normalized`, `union`, `intersects`, `expand`, `translate`,
  `corners`...). Funciones: `dist_point_segment`, `dist_point_polyline`,
  `cubic_point`, `flatten_cubic(p0, c1, c2, p3, tolerance) -> Vec<Vec2>`,
  `cubic_bbox`, `ellipse_cubics(&Rect) -> [[Vec2; 4]; 4]` (constante `KAPPA`),
  `point_in_polygon_nonzero(p, &[Vec2]) -> bool`.
- **`model.rs`**: `Color { r, g, b, a }` (serializa como `"#rrggbb[aa]"`), `Style { fill:
  Option<Color>, stroke: Option<Color>, stroke_width: f32 }`, `PathNode { p, c_in:
  Option<Vec2>, c_out: Option<Vec2> }`, `ShapeKind::{Rect{rect}, Ellipse{rect}, Line{a,b},
  Path{nodes, closed}}` (etiquetado con `"type"`), `Shape { id: u64, name, kind, style,
  visible, locked, group: Option<u64> }` (`group`: mismo valor = mismo grupo, un nivel, id de
  `alloc_id`; `None` no se serializa), `Document { shapes, next_id, width, height, background }`.
  `shapes[0]` es el fondo y el último el frente. Funciones clave:
  `path_segments(&[PathNode], closed) -> Vec<[Vec2; 4]>`, `ShapeKind::map_points`,
  `bounds`, `outline_cubics`, `Document::add(kind, style) -> u64`, `alloc_id`, `get`,
  `get_mut`, `index_of`, `artboard`.
- **`hit.rs`**: `shape_hit(&Shape, pt, tolerance) -> bool`, `hit_test(&Document,
  world_pt, tolerance_world) -> Option<u64>` (ignora ocultas y bloqueadas),
  `marquee_select(&Document, Rect) -> Vec<u64>`, `enum Handle` (8 tiradores,
  `Handle::ALL`), `handle_positions(&Rect)`, `hit_handle(&Rect, pt, tol) ->
  Option<Handle>`, `outline_polyline(&ShapeKind, tol)`.
- **`ops.rs`**: operaciones puras sobre `Document`: `translate(doc, ids, delta)`,
  `scale_to_bounds(doc, ids, old_bounds, new_bounds)`, `resize_with_handle(old_bounds,
  handle, world_pt, keep_ratio) -> Rect`, `delete`, `duplicate(doc, ids, offset) ->
  Vec<u64>`, `bring_forward`, `send_backward`, `bring_to_front`, `send_to_back`,
  `set_visible`, `set_locked`, `rename`, `set_position`, `set_size`,
  `selection_bounds(doc, ids) -> Option<Rect>`.
- **`history.rs`**: `History` por instantáneas completas del `Document`
  (`DEFAULT_LIMIT = 200`). `record(&before)` guarda el estado **anterior** a la
  mutación; `undo(&mut doc) -> bool`, `redo(&mut doc) -> bool`, `can_undo`, `can_redo`,
  `clear`.
- **`io.rs`**: `const SCHEMA_VERSION: u32 = 2`, `FileFormat { schema_version, app,
  document }`, `to_json(&Document) -> String`, `from_json(&str) -> Result<Document,
  IoError>` (rechaza versión ausente, 0, no entera o mayor que la soportada; migra desde la 1
  con `migrate`),
  `validate_and_repair(&mut Document)`, `save(path, &doc)`, `load(path)`. `MAX_ID = 2^53`.
- **`render.rs`**: el rasterizador único. `shape_path(&ShapeKind) ->
  Option<tiny_skia::Path>`, `draw_shape(&mut Pixmap, &Shape, Transform)`,
  `render_document(doc, camera, w_px, h_px, draw_background) -> Pixmap`,
  `render_layers(..., range)` y `draw_layers(&mut pixmap, doc, camera, range)` (para la
  caché de capas), `shape_may_be_visible` (descarte por vista), `render_artboard(doc,
  scale) -> Pixmap`, `artboard_size_px`, `MAX_DIM = 16384`.
- **`export_png.rs`**: `png_bytes(&Document, scale) -> Result<Vec<u8>, String>`,
  `export_png(doc, path, scale)`; usa `render_artboard`.
- **`export_svg.rs`**: SVG escrito a mano. `to_svg(&Document) -> String`,
  `save_svg`, `path_data(&ShapeKind)`, `escape_xml`, `fmt_num`.
- **`view.rs`**: `Camera { offset: Vec2, zoom: f32 }` (`MIN_ZOOM` 0,05, `MAX_ZOOM` 64):
  `world_to_screen`, `screen_to_world`, `pan`, `zoom_at(screen_point, factor)`,
  `fit(&Rect, view_size, margin)`.
- **`main.rs`**: argumentos `[archivo]`, `--smoke <dir> [archivo]`, `--capturas <dir>`.

### Interfaz (`src/app/*.rs`)

- **`mod.rs`**: `enum Tool { Select, Rect, Ellipse, Line, Pen }`, `enum Action`
  (menús y atajos comparten camino: `run_action(Action)`), `struct TrazoApp { doc, history,
  selection: Vec<u64>, tool, camera, file_path, new_style, doc_gen, ... }`.
  Clave: `TrazoApp::new(doc, file_path)`, `edit(&mut self) -> &mut Document`,
  `commit_pending()`, `undo()`, `redo()`, `replace_document`, `open_path`, `save_to`,
  `export_svg_to`, `export_png_to(path, scale)`, `can_edit_selection()`, `show_ui(&mut
  Ui)` (cuerpo de `eframe::App::ui`, ejecutable sin ventana en pruebas),
  `demo_document()`.
- **`canvas.rs`**: lienzo. `show(app, ui)`, `finish_pen(app, closed)`, `pen_escape(app)`;
  `CanvasState` con el enum privado `Gesture { None, Pan, Create, Move, Resize,
  Marquee }`, el estado de la ruta en curso (`PenState`) y la textura/caché de render.
- **`panels.rs`**: `side_panel(app, ui)` con Capas y Propiedades; `LayersState`.
- **`dialogs.rs`**: diálogo propio de ruta (`Dialog`, `DialogKind`, `DialogResult`,
  `AfterDiscard`, `show(ctx, &mut Dialog)`, `with_extension`).
- **`icons.rs`**: `enum Icon`, `paint_icon(painter, rect, icon, color)`, `icon_button`,
  `toggle_icon`: iconos dibujados con el `Painter`, sin imágenes.
- **`theme.rs`**: constantes de color (`ACCENT` = #8fb573, `PANEL_BG`, `CANVAS_BG`...),
  `apply(&Context)`, `to_color32`, `from_color32`.
- **`smoke.rs`**: `Smoke::new(out_dir)`, `step(...)`; prueba de humo.
- **`capturas.rs`**: `Capturas::new(out_dir)`, `step(...)`, `document()`; genera
  `docs/capturas/*.png` inyectando eventos reales.
- **`tests.rs`**: pruebas de la interfaz sin ventana con `egui::Context::run_ui`.

Pruebas de integración en `tests/` (`camera`, `export`, `geometry`, `hit_testing`,
`serialization`, `smoke`, `transforms`, `undo_redo`, con `common/` y `fixtures/`).

## 4. Invariantes y reglas que no se deben romper

1. **Un solo rasterizador.** El lienzo y el PNG usan `render.rs` (tiny-skia). No añadas
   un segundo camino de dibujo para las formas del documento (egui solo pinta la
   textura resultante y las superposiciones de selección). Lo que se ve es lo que se
   exporta.
2. **Toda edición pasa por `TrazoApp::edit()`.** Devuelve `&mut Document`, guarda el
   estado previo la primera vez en el gesto, incrementa `doc_gen` (que invalida la
   caché de render) y `commit_pending` lo vuelca a `History` al soltar el puntero y sin
   foco de teclado, solo si el documento cambió. **Cada gesto es una sola entrada**
   (un arrastre, un cambio de color, un campo numérico). Nunca modifiques `app.doc`
   directamente ni llames a `history.record` por tu cuenta para una edición.
3. **`schema_version`.** Hoy es 2 (`io::SCHEMA_VERSION`; la 2 añadió `Shape.group`, migración desde la 1 en `io::migrate`). Si cambias lo que se
   guarda de forma incompatible (campo obligatorio nuevo, semántica distinta):
   sube la constante, añade en `from_json` un paso de migración de cada versión
   anterior a la actual (los campos opcionales nuevos con `#[serde(default)]` pueden no
   necesitar subirla, pero si cambian el significado sí), conserva la negativa a abrir
   versiones mayores, deja un fixture de la versión antigua en `tests/fixtures/` y una
   prueba de que se abre y migra. Documéntalo en DECISIONES.md y en el README
   («Archivos»).
4. **Sin repintado continuo, sin hilos ni procesos de fondo.** eframe repinta solo con
   entrada. Se permite `request_repaint_after` puntual (ya se usa para el paneo y el
   zoom con la rueda, D12.2), nunca un bucle de `request_repaint`. No hay
   `std::thread` ni procesos hijo.
5. **Formas bloqueadas.** No reciben cambios geométricos (`translate`,
   `scale_to_bounds`, `set_position`, `set_size` las saltan); no son seleccionables
   en el lienzo, pero sí desde Capas (para renombrar, desbloquear, cambiar estilo).
   Cualquier operación geométrica nueva (rotar, alinear, editar nodos...) debe
   respetarlo y tener una prueba que lo demuestre.
6. **Regla non-zero.** Hit-test, render (`FillRule::Winding`) y SVG usan la misma regla.
   Las rutas abiertas con relleno se rellenan con cierre implícito; las líneas nunca se
   rellenan (D10).
7. **`--smoke` y `--capturas` terminan con `std::process::exit`** tras imprimir
   `SMOKE OK ...` / `CAPTURAS OK ...` (o `FAIL` con código 1), porque cerrar la
   ventana bajo Xvfb provoca un pánico de winit (ver «Problemas conocidos»). No lo
   cambies a un cierre normal.
8. **No copiar de otros productos.** Ni la UI, ni los iconos, ni los nombres (en
   particular Figma). Diseño y nomenclatura propios, en español.
9. **Identidad visual.** Tema oscuro; acento matcha `#8fb573` (`theme::ACCENT`); sin
   gradientes ni animaciones; iconos dibujados en código (`icons.rs`), nunca imágenes
   incrustadas.
10. **Dependencias.** Hoy: `eframe` 0.38, `serde`, `serde_json`, `tiny-skia` 0.12.
    Cada dependencia nueva exige una entrada razonada en DECISIONES.md (qué problema
    resuelve, por qué no se hace a mano, qué arrastra). Por defecto, no añadas.
11. **Otras reglas de DECISIONES.md** que conviene recordar: nada de rutas del sistema
    en capturas, README ni mensajes visibles; los números se exportan a SVG con 3
    decimales; el grosor de trazo no se escala al escalar; el relleno/trazo de
    Propiedades pasa a ser el estilo de las formas nuevas; los atajos se ignoran con
    un campo de texto enfocado o un diálogo abierto.
12. **Nunca botones o menús falsos**: si una función no existe, no hay control para ella.

## 5. Compilar, probar y ejecutar

```sh
cargo build --release
cargo run --release -- ejemplos/demo.trazo.json
cargo test
cargo clippy --all-targets          # debe salir sin avisos
rustfmt --edition 2024 src/lib.rs src/main.rs   # formatea solo src/ (sigue los mod)
```

- `cargo fmt` solo sobre `src/`. Si tras formatear `tests/` aparece modificado,
  revierte con `git checkout tests/`.
- Prueba de humo (abre la ventana real bajo Xvfb, selecciona, duplica, deshace, rehace,
  exporta SVG y PNG, hace una captura): 
  `xvfb-run -a -s "-screen 0 1280x800x24" cargo run --release -- --smoke <dir_temporal_fuera_del_repo>`
  Debe imprimir `SMOKE OK svg=... png=... screenshot=1280x800`.
- Regenerar las capturas del README:
  `xvfb-run -a -s "-screen 0 1280x800x24" cargo run --release -- --capturas docs/capturas`
  Debe imprimir `CAPTURAS OK ...`. Si añades una función visible, añade un paso en
  `src/app/capturas.rs`.
- Requisitos del sistema: Rust estable con edición 2024 (1.85 o posterior); GPU o Mesa
  llvmpipe con OpenGL 2.0+/GLES 2.0+; en Linux `libxkbcommon-x11-0`, `libegl1` y
  `libgl1-mesa-dri`; `xvfb` para humo y capturas (Debian/Ubuntu: `apt install
  libxkbcommon-x11-0 libegl1 libgl1-mesa-dri xvfb`).
- Binario de entrega reproducible sin rutas de la máquina:
  `RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$HOME/.cargo=~/.cargo --remap-path-prefix=$PWD=." cargo build --release`,
  copiarlo a `dist/trazo-linux-x86_64` y regenerar `dist/SHA256SUMS` con `sha256sum`
  ejecutado desde `dist/`.

## 6. Flujo de trabajo esperado

1. **Fases pequeñas**: una función o cambio de modelo por fase; que compile y pase
   `cargo test` y `cargo clippy --all-targets` al terminar cada una.
2. **Prueba antes de dar algo por hecho**: lógica pura en `ops.rs`/`geom.rs`/`hit.rs`
   con pruebas unitarias; comportamiento de interfaz en `src/app/tests.rs` (sin
   ventana); regresiones de formato en `tests/serialization.rs`; si es visible,
   prueba de humo y captura.
3. **Documentar**: actualiza el README (quita de «No implementado» lo que hagas,
   añade atajos y uso), añade la decisión a DECISIONES.md (numerada, con motivo) y
   el resultado y las cifras a INFORME.md.
4. **Nada de botones falsos** ni funciones a medias expuestas en la interfaz.
5. **`cargo fmt` solo sobre `src/`** (con `tests/` ha dado problemas).
6. Mensajes de commit en español, pequeños y descriptivos.

## 7. Hoja de ruta sugerida (por prioridad)

Orden pensado para que cada paso se apoye en el anterior. Para cada punto: archivos,
cambio de modelo o esquema, y pruebas.

1. **Editar nodos de una ruta.** Mover nodos y puntos de control, añadir y borrar
   nodos, alternar esquina/suave.
   - Archivos: `src/app/canvas.rs` (nuevo `Gesture::EditNode` y herramienta o modo de
     edición de nodos, p. ej. doble clic sobre una ruta o `Tool::Node`; dibujo de nodos
     y manejadores), `src/hit.rs` (`hit_node(&ShapeKind, pt, tol) -> Option<NodeHit>`
     para nodo, `c_in` y `c_out`), `src/ops.rs` (`move_node`, `insert_node`,
     `delete_node`, `set_node_smooth`), `src/app/mod.rs` (`Action`/`Tool`, atajos),
     `src/app/icons.rs` (icono nuevo dibujado en código), `capturas.rs`.
   - Modelo/esquema: ninguno; `PathNode` ya guarda `p`, `c_in`, `c_out`. No sube
     `schema_version`.
   - Pruebas: unitarias de las operaciones (mover un nodo cambia solo su geometría;
     borrar hasta quedar 1 nodo elimina o rechaza; insertar en un segmento conserva la
     curva visualmente: el nodo nuevo cae sobre la curva con `cubic_point`); que no actúe
     sobre formas bloqueadas; `hit_node`; en `app/tests.rs` un arrastre de nodo es una
     sola entrada de historial y se deshace; paridad render/SVG.
2. **Rotación.** Girar formas respecto a su centro (y luego un tirador de rotación).
   - Archivos: `src/model.rs`, `src/geom.rs` (rotación de punto/Rect y bbox girado),
     `src/render.rs` (transformación de la forma), `src/export_svg.rs`
     (`transform="rotate(...)"` o aplicar a los puntos), `src/hit.rs` (llevar el punto al
     espacio local de la forma), `src/ops.rs` (`rotate`), `src/app/canvas.rs` (tirador y
     `Gesture::Rotate`), `panels.rs` (campo de ángulo), `src/io.rs`.
   - Modelo/esquema: añadir `rotation: f32` (radianes o grados, decidirlo y anotarlo
     en DECISIONES.md) a `Shape`, con `#[serde(default)]`. Como cambia la semántica de
     `bounds`, subir **`SCHEMA_VERSION` a 2** con migración desde la 1 (rotación 0) en
     `io::from_json`, fixture v1 en `tests/fixtures/` y prueba de que se abre y migra;
     validar que sea finito en `validate_and_repair`.
   - Pruebas: render y hit-test coinciden con la forma girada (misma regla non-zero);
     rotación de 90° de un rectángulo intercambia ancho/alto del bbox; SVG y PNG
     equivalentes; escalar una forma girada; bloqueadas no rotan; undo de un gesto.
3. **Grupos.** Agrupar y desagrupar, seleccionar el grupo como unidad, mover y escalar.
   - Archivos: `src/model.rs`, `src/ops.rs` (`group`, `ungroup`, que
     translate/scale/delete/duplicate/z-order traten el grupo), `src/hit.rs`, `src/render.rs`,
     `src/export_svg.rs` (`<g>`), `src/app/panels.rs` (capas con jerarquía),
     `src/app/mod.rs` (Ctrl+G / Ctrl+Mayús+G), `src/io.rs`.
   - Modelo/esquema: nuevo `ShapeKind::Group { children: Vec<Shape> }` o un
     `parent: Option<u64>`; decidir y registrar en DECISIONES.md. Es un cambio de formato:
     subir `SCHEMA_VERSION` (a 3 si ya hizo falta la 2) con migración (documentos
     antiguos sin grupos se abren igual). Revisar `validate_and_repair` (ids únicos
     también dentro de los grupos) y el alcance de visible/locked del grupo.
   - Pruebas: agrupar y desagrupar son inversos; ids únicos y estables; ida y vuelta
     JSON; mover un grupo mueve a los hijos y respeta bloqueados; z-order; SVG con `<g>`;
     undo de «agrupar» es una entrada.
4. **Portapapeles.** Copiar, cortar y pegar dentro de la aplicación.
   - Archivos: `src/app/mod.rs` (`Action::Copy/Cut/Paste`, atajos Ctrl+C/X/V, entradas en
     Editar, campo `clipboard: Vec<Shape>` en `TrazoApp`), `src/ops.rs` (`paste` que
     reasigna ids con `alloc_id`, regenera nombres y desplaza), `capturas.rs`.
   - Modelo/esquema: ninguno si el portapapeles es interno. Si se quiere compartir con
     otras aplicaciones, usar el texto del portapapeles con el JSON de las formas
     (sin dependencias nuevas); si algo requiriese una dependencia, justificarlo.
   - Pruebas: pegar crea ids nuevos y únicos; cortar = copiar + borrar en una sola
     entrada de historial; pegar varias veces; que se conserven estilo y orden z; pegar
     en un documento distinto.
5. **Alinear y distribuir.** Alinear a la selección o a la mesa; distribuir horizontal
   y verticalmente.
   - Archivos: `src/ops.rs` (`align(doc, ids, Align, to_artboard)`, `distribute`),
     `src/app/panels.rs` (botones en Propiedades con varias formas seleccionadas),
     `src/app/icons.rs` (iconos nuevos), `README`.
   - Modelo/esquema: ninguno.
   - Pruebas: cada modo de alineación sobre bounds conocidos; distribuir con 3 o más
     formas deja huecos iguales; las bloqueadas se omiten; una sola entrada de historial;
     con una sola forma, alinear a la mesa funciona y distribuir queda desactivado.
6. **Rejilla y ajuste (snap).** Rejilla visible opcional y ajuste al mover, escalar y
   dibujar.
   - Archivos: `src/app/mod.rs` (estado `grid_size`, `snap`), `src/app/canvas.rs`
     (ajustar el punto de mundo antes de crear, mover o escalar; la rejilla se dibuja
     con el `Painter` encima de la textura, no en tiny-skia, para que no se exporte),
     `src/geom.rs` (`snap`), menú Ver o panel de Propiedades.
   - Modelo/esquema: si la rejilla es preferencia de la aplicación, ninguno; si se
     guarda con el documento, un campo con `#[serde(default)]` (valorar la subida de
     `schema_version`).
   - Pruebas: función de ajuste pura (con tolerancia y con desactivado); crear y mover
     con ajuste caen en múltiplos; la rejilla no aparece en el PNG ni en el SVG; no
     provoca repintado continuo.
7. **Texto.** Forma de texto sencilla (una línea o párrafo con una sola fuente y
   tamaño).
   - Archivos: `src/model.rs` (`ShapeKind::Text`), `src/render.rs` (convertir glifos a
     rutas para tiny-skia, manteniendo un solo rasterizador), `src/export_svg.rs`
     (`<text>` o rutas), `src/hit.rs`, `src/app/canvas.rs` (herramienta y edición),
     `src/app/panels.rs`.
   - Modelo/esquema: nueva variante y campos (contenido, tamaño, fuente); subir
     `SCHEMA_VERSION` con migración.
   - Pruebas y riesgo: el texto necesita un rasterizador de fuentes. Es la tarea con más
     riesgo y casi seguro exige una dependencia (p. ej. `ttf-parser`/`fontdue`): hay que
     justificarla en DECISIONES.md y comprobar que lienzo, PNG y SVG coinciden. Pruebas:
     bbox y hit-test del texto, ida y vuelta JSON, PNG con píxeles esperados, undo.

Tras cada punto, borrar el elemento de «No implementado» del README.

## 8. Problemas conocidos

- **Pánico de winit bajo Xvfb.** Al cerrar la ventana, winit 0.30 a veces entra en
  pánico (`x11/window.rs`, `inner_position_physical`, `unwrap` con `BadWindow`),
  porque egui-winit consulta la posición de la ventana en cada frame. No es de
  Trazo. Por eso `--smoke` y `--capturas` salen con `std::process::exit`.
- **Coste del rasterizado completo.** Cada re-rasterizado completo (al soltar un paneo o
  zoom, al cambiar un color, al deshacer) cuesta unos 60 ms con 1000 formas y unos
  300 ms con 5000 (1280x800, sin GPU). Hay mitigaciones (descarte por vista,
  textura reescalada durante paneo y zoom, caché de capas al mover y escalar), pero
  nada incremental por regiones. Cualquier función nueva que fuerce un rasterizado por
  frame degradará la interacción.
- **Memoria del historial.** `History` guarda copias completas del `Document` (hasta
  200): con 1000 formas ~17 MB y con 5000 ~134 MB extra. Si se añaden campos pesados
  (texto, grupos anidados) o más formas, habrá que pasar a deltas o bajar el límite.
- **Diálogo de archivos propio**, sin selector nativo (D5).
- La composición de la caché de capas difiere del render completo hasta 2 niveles por
  canal mientras dura un gesto; al soltar se vuelve a rasterizar por completo.
