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
