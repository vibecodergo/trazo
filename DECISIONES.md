# DECISIONES — Trazo

Registro de decisiones técnicas. Cada entrada separa lo **verificado** (leído en
docs.rs o en el código fuente del crate descargado en `~/.cargo/registry`) de lo
que es **hipótesis**.

## D1. Toolkit: eframe/egui 0.38 (renderizador glow), no Slint

- **Elección**: `eframe 0.38` con `default-features = false` y features
  `default_fonts, system_fonts, glow, x11, wayland`.
- **Por qué egui y no Slint**: un editor vectorial es casi todo lienzo pintado a
  mano con interacción de puntero de bajo nivel. egui es modo inmediato: el
  estado vive en nuestras estructuras Rust y cada frame se pinta desde ellas, sin
  capa de bindings `.slint` ni modelo de propiedades que sincronizar. Slint brilla
  en formularios declarativos; aquí lo central es el `Painter` y los eventos.
  Además Slint es GPL/licencia comercial o royalty-free con condiciones; egui es
  MIT/Apache-2.0.
- **Por qué glow y no wgpu** (verificado en `eframe-0.38.0/README.md`): "eframe
  defaults to using wgpu … with an option to change to glow"; "You can opt-in to
  using egui_glow by enabling the `glow` feature". Desactivar `wgpu` elimina el
  árbol de dependencias de wgpu/naga → compilación y binario mucho menores. OpenGL
  basta para dibujar una textura y unas líneas.
- **Features excluidas**: `accesskit`, `clipboard`, `links`, `web_screen_reader`,
  `persistence` (no se necesitan; menos dependencias y ningún hilo extra).
- **`system_fonts`** (verificado en `eframe-0.38.0/Cargo.toml`: `system_fonts =
  ["dep:egui_system_font_provider"]`): la consigna pide tipografía del sistema.
  `default_fonts` queda como respaldo si no hay fuentes del sistema.

### APIs verificadas (código fuente de eframe/egui 0.38.0)
- `eframe::run_native(app_name, NativeOptions, AppCreator)` — `eframe/src/lib.rs:293`.
- `trait App { fn ui(&mut self, ui: &mut egui::Ui, frame: &mut Frame); fn logic(...) {} }`
  — `eframe/src/epi.rs:182,197`. **Ojo**: en 0.38 el método obligatorio es `ui`, no `update`.
- `NativeOptions { viewport: egui::ViewportBuilder, .. }`; `ViewportBuilder::with_inner_size`,
  `with_title`, `with_min_inner_size` — `egui/src/viewport.rs`.
- `ViewportCommand::Close` y `ViewportCommand::Screenshot(ScreenshotCallback)`;
  `ScreenshotCallback::new(FnOnce(Arc<ColorImage>))`; `Context::request_screenshot`.
- `InputState::smooth_scroll_delta()`, `zoom_delta()`, `key_pressed`, `key_down`,
  `consume_key(modifiers, key)` — `egui/src/input_state/mod.rs`.
- `Painter::{line_segment, rect_filled, rect_stroke, circle, image, text, add}`;
  `epaint::Shape::ellipse_filled/ellipse_stroke`, `CubicBezierShape`.

### Hipótesis (a comprobar en la prueba de humo)
- Bajo Xvfb + Mesa (llvmpipe) el backend glow arranca. → Comprobado en fase 7 (ver INFORME).

## D2. Renderizado del documento: tiny-skia 0.12 (un solo rasterizador)

- El lienzo **y** la exportación PNG usan el mismo `render::render_document`
  (tiny-skia → `Pixmap`). El lienzo sube ese pixmap como textura egui y dibuja
  encima, con el `Painter`, solo la interfaz (selección, tiradores, guías).
- **Por qué**: el teselador de egui solo rellena polígonos convexos correctamente;
  una ruta Bézier cerrada puede ser cóncava. tiny-skia rellena rutas arbitrarias con
  antialiasing y regla non-zero. Además garantiza que lo que se ve es lo que se
  exporta.
- **Coste**: re-rasterizar al cambiar documento o cámara (marca de sucio). Con
  pocas centenas de formas y un lienzo ~1600×1000 es del orden de milisegundos.
- **Verificado** (`tiny-skia-0.12.0`): `Pixmap::new(w,h) -> Option`,
  `Pixmap::fill_path(&Path,&Paint,FillRule,Transform,Option<&Mask>)`,
  `Pixmap::stroke_path(&Path,&Paint,&Stroke,Transform,Option<&Mask>)`,
  `Pixmap::encode_png()/save_png()` (feature `png-format`, por defecto),
  `PathBuilder::{move_to,line_to,cubic_to,close,push_oval,finish}`,
  `PathBuilder::from_rect`, `Rect::from_xywh(f32..) -> Option`.
- Dependencias que arrastra: `png`, `tiny-skia-path`, `arrayref`, `bytemuck`,
  `strict-num`, `cfg-if`, `log`. Todas pequeñas y puras Rust.

## D3. Serialización: serde + serde_json

- Formato propio `.trazo.json` con `schema_version` (entero, actual = 1). Al abrir se
  rechaza una versión mayor que la soportada con un error claro.
- serde/serde_json son el estándar de facto; sin alternativa más ligera razonable.

## D4. SVG: generado a mano (sin crate)

- Solo cuatro tipos de forma → un `String` con `<rect>`, `<ellipse>`, `<line>`,
  `<path d="M… C… Z">`. Añadir `svg`/`usvg` no aporta nada.

## D5. Diálogos de archivo: campo de ruta propio, sin `rfd`

- `rfd` en Linux depende del portal XDG (zbus/ashpd, async) o de GTK3. Para cumplir
  "dependencias mínimas" y funcionar igual en cualquier entorno (incluido Xvfb),
  guardar/abrir/exportar usan un pequeño diálogo propio con un campo de ruta.
  Limitación documentada en README.

## D6. Deshacer/rehacer por instantáneas

- `History` guarda copias completas del `Document` (límite 200). Una operación de
  arrastre registra **una** sola entrada (al empezar el gesto), no una por frame.
- Más simple y robusto que un patrón comando; el documento típico pesa KB.

## D7. Ventana y procesos

- Sin hilos ni procesos de fondo propios. egui repinta solo ante eventos (modo
  reactivo por defecto de eframe); no se llama a `request_repaint` en bucle.
- Perfil release: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`,
  `strip = true`, `panic = "abort"` para un binario razonable.

## D8. Herramientas gratuitas
- Rust estable, Xvfb, Mesa, ImageMagick (`import` para capturas). Todo software libre.

## D9. Plugins solicitados (ECC, PONYTAIL, GRAPHIFY)
- No están instalados en la cuenta ni existen en el catálogo de plugins consultado
  (`ListPlugins` vacío; `SearchPlugins` sin resultados). Se trabajó sin ellos.

## D10. Semántica del núcleo (fases 1–4, decididas por el Desarrollador)

1. **Regla non-zero en todas partes**: hit-test, render (`FillRule::Winding`) y SVG (por defecto) coinciden.
2. **Rutas abiertas con relleno se rellenan** (cierre implícito, como SVG y tiny-skia); el hit-test las trata como polígono. Lo que se ve, exporta y selecciona coincide. Las líneas nunca se rellenan.
3. **JSON**: color como cadena hex `#rrggbb[aa]`; `ShapeKind` etiquetado con `"type"`; `visible`, `locked`, `name`, `c_in`, `c_out` tienen valores por defecto al leer.
4. **Formas bloqueadas**: no se mueven ni escalan (`translate`, `scale_to_bounds`, `set_position`, `set_size`). Sí se pueden borrar, duplicar, reordenar, ocultar y renombrar desde el panel de capas. En el lienzo no son seleccionables.
5. **Escalado**: el grosor de trazo no se escala. Un eje de tamaño 0 solo se traslada.
6. **Tiradores**: cruzar el ancla voltea la forma (resultado normalizado); Mayús mantiene proporción.
7. **Nombres automáticos con el id global** ("Rectángulo 1", "Elipse 2"…). `next_id` empieza en 1.
8. **Validación al cargar**: rechaza ids duplicados o 0, grosores negativos/no finitos, coordenadas no finitas, mesa ≤ 0, `schema_version` ausente/0/mayor que la soportada. Repara `next_id` y rectángulos invertidos.
9. **Render**: el fondo se pinta solo en la mesa de trabajo; pixmaps acotados a [1, 16384] px por lado.
10. **SVG**: números a 3 decimales; `id="shape-<id>"` y `data-name` escapado; grosor 0 = sin trazo (también en render).
11. **Aplanado de Bézier** con cota (3/4)·|segunda diferencia|/n², entre 1 y 1000 segmentos.
12. **Límites de ids** (tras la evaluación del núcleo, F1/F2): al cargar se rechazan ids de forma mayores que `io::MAX_ID` = 2^53 y `next_id` mayor que 2^53 + 1 (`InvalidDocument`); la reparación de `next_id` y `Document::alloc_id` usan aritmética saturada, sin pánico. `schema_version` presente pero no entero da `IoError::InvalidVersion` ("no es un entero válido"), distinto de `MissingVersion`.
13. **SVG y XML 1.0** (F3): `escape_xml` omite los caracteres no permitidos en XML 1.0 (controles C0 salvo tab/LF/CR, U+FFFE y U+FFFF).

## D11. Interfaz (fases 5–7, decididas por el Desarrollador)

1. **UI comprobable sin ventana**: el cuerpo de `eframe::App::ui` vive en `TrazoApp::show_ui`; `src/app/tests.rs` lo ejecuta con `egui::Context::run_ui` y eventos sintéticos de ratón y teclado. `LayersState::rects` guarda los rects de los controles del último frame solo para esas pruebas.
2. **Historial por gesto**: la primera modificación guarda una copia del documento (`TrazoApp::edit`); se registra en `History` al soltar el puntero y sin foco de teclado, y solo si el documento cambió. Un arrastre (en el lienzo o en un campo numérico) es una entrada; una marquesina, ninguna.
3. **Atajos y campos de texto**: los atajos se ignoran con un diálogo abierto, con un campo de texto enfocado y en el frame siguiente a perder ese foco, para que Esc/Enter que cierran el campo no disparen además acciones globales.
4. **Estilo de formas nuevas**: rutas abiertas sin relleno, cerradas con el estilo por defecto; las líneas nunca llevan relleno. El relleno y el trazo elegidos en Propiedades pasan a ser el estilo de las siguientes formas.
5. **Ruta**: Esc con menos de 2 nodos cancela; con 2 o más termina la ruta abierta. Los nodos repetidos (segundo clic de un doble clic) se eliminan.
6. **Bloqueo y visibilidad**: las formas bloqueadas pueden seleccionarse desde Capas (para cambiar estilo, nombre o desbloquearlas), pero no reciben tiradores ni cambios de geometría. Ocultar una forma la quita de la selección.
7. **Requisitos del sistema en Linux**: las bibliotecas `libxkbcommon-x11-0` (winit la carga en tiempo de ejecución; sin ella la ventana no arranca en X11) y `libegl1`, además de Mesa. En el contenedor de desarrollo se instalaron con apt para la prueba de humo bajo Xvfb.
8. **Zoom por teclado de egui desactivado** (`zoom_with_keyboard = false`) para que Ctrl+0 ajuste la vista a la mesa en lugar de cambiar la escala de la interfaz.

## D12. Correcciones tras la revisión del Supervisor (docs/revision-supervisor.md)

1. **Descarte por vista** (`render::shape_may_be_visible`): una forma se dibuja si su rectángulo con trazo, ampliado por 1,5 × grosor (inglete) y un píxel de pantalla, cruza la vista. El resultado es idéntico píxel a píxel al de no descartar (prueba `culls_offscreen_shapes_without_changing_pixels`).
2. **Paneo y zoom sin re-rasterizar**: si solo cambia la cámara y hay un paneo en curso (espacio o botón central) o un paso de rueda hace menos de 120 ms, se dibuja la textura anterior con la transformación entre cámaras y se pide un repintado con `request_repaint_after` para el instante en que vence el plazo. No hay repintado continuo. Las zonas que entran en la vista quedan vacías hasta soltar.
3. **Caché de capas al mover o escalar**: al empezar el gesto se rasterizan las formas por debajo de la selección (con el fondo) y las de encima; en cada frame solo se dibuja el tramo seleccionado y se compone con `draw_pixmap`. La composición difiere del render completo como mucho en 2 niveles por canal (redondeo de tiny-skia); al soltar se invalida la textura y se libera la caché de capas, de modo que se re-rasteriza por completo y lo que se ve vuelve a coincidir exactamente con lo que se exporta.
4. **Mover y escalar solo afectan a formas visibles y desbloqueadas**, el mismo filtro que los límites de los tiradores (M2).
5. **Historial por campo**: si cambia el widget con foco de teclado (Tab), la edición en curso se confirma (M1).
6. **Cerrar con cambios**: se cancela el cierre (`ViewportCommand::CancelClose`) y se pregunta; al aceptar se envía `Close`. En modo de humo no se pregunta (M3).
7. **Lista de capas virtualizada** con `ScrollArea::show_rows` y filas de altura fija (24 px). El renombrado en línea funciona igual mientras la fila está visible; si se desplaza la lista hasta ocultarla, el nombre provisional se conserva y se confirma o cancela al volver a ella (M4).
8. **Salida del modo de humo**: tras escribir resultados el proceso termina con `std::process::exit(0)`. Con `ViewportCommand::Close`, bajo Xvfb, winit 0.30.13 a veces entra en pánico en `x11/window.rs` (`inner_position_physical`, `unwrap` de `translate_coords` con `BadWindow`), porque egui-winit 0.38 consulta `inner_position()` en cada frame (`update_viewport_info`). Trazo no pide la posición de la ventana; es un fallo de winit con una ventana ya destruida. La captura se toma antes de exportar para que la barra de estado no muestre rutas (M5).
9. **Muestras de color con borde de contraste** (`TEXT_DIM`, 1 px, por fuera) y trazo de la elipse de la demo en `#4d6b3c` (M6).

## D13. Tanda 2: APIs de egui/eframe 0.38 para portapapeles y teclado

Diseño completo en `docs/tanda2/diseno.md`.

### Verificado (código fuente en `~/.cargo/registry`)
- `egui-winit-0.38.0/src/lib.rs:1140-1160`: con `clipboard_shortcuts` activo (valor
  por defecto, `lib.rs:290`), Ctrl+X/C/V llegan como `egui::Event::Cut`, `Event::Copy`
  y `Event::Paste(String)`, **no** como `Event::Key`. `Paste` solo se emite si el
  texto del portapapeles no está vacío; si no hay texto, se intenta
  `Event::PasteImage`.
- `egui-winit-0.38.0/src/lib.rs:1254`: `OutputCommand::CopyText` (lo genera
  `Context::copy_text`, `egui-0.38.0/src/context.rs:2014`) va a `Clipboard::set_text`.
- `egui-winit-0.38.0/src/clipboard.rs`: sin la feature `clipboard`, `Clipboard`
  guarda el texto en un `String` del propio proceso (respaldo), así que nada llega
  al portapapeles del sistema.
- `eframe-0.38.0/Cargo.toml:60`: `clipboard = ["egui-winit/clipboard"]`, que añade
  `arboard` 3.7 y `smithay-clipboard` 0.7 (+6 crates en `Cargo.lock`). `arboard`
  (`platform/linux/x11.rs:948`) lanza un hilo servidor al crear el portapapeles, y
  `smithay-clipboard` (`worker.rs:20`) lanza un hilo trabajador.

### Hipótesis
- Bajo Xvfb, con la feature `portapapeles-sistema`, el SVG copiado se puede leer
  con `xclip -o -selection clipboard`. No se comprueba en las pruebas automáticas.

## D14. Grupos (tanda 2, punto A)

Diseño en `docs/tanda2/diseno.md` (sección A). Decisiones concretas:

1. **Modelo plano**: `Shape.group: Option<u64>` (`serde(default, skip_serializing_if)`);
   las formas con el mismo valor forman un grupo, sin anidar. El id sale de
   `Document::alloc_id`, así que comparte contador con las formas y `next_id` siempre
   queda por encima.
2. **`SCHEMA_VERSION = 2`** con una función privada `io::migrate` (la aplica `from_json`) explícita desde 1 (borra cualquier
   `group` que traiga un archivo v1). Fixture `tests/fixtures/ejemplo-v1.trazo.json`
   y pruebas en `tests/serialization.rs`. Se sube porque una versión antigua leería
   un v2 y perdería los grupos sin avisar.
3. **Validación** (`validate_and_repair`): id de grupo 0 o mayor que `MAX_ID` es
   error; `next_id` se repara por encima de los ids de grupo; los grupos de una sola
   forma se disuelven al cargar (`ops::normalize_groups`).
4. **`ops`**: `group` (≥ 2 formas existentes, si no devuelve `None` y no consume id;
   los grupos que ya tuvieran miembros entre las indicadas se **funden** enteros en
   el nuevo), `ungroup` (suelta todos los miembros de cada grupo tocado),
   `expand_to_groups` (en orden del documento, sin filtrar bloqueo/visibilidad),
   `normalize_groups`. `delete` normaliza. `duplicate` da a las copias de un mismo
   grupo un grupo nuevo; si solo se copia un miembro, la copia queda suelta.
5. **Mover un grupo con miembros bloqueados** respeta la invariante 5: `translate`
   sigue ignorando las bloqueadas, que se quedan donde están y siguen en el grupo.
6. **Orden z**: agrupar no lo cambia (los miembros pueden no ser contiguos). SVG:
   `data-group="<id>"` en cada miembro, sin `<g>`.
7. **Interfaz**: `Action::Group`/`Ungroup`; Ctrl+G y Ctrl+Mayús+G (la segunda se
   consume primero); entradas en Editar deshabilitadas si no aplican (`can_group`:
   ≥ 2 formas y no todas del mismo grupo; `can_ungroup`: alguna en un grupo). Tras
   agrupar/desagrupar la selección pasa a ser todos los miembros afectados. Cada
   acción es una entrada de historial.
8. **Selección en el lienzo**: clic, arrastre sin selección previa, Mayús+clic
   (alterna el grupo entero) y marquesina amplían a los miembros visibles y
   desbloqueados del grupo; el resaltado al pasar el ratón también. **Capas** sigue
   seleccionando una sola fila y marca la pertenencia con una barra de `ACCENT` de
   3 px en el borde izquierdo de la fila (más una línea en el tooltip).
9. Captura nueva `13-grupo-seleccionado.png`; `12-menu-editar.png` se regeneró
   porque el menú tiene dos entradas más.

## D15. Portapapeles (tanda 2, punto B)

Verificaciones de APIs en D13; diseño en `docs/tanda2/diseno.md` (sección B).

1. **Interno**: `TrazoApp.clipboard: Vec<Shape>` en orden z; fuera del documento y
   del historial. `ops::copy_shapes`, `ops::paste_offset` y `ops::paste` son puras.
2. **Pegar**: ids nuevos y grupos nuevos (los miembros de un mismo grupo copiado
   acaban en un único grupo nuevo; un grupo que queda con una forma se disuelve),
   conserva nombre y estilo, se apila arriba y se selecciona. Misma posición si no hay
   ya una forma con geometría idéntica a la primera pegada; si la hay, desplazamiento
   (10, 10) × k hasta un sitio libre, con tope de 1000 pasos. Cortar y Pegar: una entrada
   cada uno; Copiar no toca el historial. Pegar sin nada copiado solo informa en la
   barra de estado.
3. **Eventos**: con `clipboard_shortcuts` Ctrl+C/X/V llegan como `Event::Copy/Cut/Paste`
   (y `PasteImage`), no como `Event::Key` (D13). Se tratan en `collect_shortcuts`, que ya
   se calla con un diálogo abierto o un campo de texto con foco, para no robarle los
   eventos al widget.
4. **Copiar siempre llama a `ctx.copy_text(svg)`** (`export_svg::selection_svg`): `Paste`
   solo se emite si el texto del portapapeles no está vacío, y así Ctrl+V siempre llega.
5. **Portapapeles del sistema opcional**: eframe se compila sin `clipboard` (D1) y sin
   ella el SVG copiado no sale del proceso (egui-winit lo guarda en un `String`). La
   feature `clipboard` añade `arboard` y `smithay-clipboard` (+6 crates), que crean
   hilos de fondo permanentes (D13), contra la regla de no tener hilos. Por eso es la
   feature de Cargo `portapapeles-sistema = ["eframe/clipboard"]`, desactivada por
   defecto; las features por defecto de eframe no cambian. Con ella
   `cargo clippy --all-targets --features portapapeles-sistema` compila sin avisos.
   `arboard` ya estaba en `Cargo.lock`; los 6 paquetes nuevos son `calloop`,
   `calloop-wayland-source`, `smithay-client-toolkit`, `smithay-clipboard`,
   `wayland-protocols-experimental` y `wayland-protocols-misc` (no se compilan de serie).
   `cargo clippy --all-targets --features portapapeles-sistema` se comprobó sin avisos
   (también lo verificó el Evaluador). No se comprueba automáticamente que el SVG llegue
   al portapapeles del sistema.
6. `12-menu-editar.png` regenerada (tres entradas más).
7. Si la selección copiada solo tiene formas ocultas, Copiar guarda las formas en el
   portapapeles interno pero **no** llama a `copy_text` (no se manda un SVG vacío y se
   conserva lo que hubiera). Si el portapapeles de respaldo estaba vacío, Ctrl+V no
   emite `Event::Paste`, pero el menú Editar → Pegar sigue funcionando.
8. Cortar, igual que Suprimir, actúa también sobre formas bloqueadas elegidas desde
   Capas (comportamiento previo de Suprimir). `paste_offset` solo compara la primera
   forma del portapapeles con las del documento.

## D16. Alinear y distribuir (tanda 2, punto C)

1. **Unidades**: cada grupo presente en la selección es una unidad (bbox de sus
   miembros seleccionados, visibles y desbloqueados) y cada forma suelta, otra. Las
   ocultas, bloqueadas e inexistentes no cuentan ni se mueven (`ops::align_unit_count`).
2. **`ops::align(doc, ids, Align) -> bool`**: ≥ 2 unidades, respecto al bbox geométrico
   (sin trazo, como `selection_bounds` y los tiradores) de las unidades. Seis modos
   (`Left`, `CenterH`, `Right`, `Top`, `CenterV`, `Bottom`). Mueve con `translate`.
3. **`ops::distribute(doc, ids, Axis) -> bool`**: ≥ 3 unidades, ordenadas por su
   **centro** en el eje (empate: orden del documento); la primera y la última de ese
   orden no se mueven. `libre` = (final de la última − inicio de la primera) − suma de
   anchos. Si `libre ≥ 0` los huecos son iguales, colocando en secuencia desde el inicio
   de la primera. Si `libre < 0` (no caben sin solaparse) se reparten los **centros**
   uniformemente entre el de la primera y el de la última. Así el orden por centro se
   conserva y una segunda pasada devuelve `false` (la primera versión ordenaba por
   mínimo y con unidades solapadas no era idempotente: A=[0,100], M=[5,6], B=[10,20]).
4. Ambas devuelven si algo se movió. Los objetivos de `distribute` se calculan en `f64` y un
   desplazamiento solo cuenta si supera `1e-4 + 8·f32::EPSILON·M` (M = mayor coordenada
   en valor absoluto de las unidades; ~5e-3 con coordenadas de 5000). Es una tolerancia
   relativa al redondeo de `f32`: sirve para que repetir la operación sobre su propio
   resultado no cree entradas espurias (prueba determinista con 200 casos a ~5000, anchos
   variados y 0), pero no garantiza posiciones exactas más allá de ese margen. Si no cambia nada no se crea
   entrada de historial y la barra de estado dice «Ya estaban alineadas/distribuidas».
5. **Interfaz**: menú nuevo «Objeto» con ocho entradas, deshabilitadas con
   `can_align` / `can_distribute`; `Action::Align(..)`/`Action::Distribute(..)`; una
   entrada de historial por operación vía `edit()`. Sin atajos de teclado.
6. Captura `14-menu-objeto.png`. Como la barra superior ahora muestra «Objeto», se
   regeneraron todas las capturas (el único cambio visible en las demás es esa palabra).
   `08-zoom.png` además difiere levemente en el lienzo (máx. 14/255 por canal sobre el
   círculo) entre ejecuciones de `--capturas`; ya ocurría antes (por eso se revertía):
   es variación de la captura de zoom, no un cambio de render.
7. **Limitación**: la unidad de un grupo son sus miembros seleccionados, visibles y
   desbloqueados; un grupo con un miembro bloqueado, o elegido solo en parte desde
   Capas, puede quedar partido al alinear o distribuir.

## D17. Pegar en el mismo sitio (tanda 3, punto 1)

**Verificado** (código fuente de `egui-winit-0.38.0/src/lib.rs`, ~líneas 1142-1170 y
1558-1575): con `clipboard_shortcuts` activo (por defecto), `is_paste_command` solo es
cierto para `Key::Paste`, para `modifiers.command_only() && key == V` o, solo en Windows
(`cfg!(target_os = "windows")`), para `modifiers.shift && key == Insert` (Mayús+Insert,
lib.rs:1573). Con
Ctrl+Mayús+V `command_only()` es falso, así que **no** se emite `Event::Paste`: llega
como un `Event::Key { key: V, pressed, modifiers: Ctrl+Mayús }` normal. Por tanto el
atajo se detecta con `consume_key(COMMAND | SHIFT, Key::V)` como Ctrl+Mayús+S, sin
mirar los modificadores de un `Event::Paste`. Ctrl+V sigue llegando como
`Event::Paste` y hace `Action::Paste`.

**Decisiones**
1. `Action::PasteInPlace`: `ops::paste(doc, clip, Vec2::ZERO)` sin consultar
   `paste_offset`; una entrada de historial por pegado, las copias quedan seleccionadas.
   Con el portapapeles interno vacío no hace nada y lo dice en la barra de estado. El
   portapapeles del sistema no interviene (la Key no pasa por él), igual que el menú
   Pegar.
2. Menú Editar «Pegar en el mismo sitio» (Ctrl+Mayús+V), activo solo con el
   portapapeles interno no vacío. Ignorado con un campo de texto enfocado o un diálogo.
3. Captura nueva `15-menu-editar-pegar-en-sitio.png`; `12-menu-editar.png` se regenera
   porque el menú tiene una entrada más.

**Hipótesis (no verificadas en ventana real)**: en teclados no latinos
`logical_key.or(physical_key)` debería dar también `Key::V`; no se ha probado. Las
pruebas inyectan `Event::Key` sintético, no pasan por winit.

## D18. Voltear horizontal y vertical (tanda 3, punto 2)

**Verificado en el código de Trazo** (pruebas)
1. `ops::flip(doc, ids, Axis) -> bool`: espejo de todos los puntos y manijas respecto al
   centro del bbox geométrico (sin trazo) de las formas **visibles y desbloqueadas**
   elegidas, todas a la vez (D12.4, como mover, alinear y Nudge). Las ocultas y las
   bloqueadas ni se mueven ni cuentan para el centro (regla 5). Reutiliza
   `ops::Axis` (`Horizontal` = izquierda↔derecha, `Vertical` = arriba↔abajo). Devuelve
   `false` si no hay ninguna forma visible y desbloqueada. Se aplica con `ShapeKind::map_points`,
   que ya normaliza `Rect` y `Ellipse`.
2. En rutas se espeja cada punto y cada manija conservando su papel (`c_in` sigue siendo
   `c_in`): la curva es el espejo exacto. El sentido de la ruta se invierte, sin efecto
   con la regla non-zero (D10).
3. Dos volteos sobre el mismo eje devuelven el documento original y el bbox de la
   selección no cambia (pruebas con coordenadas enteras, exactas en `f32`; con
   coordenadas muy grandes puede haber redondeo de `f32`).
4. Interfaz: `Action::Flip(Axis)`; menú Objeto «Voltear en horizontal» / «Voltear en
   vertical» tras un separador, activos con `can_flip()` (alguna forma seleccionada
   visible y desbloqueada). Una entrada de historial vía `edit()`; si el documento no cambia (una
   forma simétrica respecto a su propio centro) `commit_pending` no crea entrada.
5. **Atajos Mayús+H / Mayús+V**: comprobados en `collect_shortcuts`: ninguna otra acción
   usa H, y V solo es la herramienta Seleccionar sin Mayús (el bucle de herramientas ya
   exigía `!shift`); Ctrl+Mayús+V es Pegar en el mismo sitio (D17) y se resuelve antes
   (con Ctrl el bloque termina antes de llegar a los volteos). No chocan con las flechas
   ni con las teclas del lienzo (`canvas.rs` no usa H ni V). Se ignoran con un campo de
   texto enfocado o un diálogo, como el resto.
6. Capturas: `16-voltear-horizontal.png` (nueva); `14-menu-objeto.png` regenerada.

**Hipótesis**: en teclados donde Mayús+H/V produzcan otra tecla lógica, el atajo
dependerá de la lógica de egui (`consume_key` compara con la tecla lógica); no probado
en ventana real.

## D19. Búsqueda de capas por nombre (tanda 3, punto 3)

**Verificado en el código de Trazo** (pruebas)
1. `LayersState.filter: String` (estado de la interfaz, no del documento ni del
   historial). Campo `TextEdit` encima de la lista; el botón ✕ (nuevo `Icon::Close`,
   dibujado en código) solo existe mientras hay texto.
2. Filtro por subcadena sin distinguir mayúsculas (`to_lowercase` de Unicode en ambos
   lados; el texto se recorta de espacios en los extremos). Sin texto se muestra la
   lista completa tal cual.
3. La lista sigue siendo virtualizada (`show_rows`) sobre las filas filtradas: se
   calcula el vector de índices coincidentes (O(n) por frame solo con filtro activo) y
   `show_rows` recibe su longitud. Prueba con 600 formas: solo se maquetan las visibles.
4. La selección no cambia al filtrar (puede haber formas seleccionadas ocultas por el
   filtro) y los botones de orden de la cabecera siguen actuando sobre ella.
5. Sin coincidencias se muestra «Ninguna capa coincide con la búsqueda.». Con el
   documento vacío no hay campo (no hay nada que buscar).
6. Los atajos ya se ignoran con un campo de texto enfocado (`egui_wants_keyboard_input`);
   prueba con Mayús+H, Supr, Ctrl+Mayús+V y R con el foco en el campo.
7. Captura nueva `17-busqueda-de-capas.png`; todas las demás se regeneran porque el
   panel Capas cambia (el campo aparece siempre que hay formas).

**Hipótesis / limitaciones**: el filtro se conserva al abrir otro documento (no se
reinicia); si la búsqueda deja fuera una forma y el usuario la selecciona en el lienzo,
no se ve en la lista hasta borrar el filtro.

## D20. Rotación (tanda 3, punto 4)

**Verificado en el código de Trazo** (pruebas)
1. La rotación se aplica a los puntos; no hay ángulo en el modelo ni cambio de esquema.
   `ops::rotate(doc, ids, center, radians) -> bool` gira puntos y manijas de las formas
   **visibles y desbloqueadas** (D12.4). Con `y` hacia abajo un ángulo positivo es a
   derechas (horario en pantalla).
2. Múltiplos de 90° (tolerancia 1e-4 sobre el número de cuartos) usan seno/coseno exactos:
   `Rect`/`Ellipse` siguen siéndolo (90°/270° intercambian ancho y alto) y cuatro giros
   de 90° dejan los puntos con error < 1e-3. Con otro ángulo, `Rect` pasa a `Path`
   cerrado de 4 nodos rectos y `Ellipse` a `Path` cerrado de 4 nodos con las manijas de
   `geom::ellipse_cubics`; render, hit-test y SVG no cambian (prueba: a 30° el centro de
   la elipse y un punto interior del rectángulo dan hit y píxel pintado, y un punto del
   rectángulo original fuera del giro, ninguno).
3. `ops::movable_bounds` (bbox de las visibles y desbloqueadas) da el centro de giro;
   `ops::rotation_angle(center, start, current, snap)` da el ángulo del gesto, con
   `snap` redondeado a múltiplos de 15°.
4. Lienzo: tirador circular a 24 px encima del borde superior del bbox editable (solo
   `Painter`, nada de re-rasterizar fuera del gesto; prueba con 1000 formas: sin gesto
   `render_count` no cambia y durante un movimiento se usa la caché de capas).
   `Gesture::Rotate` restaura las formas desde la copia inicial en cada frame (sin
   acumular error, y un `Rect` vuelve a serlo si el ángulo vuelve a un cuarto), usa la
   caché de capas como mover/escalar y es una única entrada de historial; Mayús = pasos
   de 15°. Mientras se gira se dibuja el ángulo junto al tirador.
5. Menú Objeto «Girar 90° a la derecha» / «Girar 90° a la izquierda» (`Action::Rotate90`),
   activos con `can_rotate()`. **Atajos Ctrl+R y Ctrl+Mayús+R**: ninguna otra acción usa R
   con Ctrl (R sin modificadores es la herramienta Rectángulo); se ignoran con un campo
   de texto enfocado. Alt anula los atajos de Trazo (`collect_shortcuts`).
6. Captura `18-giro-con-tirador.png` (arrastre a 30° con el botón pulsado).

**Hipótesis**: no se eligieron `[`/`]` porque se supone que en teclados españoles
requieren AltGr (y Alt anula los atajos); no se ha comprobado en un teclado real.

**Limitaciones**: el centro es el del bbox de la selección y no se puede cambiar; un
rectángulo girado ya no se edita como rectángulo y, con giros **posteriores** (otro
gesto, aunque devuelvan el ángulo a 0°), sigue siendo ruta (solo Deshacer lo recupera);
dentro del mismo gesto, volver a 0° restaura el `Rect` desde la copia inicial. Sin campo numérico de ángulo en Propiedades. Con la selección en
el borde superior de la mesa el tirador puede quedar fuera de la vista.

## D21. Rejilla y ajuste (tanda 3, punto 5)

**Verificado en el código de Trazo** (pruebas)
1. `GridSettings { visible, size (10), snap_grid, snap_guides }` en `TrazoApp.grid`:
   preferencia de la aplicación, no del documento (ni archivo, ni historial, ni
   «modificado»). No se persiste entre sesiones (no hay sistema de preferencias).
   `snap_guides` queda reservado para el punto 6 y **no** tiene entrada de menú hasta que
   existan guías. El tamaño no tiene control (por ahora es siempre 10).
2. `geom`: `snap_value` (múltiplo más cercano), `snap_axis` (menor corrección de varios
   candidatos dentro de la tolerancia), `snap_rect_move` (borde menor, centro y borde
   mayor por eje) y `snap_point`. Paso no positivo o no finito = sin ajuste.
3. Tolerancia: 6 px de pantalla (`SNAP_TOL_PX`) convertidos a mundo con el zoom. Con paso
   10, con zoom ≤ 1,2 siempre hay una línea dentro de la tolerancia y con zoom > 1,2 no
   siempre; es lo esperado.
4. Aplicación en `canvas.rs`: crear (inicio y final del arrastre, y nodos de la
   herramienta Ruta), mover (bbox editable de la selección) y escalar (punto del tirador
   antes de `resize_with_handle`). Alt mantenido suspende el ajuste durante el gesto;
   ningún otro código usaba Alt en el lienzo; los atajos sin Ctrl ya se ignoraban con Alt
   (`collect_shortcuts`), pero Ctrl+Alt+letra sigue activando el atajo de Ctrl+letra.
   **Hipótesis**: en Linux el gestor de ventanas puede capturar Alt+clic (p. ej. para
   mover ventanas) y Trazo no recibiría el gesto; no se ha probado en un escritorio real.
5. **Mover ahora parte de la copia inicial** (como Escalar y Girar): `Gesture::Move`
   guarda `start`, `orig`, `orig_bounds` y `applied`; cada frame restaura las formas y
   aplica el desplazamiento total, sin acumular error de deltas; solo se llama a
   `edit()` si el desplazamiento cambia.
6. La rejilla se dibuja con el `Painter` encima de la textura (`paint_grid`), solo sobre
   la mesa y la parte visible, y se omite si `size × zoom < 6` px. No pasa por tiny-skia:
   PNG y SVG son idénticos con y sin rejilla (prueba) y alternarla o mover el ratón no
   cambia `render_count`.
7. Atajos: Ctrl+J (mostrar rejilla) y Ctrl+Mayús+J (ajustar). J no se usaba. Se ignoran con
   un campo de texto enfocado o un diálogo. Se descartó Ctrl+' por depender de la
   distribución del teclado (hipótesis, no comprobada).
8. **Medición** (release, 1000 formas, harness sin ventana con teselado): 0,146 ms por
   frame sin rejilla y 0,155 ms con ella. No incluye el rasterizado en GPU/llvmpipe de
   egui; en pantalla real no se ha medido.
9. Captura `19-menu-ver-rejilla.png`; todas las demás se regeneran porque la barra de
   menús tiene la entrada «Ver».

**Limitaciones**: sin tamaño de rejilla editable, sin persistencia; el ajuste de mover
solo considera líneas de la rejilla (no bordes de otras formas); al crear con Mayús
(cuadrado/círculo) el punto final se ajusta antes de forzar la proporción y puede
quedar fuera de la rejilla.

## D22. Guías: modelo y esquema 3 (tanda 3, punto 6, parte 1)

**Verificado** (pruebas en `tests/serialization.rs` y `src/io.rs`)
1. `Document.guides: Vec<Guide { axis: GuideAxis, pos: f32 }>` con
   `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. `GuideAxis::Horizontal` es
   una línea horizontal (y = `pos`, se crea desde la regla de arriba) y `Vertical` una
   vertical (x = `pos`, desde la regla de la izquierda); se serializan en minúsculas.
2. `SCHEMA_VERSION` pasa a 3 para que una versión anterior de Trazo (que rechaza
   `schema_version` mayores con `UnsupportedVersion`) no abra archivos con guías en lugar
   de perderlas en silencio al guardarlos. Migración 2→3 en `io::migrate`
   (descarta guías que traiga una v1/v2 por error); fixture `ejemplo-v2.trazo.json` y
   prueba de que abre, conserva los grupos y se guarda como v3 sin campo `guides`.
3. `validate_and_repair` descarta las guías no finitas sin error (no son datos de dibujo).
3b. **Limitación**: una guía no finita (NaN o infinito) que llegara a guardarse se escribiría
   como `null` en el JSON y ese archivo no se reabriría (`serde` no la lee como `f32`). No es
   alcanzable desde la interfaz (las guías salen de posiciones de ratón finitas); el descarte
   de `validate_and_repair` solo cubre guías ya en memoria.
4. Las guías no entran en el SVG ni en el PNG: ambos exportadores solo recorren las
   formas (prueba en la parte de interfaz).

## D23. Reglas, guías y ajuste a guías (tanda 3, punto 6, parte 2)

**Verificado** (pruebas en `src/app/tests.rs` y `src/geom.rs`)
1. **Reglas superpuestas, no reservadas**: se dibujan con el `Painter` en las franjas de
   18 px superior e izquierda del lienzo, sin cambiar el rectángulo ni la conversión
   pantalla↔mundo (las pruebas existentes de clic y arrastre no cambian). Por eso ocultarlas
   no deja huecos. Tapan esa franja y los gestos que empiezan sobre ellas no llegan a las
   herramientas (un clic en la regla no deselecciona). Marcas cada 1, 2 o 5 × 10ⁿ con al
   menos 60 px entre las principales (`ruler_step`) y menores cada quinto. Empiezan
   ocultas (preferencia `GridSettings.rulers`, como el resto, no persistida).
2. **Crear**: arrastrar desde la regla de arriba da una guía `Horizontal` y desde la de
   la izquierda una `Vertical`, con cualquier herramienta; la esquina no hace nada.
   **Mover**: solo con la herramienta Seleccionar, a 4 px de la guía y sin quitarle el
   turno a los tiradores de la selección; con otras herramientas las guías no se mueven
   (decisión mía: no estorbar al dibujar). **Borrar**: soltarla sobre la franja de su
   regla (aunque estén ocultas) o fuera del lienzo.
3. Cada gesto parte de las guías originales y se reaplica (como Escalar y Girar) y es una
   entrada de historial. Las ediciones van por `TrazoApp::edit_guides()`, que registra el
   estado previo igual que `edit()` pero suma a `guide_gen`; la clave de render usa
   `raster_gen() = doc_gen - guide_gen`, así que crear/mover guías **no re-rasteriza**
   (prueba con `render_count`; regla de arquitectura en CONTINUAR_CON_IA.md §4.2).
   Deshacer/rehacer sí re-rasteriza (innecesario pero
   correcto).
4. Las guías se pintan con el `Painter` (también con las reglas ocultas) y no se exportan
   (PNG, SVG y SVG de selección idénticos con y sin guías: prueba).
5. **Ajuste a guías**: `GridSettings.snap_guides` (Ctrl+Mayús+K en Ver). `geom::SnapTargets`
   (paso opcional de rejilla + posiciones de guías por eje), `snap_axis_all`,
   `snap_rect_to`, `snap_point_to`: gana la corrección menor dentro de 6 px de pantalla
   (guías antes que rejilla en empates). Se aplica a crear, mover (bordes y centro), escalar
   y nodos de ruta; Alt lo suspende. El arrastre de una guía se ajusta a la rejilla si
   está activa, pero no a otras guías.
6. Atajos: Ctrl+K mostrar reglas y Ctrl+Mayús+K ajustar a guías; K no se usaba; se
   ignoran con un campo de texto o un diálogo.
7. Capturas: `20-reglas-y-guias.png` (nueva) y `19-menu-ver-rejilla.png` (regenerada, con
   las dos entradas nuevas). No se regeneró el resto: la barra y el lienzo no cambian
   con las reglas ocultas.

8. Prioridades al pulsar con Seleccionar: tiradores de la selección (giro y escala)
   primero; luego una guía a 4 px, que gana a la forma que haya debajo; luego las formas.
   Bajo una regla visible la franja de 18 px tapa lo que haya debajo (también tiradores).
   El cursor sigue el mismo orden (prueba `cursor_priority_matches_click_priority...`).

**Limitaciones**: las reglas no muestran la posición del cursor; no hay guías
numéricas ni bloqueo de guías; el ajuste de mover solo considera guías y rejilla, no
bordes de otras formas; con la selección bajo una regla visible sus tiradores quedan
tapados.

## D24. Opciones de trazo (tanda 4, punto 1)

**Verificado** (leyendo el código de `tiny-skia 0.12` en `~/.cargo/registry` y con pruebas)
1. API de tiny-skia 0.12: `Stroke { width, miter_limit (4.0 por defecto), line_cap:
   LineCap::{Butt, Round, Square}, line_join: LineJoin::{Miter, MiterClip, Round, Bevel},
   dash: Option<StrokeDash> }`; `StrokeDash::new(Vec<f32>, f32) -> Option<_>` (longitud par
   y al menos 2, sin negativos, suma positiva y finita, desfase finito). Un patrón de raya
   0 con extremo redondo dibuja puntos (prueba `round_cap_with_zero_dash_draws_dots`).
2. **Modelo**: `Style` gana `cap: Cap`, `join: Join` y `dash: [f32; 2]` con
   `serde(default, skip_serializing_if)`: un documento sin opciones de trazo se escribe
   igual que antes salvo `schema_version`. **Desviación del diseño**: el diseño pedía
   `dash: Vec<f32>`; `Style` es `Copy` y se usa por valor en todo el código, así que se
   guarda el par `[raya, hueco]` (en unidades de mundo; `[0, 0]` o cualquier par sin
   longitud total positiva = continuo, `Style::dash_pattern()`). Patrones con más
   segmentos no se pueden expresar (limitación).
3. **PNG idéntico byte a byte** para los documentos existentes: con los valores por
   defecto `render::stroke_for` produce exactamente el `Stroke` anterior. Prueba
   `existing_documents_render_byte_identical` (hash FNV-1a y longitud del PNG de
   `ejemplos/demo`, el fixture y los v1/v2, a 1x y 2x; los valores se calcularon con el
   código anterior al cambio).
4. **Esquema 4**: migración 3 -> 4 sin conversión (los campos nuevos toman su valor por
   defecto); fixture `tests/fixtures/ejemplo-v3.trazo.json`. `validate_and_repair` rechaza
   un `dash` no finito o negativo.
5. **SVG**: `stroke-dasharray="raya hueco"`, `stroke-linecap` y `stroke-linejoin` solo si
   no son los valores por defecto de SVG, y solo con trazo visible; el SVG de documentos
   antiguos no cambia (las pruebas con cadenas exactas siguen pasando).
6. **Propiedades**: Patrón (Continuo/Discontinuo/Punteado), Raya y Hueco, Extremo y Unión,
   solo con trazo y grosor mayor que 0 (si no, no habría efecto). Cada clic o cambio es una
   sola entrada de historial, se aplica a toda la selección y a `new_style`. «Discontinuo»
   propone raya 4 y hueco 3 veces el grosor; «Punteado» pone raya 0, hueco 2 veces el
   grosor y extremo redondo en la misma entrada. El grosor y el patrón no se escalan al
   escalar (prueba `geometric_ops_keep_stroke_options_unscaled`).
7. **Rendimiento** (`cargo test --release --test export -- --ignored --nocapture
   perf_dashed_vs_continuous_1000_shapes`, 1000 elipses de 34 x 30, rasterizado completo
   de la mesa): 21,1 ms continuo, 22,9 ms discontinuo (+8 %), 38,1 ms punteado con extremo
   redondo (+80 %: muchísimos puntos). No es un problema, pero conviene saberlo.

8. **Límites del patrón** (corrección tras la revisión: un `[0.0001, 0.0001]` en una línea
   de 160 unidades se exportaba en 87 s y bloqueaba al abrir el archivo):
   - Un segmento no nulo del patrón vale como mínimo `model::DASH_MIN` = 0,01 unidades,
     que es lo que `fmt_num` (3 decimales) puede escribir en el SVG. `model::normalize_dash`:
     un hueco menor que 0,01 no se ve, así que el patrón pasa a `[0, 0]` (continuo); una raya
     positiva menor que 0,01 sube a 0,01; una raya 0 se conserva (puntos con extremo
     redondo). Se aplica en `validate_and_repair` (se repara al abrir, sin error) y en
     `Style::dash_pattern`, que usan el PNG y el SVG; así `[1e-30, 0]` o `[0, 1e-9]` ya no
     dan «0 0» en el SVG y puntos en el PNG: los dos son continuos.
   - Tope de `model::MAX_DASHES` = 10 000 rayas por forma (`Shape::dash_pattern`): si
     longitud / (raya + hueco) lo supera, el trazo se dibuja continuo, igual en PNG y SVG
     (la longitud se estima por exceso con el polígono de control). El valor guardado en
     el archivo no cambia, solo cómo se dibuja; si se alarga o acorta la forma, vuelve a
     depender del patrón. Elegido midiendo tiny-skia (`cargo test --release --test export --
     --ignored --nocapture perf_dash_count`, una línea de 160 unidades en una mesa de
     200 x 100): extremo plano, 1 000 rayas 0,8 ms, 10 000 → 4,5 ms, 100 000 → 22 ms,
     800 000 → 120 ms; extremo redondo (el caso malo, crece más que lineal), 10 000 → 16 ms,
     100 000 → 367 ms, 800 000 → 14,2 s. Con 10 000 el peor caso por forma queda en ~16 ms
     en release, sin que el límite se note en un dibujo normal (una ruta de 5 000 unidades
     con raya y hueco de 0,5 son 5 000 rayas).
   - Pruebas: `microscopic_dash_exports_fast_and_svg_matches_png`,
     `dash_count_limit_applies_to_long_shapes_the_same_in_svg_and_png`,
     `tiny_dash_values_are_repaired_on_load`.

**Hipótesis** (no verificadas)
1. **Paridad PNG/SVG**: no hay rasterizador de SVG sin añadir una dependencia, así que no se
   compara el SVG rasterizado; se verifica que los atributos escritos (`dasharray`,
   `linecap`, `linejoin`) son los que corresponden a cada valor y que el PNG cambia con
   cada opción. Que un visor de SVG pinte exactamente igual que tiny-skia (en particular los
   puntos de raya 0 con extremo redondo, que la especificación de SVG pide dibujar) no se
   ha comprobado con ningún visor.
2. El límite de inglete es el de tiny-skia (4) y SVG usa 4 por defecto: se supone que
   coinciden; no se expone.

**Pendiente: alineación del trazo (dentro/fuera)**. No se hace: tiny-skia no la ofrece,
habría que recortar con una `Mask` por forma (`Mask::new` ocupa el lienzo entero, caro con
1000 formas) y el SVG necesitaría `clipPath` o `mask` por forma, sin garantía de que el
resultado sea igual. No hay control en la interfaz (README, «No implementado»).
