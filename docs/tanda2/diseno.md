# Tanda 2: grupos, portapapeles, alinear y distribuir (diseño)

Documento de trabajo de la tanda 2. Las decisiones definitivas se copian a
`DECISIONES.md` (D13–D16); el estado de avance está en `docs/tanda2/estado.md`.

## Base comprobada antes de tocar código

- `cargo test`: 84 + 5 + 12 + 8 + 12 + 10 + 3 (smoke) pasan, una vez instalada
  `libxkbcommon-x11-0` en el contenedor (sin ella el humo falla al abrir la ventana;
  es un requisito ya documentado en D11.7, no un fallo del código).
- `cargo clippy --all-targets`: sin avisos.

## A. Grupos (modelo plano, un nivel)

- `Shape` gana `group: Option<u64>` con `#[serde(default, skip_serializing_if =
  "Option::is_none")]`. Las formas con el mismo valor forman un grupo. Sin anidar.
- El id del grupo sale de `Document::alloc_id()` (mismo espacio que las formas, así
  nunca choca).
- `io::SCHEMA_VERSION` pasa a 2. La versión 1 se migra en `from_json` (no tiene
  grupos: la migración es explícita pero no cambia nada). Fixture v1 en
  `tests/fixtures/` con prueba de que abre y migra. Se sube porque una versión
  antigua de Trazo leería un archivo v2 y descartaría los grupos sin avisar.
- Validación: un grupo con 1 sola forma se disuelve (`group = None`); un id de grupo
  0 o > `MAX_ID` es inválido; un id de grupo igual al id de una forma ajena... se
  permite (no hay ambigüedad: son campos distintos), pero `next_id` se repara para
  quedar por encima de todos los ids de grupo.
- Agrupar no cambia el orden z (los miembros pueden no ser contiguos). El SVG marca
  cada miembro con `data-group="<id>"` (no envuelve en `<g>` porque el orden z podría
  romperse).
- `ops`: `group(doc, ids) -> Option<u64>` (≥ 2 formas; si alguna ya estaba en
  grupos, éstos se fusionan en el nuevo), `ungroup(doc, ids) -> bool`,
  `expand_to_groups(doc, ids) -> Vec<u64>`, `normalize_groups(doc)` (disuelve grupos
  de 1). `delete` y `duplicate` llaman a `normalize_groups`/reasignan grupos: un
  duplicado de un grupo forma un grupo nuevo.
- Interfaz: clic o marquesina en el lienzo seleccionan el grupo entero (solo
  miembros visibles). Desde Capas se sigue pudiendo elegir un miembro suelto (para
  estilo o nombre); la fila muestra que pertenece a un grupo. Ctrl+G / Ctrl+Shift+G
  y entradas en el menú Editar. Cada uno, una entrada de historial.

## B. Portapapeles

- Portapapeles interno en `TrazoApp` (`Vec<Shape>` en orden z). No es parte del
  documento ni del historial.
- Copiar: guarda las formas y llama a `ctx.copy_text(svg_de_la_selección)`.
- Cortar: copiar + borrar, una entrada de historial. Pegar: ids nuevos, grupos
  nuevos, selecciona lo pegado, una entrada.
- Posición: la misma; si ya hay una forma con geometría idéntica a la primera forma
  pegada en ese sitio, se desplaza (+10, +10) tantas veces como haga falta.
- Teclado (verificado en `egui-winit-0.38.0/src/lib.rs`): con
  `clipboard_shortcuts` activo (por defecto), Ctrl+C/X/V **no** llegan como
  `Event::Key`, sino como `Event::Copy`, `Event::Cut` y `Event::Paste(String)`. Y
  `Paste` solo se emite si el texto del portapapeles no está vacío. Por eso Copiar
  siempre escribe el SVG con `copy_text`: así el portapapeles nunca queda vacío y
  Ctrl+V llega. Se trata también `Event::PasteImage` como pegar.
- Portapapeles del sistema (verificado): eframe se compila sin la feature
  `clipboard` (D1). Sin ella, egui-winit usa un `String` interno del proceso: el SVG
  no sale de la aplicación. Activar la feature añade `arboard` y
  `smithay-clipboard` (+6 crates) y **crea hilos permanentes**: `arboard` X11
  (`platform/linux/x11.rs:948`, `std::thread::spawn` en `Clipboard::new`, que
  egui-winit llama al arrancar) y `smithay-clipboard` (`worker.rs:20`). Eso choca con
  la regla 4 (sin hilos de fondo). Decisión: feature opcional de Cargo
  `portapapeles-sistema` (desactivada por defecto) que activa `eframe/clipboard`.
  Con ella, Copiar deja el SVG en el portapapeles del sistema. Sin ella, el
  README documenta la limitación.

## C. Alinear y distribuir

- Unidades: cada grupo seleccionado (con sus miembros en la selección) cuenta como
  una unidad; cada forma suelta es otra. Las formas bloqueadas u ocultas no se mueven
  ni cuentan.
- Alinear respecto al rectángulo de la selección (bbox geométrico, como los
  tiradores). Requiere ≥ 2 unidades.
- Distribuir: ≥ 3 unidades, ordenadas por posición; los extremos no se mueven y
  los huecos entre unidades quedan iguales.
- `ops::align(doc, ids, Align) -> bool`, `ops::distribute(doc, ids, Axis) -> bool`
  (devuelven si algo cambió). Menú «Objeto» con las entradas, deshabilitadas
  cuando no aplican. Sin atajos propios de ningún producto.
