# Revisión del Supervisor — Trazo

Fecha: 2026-12-04. Revisado sobre HEAD `ea6daef`. En el árbol de trabajo había cambios del
Desarrollador sin confirmar: `tests/common/mod.rs`, `tests/export.rs` y `tests/smoke.rs`, que es nuevo.
No se modificó nada en `src/` ni en `tests/`. Las mediciones temporales están en
`/tmp/claude-0/s/188302480086/scratchpad/bench`, un crate aparte con `trazo = { path = "/home/user/trazo" }`.

Entorno: 4 núcleos y carga media de alrededor de 5 durante las mediciones, porque otros agentes compilaban
en paralelo. Los tiempos son, por tanto, pesimistas. Se usó Xvfb con Mesa llvmpipe, es decir,
renderizado OpenGL por software.

## Veredicto: **DEVUELTO**

No falla ninguna función. Toda la suite pasa y la prueba de humo da OK. Aun así, hay un incumplimiento
de una regla explícita del cliente: el README no dice qué queda sin implementar. Además, hay un problema
de rendimiento importante con documentos grandes. Cuando se corrija B1 y se trate, o al menos se
documente, I1, el cambio se puede aprobar.

## Números medidos

| Métrica | Valor | Comando |
|---|---|---|
| Tamaño del binario release | **9 042 928 B (8,6 MiB)**, con strip | `cargo build --release` (1 min 56 s), `ls -l target/release/trazo` |
| Dependencias directas | 4: eframe 0.38.0, serde 1.0.229, serde_json 1.0.154, tiny-skia 0.12.0 | `cargo tree --depth 1` |
| Dependencias totales | **197** líneas únicas con el comando pedido. Sin contar los marcadores `(*)` ni `(proc-macro)` quedan **159** crates/versiones | `cargo tree --prefix none \| sort -u \| wc -l` |
| RSS máximo, modo humo | **133 600 kB** (130 MiB). Una segunda ejecución dio 133 576 kB | `xvfb-run … /usr/bin/time -v target/release/trazo --smoke …/sup` → `SMOKE OK svg=1014 png=18528 screenshot=1280x800`, 0,35 s |
| RSS en reposo, modo normal (demo) | 122 164 kB (VmHWM = VmRSS) | `/proc/<pid>/status` |
| Hilos | **10**. Ninguno es de Trazo: el hilo principal más 9 de Mesa (`llvmpipe-0..3`, 4 de la cola de gallium y `trazo:disk$0`, la caché de shaders) | `ls /proc/<pid>/task`, `ps -T`, `gdb -p <pid> -batch -ex "thread apply all bt"` |
| CPU en reposo | **0 ticks en 3 s y 0 ticks en 10 s** (CLK_TCK = 100). El hilo principal estaba en `do_epoll_wait` | `/proc/<pid>/stat`, campos utime+stime, antes y después |
| `render_document`, 1000 formas | **61 ms** de mediana a 1280×800 (mín. 59, máx. 71) y **76 ms** a 1600×1000 | bench `src/main.rs` |
| `render_document`, 100 y 5000 formas | 6,7 ms y 319 ms a 1280×800 | ídem |
| Frame de UI completo, 1000 formas | 3,8 ms al pasar el ratón (0 re-rasterizados en 30 frames). **54,7 ms** al hacer zoom (30 re-rasterizados en 30 frames) | bench `src/bin/frame.rs` (`show_ui` + `tessellate`) |
| Historial lleno (200 instantáneas) | +0 MB con 100 formas, +17 MB con 1000 y +134 MB con 5000 (RSS medido). `size_of::<Shape>()` = 88 B | bench `src/main.rs` |
| `cargo test` | lib 77, camera 5, export 12, geometry 8, hit_testing 12, serialization 10, smoke 3, transforms 12, undo_redo 5: **144 pasan, 0 fallan, 0 ignoradas** | `cargo test` |

El RSS de unos 130 MB se debe casi todo a Mesa llvmpipe, que es un driver por software, y a los
buffers de la ventana. Con un driver de GPU real la cifra cambia. Aun así, queda muy lejos del límite
de 8 GB.

## Requisitos del cliente, uno por uno

| # | Requisito | Estado | Evidencia |
|---|---|---|---|
| 1 | Paneo con espacio+arrastrar y zoom con la rueda centrado en el cursor | Cumple | `src/app/canvas.rs:189-231`: espacio con `key_down`, `Gesture::Pan` y botón central. El zoom con `zoom_at` en el punto bajo el cursor está en `canvas.rs:200-208`. Prueba: `app::tests::wheel_zoom_keeps_point_and_space_pans` |
| 2 | Rectángulo, elipse, línea y ruta Bézier | Cumple | `canvas.rs:471-511` crea las formas por arrastre. `canvas.rs:515-595` crea rutas con nodos de esquina y nodos suaves (clic y arrastrar), cierre en el primer nodo y Enter, doble clic o Esc para terminar. **No se pueden editar los nodos de una ruta ya creada.** No se pide, pero hay que decirlo en el README (B1) |
| 3 | Selección simple y múltiple; mover, escalar con tiradores, eliminar y duplicar | Cumple | `canvas.rs:353-469` (clic, Mayús+clic, marquesina, mover, 8 tiradores). `mod.rs:392-406` (duplicar y eliminar) |
| 4 | Capas: orden z, ocultar, bloquear y renombrar | Cumple | `panels.rs:66-251` |
| 5 | Propiedades: posición, tamaño, relleno sólido y trazo (color y grosor) | Cumple | `panels.rs:332-470`. Sin selección se editan el tamaño y el fondo de la mesa (`panels.rs:472-496`) |
| 6 | Deshacer y rehacer para TODA edición | Cumple, con un matiz menor (M1) | Detalle más abajo |
| 7 | JSON propio con `schema_version` | Cumple | `src/io.rs:10` (`SCHEMA_VERSION = 1`). Las versiones futuras, ausentes o no enteras se rechazan (pruebas en `tests/serialization.rs`) |
| 8 | Exportar a SVG y PNG | Cumple | `export_svg.rs`, `export_png.rs`. La prueba de humo escribe `smoke.svg` (1014 B) y `smoke.png` (18 528 B, decodificable) |
| 9 | Atajos documentados en el README | Cumple | Coinciden uno a uno con `mod.rs:450-515`: V/R/E/L/P, Ctrl+N/O/S/Mayús+S, Ctrl+E/Mayús+E, Ctrl+Z/Mayús+Z/Y, Ctrl+D (10,10), Supr/Retroceso, Ctrl+A (visible y desbloqueado), flechas ±1/±10, Esc y Ctrl+0. Enter y doble clic de la ruta están documentados en «Lienzo». Las etiquetas de los menús (`mod.rs:552-608`) también coinciden |
| — | Fuera de alcance | Cumple | `grep -rni "figma\|colabora\|plugin\|componente\|auto.layout\|nube\|cloud\|gradient\|degrad" src README.md` no devuelve nada. No hay red, servidores ni wasm |
| — | Dependencias justificadas | Cumple | D1 eframe, D2 tiny-skia, D3 serde/serde_json, D4 SVG a mano y D5 sin rfd |
| — | Sin procesos ni hilos propios en segundo plano | Cumple | Ningún `thread::spawn` ni proceso hijo. Los 9 hilos extra son del driver Mesa (gdb: todos con frames en `libgallium-25.2.8`) |

## Auditoría del historial (`src/app/`)

Todas las mutaciones del documento pasan por `TrazoApp::edit()` (`mod.rs:161-167`), que guarda una
copia del documento previo una vez por gesto. `commit_pending` (`mod.rs:171-177`) solo registra si el
documento cambió. `maybe_commit` (`mod.rs:179-187`) confirma la edición cuando se suelta el puntero y
ningún campo tiene el foco de teclado.

Para buscar escrituras directas se ejecutó
`grep -rn "\.doc\b\s*=\|&mut self\.doc\|&mut app\.doc\|doc\.get_mut\|shapes\.(push|remove|…)" src/app`.
Solo aparecen estas:
- `mod.rs:209` y `mod.rs:218`: `history.undo/redo(&mut self.doc)`. Son correctas.
- `mod.rs:232`: `replace_document`. Es correcta y limpia el historial (ver abajo).
- `panels.rs:419` y `panels.rs:457`: `doc.get_mut` sobre el `doc` que devuelve `app.edit()`. Son correctas.

| Ruta de mutación | Archivo:línea | ¿Registra? |
|---|---|---|
| Crear forma (arrastre) | `canvas.rs:505-506` | Sí, con `edit()` y `commit_pending` |
| Crear ruta | `canvas.rs:580-581` | Sí |
| Mover arrastrando | `canvas.rs:428` | Sí, una entrada por gesto (`tests.rs:201`) |
| Escalar con tirador | `canvas.rs:439-445` | Sí |
| Duplicar, eliminar y mover con flechas | `mod.rs:395`, `mod.rs:403`, `mod.rs:433` | Sí |
| Orden z (4 botones) | `panels.rs:77`, `82`, `87` y `92` | Sí |
| Ocultar y mostrar | `panels.rs:167` | Sí |
| Bloquear | `panels.rs:181` | Sí |
| Renombrar | `panels.rs:212` | Sí, al perder el foco o con Enter. Esc cancela |
| X/Y/An/Al | `panels.rs:373-390` | Sí, un arrastre es una entrada (`tests.rs:608`) |
| Selector de color de relleno y casilla | `panels.rs:415-426` | Sí |
| Selector de color de trazo, casilla y grosor | `panels.rs:453-469` | Sí |
| Tamaño de la mesa y color de fondo | `panels.rs:485-495` | Sí |
| Nuevo y Abrir | `mod.rs:225-236` (`history.clear()` en `mod.rs:229`, `pending = None`) | Limpian el historial y no se registran, como se pide |
| Guardar | `mod.rs:271-279` | No muta el documento. Antes confirma la edición pendiente |

Deshacer y rehacer cancelan el gesto en curso y confirman la edición pendiente antes de actuar
(`mod.rs:206-222`).

## Hallazgos

### B1 — BLOQUEANTE: el README no incluye la lista de lo que no está implementado

- Archivo: `README.md`. Solo tiene «Limitación conocida» (línea 106), que trata del diálogo de ruta.
- Evidencia: `grep -n -i "no implement\|fuera de alcance\|no incluye\|limitaci" README.md` devuelve
  solo `106:### Limitación conocida`.
- La regla del cliente es: «lo no implementado se dice explícitamente en el README». Debe añadirse una
  sección «No implementado» con, al menos, estos puntos:
  - editar nodos de una ruta ya creada;
  - rotación;
  - grupos;
  - copiar y pegar con el portapapeles;
  - texto;
  - degradados;
  - rejilla y ajuste;
  - alinear y distribuir;
  - selector de archivos nativo;
  - confirmación al cerrar la ventana con cambios (ver M3).
- También debe decir que colaboración, componentes, auto-layout, plugins, texto avanzado y nube quedan
  fuera de alcance.

### I1 — IMPORTANTE: el lienzo se re-rasteriza entero en cada frame de arrastre, paneo o zoom

Con 1000 formas la interacción va a unos 16-18 fps.

- Archivo: `src/app/canvas.rs:249-274` y `src/render.rs:83-102`.
- La caché sí funciona: `RenderKey` contiene `doc_gen`, la cámara y el tamaño. Al pasar el ratón no se
  re-rasteriza. Bench `frame`, n=1000: 30 frames con el ratón en movimiento dan 0 re-rasterizados y
  3,8 ms por frame.
- El problema aparece cuando cambia la cámara o el documento, es decir, en cada frame de paneo, zoom,
  mover o escalar. Entonces se rasterizan todas las formas, sin descartar las que quedan fuera de la
  vista, y la textura se sube completa.
  - Bench: `render_document n=1000 1280x800: mediana 61.46 ms`.
  - Frame completo con zoom: `54.67 ms (renders 30)`.
  - Con 5000 formas: 319 ms, unos 3 fps.
- Con 100 formas cuesta 6,7 ms, así que el uso típico va fluido. Es D2 tal como está escrita («pocas
  centenas de formas»), pero esa cota no aparece en el README.
- Mitigaciones baratas, en orden de coste:
  - descartar las formas cuyo `bounds_with_stroke` no cruza la vista;
  - durante el paneo, dibujar la textura anterior desplazada y re-rasterizar al soltar;
  - durante mover o escalar, cachear en un pixmap las formas no seleccionadas y componer encima solo
    la selección.
- Si no se corrige ahora, hay que documentar la cota en el README.

### M1 — MENOR: varias ediciones seguidas por teclado (con Tab) quedan en una sola entrada de historial

- Archivo: `src/app/mod.rs:179-187`. `maybe_commit` espera a que `egui_wants_keyboard_input()` sea
  falso, y al pasar de X a Y con Tab el foco nunca se libera.
- Evidencia, con el bench `src/bin/hist.rs`: se escribe 200 en X, Tab, 300 en Y y Enter.
  ```
  tras editar X y Tab a Y: min=(200, 300), entradas de historial=1
  tras un deshacer: min=(10, 10)
  ```
- Todo se puede deshacer, pero un solo Ctrl+Z revierte dos ediciones. Una posible corrección es
  confirmar también cuando cambia el id del widget con foco (`ctx.memory(|m| m.focused())`).

### M2 — MENOR: escalar con tiradores también escala las formas ocultas que están en la selección

- Archivo: `src/app/canvas.rs:378-382`. `orig` toma toda `app.selection`, mientras que los límites
  salen de `editable_bounds` (`canvas.rs:157-165`), que excluye las ocultas.
- Desde Capas se puede seleccionar una forma oculta (`panels.rs:236-249`). Si se seleccionan una oculta
  y una visible con Mayús y se arrastra un tirador, la oculta se escala respecto a un rectángulo que no
  la contiene y «salta». Mover (`canvas.rs:427`) también la arrastra.
- Corrección: filtrar `orig` y `ids` con el mismo criterio que `editable_bounds` (visible y no
  bloqueada).

### M3 — MENOR: cerrar la ventana con cambios sin guardar no pide confirmación

- Evidencia: `grep -rn "close_requested\|CancelClose" src` no devuelve nada.
- Nuevo y Abrir sí preguntan (`mod.rs:364-378`), así que el comportamiento es incoherente y se pueden
  perder datos. Si no se implementa, debe aparecer en B1.

### M4 — MENOR: la lista de capas no está virtualizada

- Archivo: `src/app/panels.rs:107-122`. Se recorren y maquetan todas las filas en cada frame, más el
  `name.clone()` de cada una.
- Con 1000 formas el frame en reposo sigue en 3,8 ms, así que no urge.
  `ScrollArea::show_rows` lo resolvería.

### M5 — MENOR: la captura `docs/captura.png` es la del modo de humo

- La barra de estado muestra una ruta interna:
  «Exportado a /tmp/claude-0/s/188302480086/scratchpad/smoke2/smoke.png (1x)».
- El título lleva `*` y se ve «Elipse 2 copia». No es un dato falso, pero no es una captura
  representativa para la documentación. Conviene regenerarla sin el mensaje de exportación.

### M6 — MENOR: la muestra del color de trazo casi no se ve en la captura

- El trazo de la elipse de la demo es `#1b1d1c`, el mismo color que `theme::PANEL_BG`
  (`theme.rs:6`). La muestra queda prácticamente invisible sobre el panel.
- Conviene dar a la muestra un borde de contraste, o elegir otro color de tinta en `demo_document`
  (`mod.rs:749`) y en `ejemplos/demo.trazo.json`.

## Repintado y CPU

- `request_repaint` solo aparece en `src/app/smoke.rs:53`
  (`grep -rn request_repaint src` → `src/app/smoke.rs:53:        ctx.request_repaint();`).
  Está justificado: el modo de humo debe avanzar frames sin entrada de usuario. Solo se ejecuta si
  `self.smoke` es `Some`, lo que ocurre únicamente con `--smoke` (`mod.rs:721-724` y `main.rs:53-59`).
- El título de la ventana solo se envía cuando cambia (`mod.rs:538-545`), así que no provoca repintados
  en bucle. `theme.rs:30` pone `animation_time = 0`.
- Medición en reposo, con la app abierta sobre la demo: **0 ticks de CPU en 3 s y 0 en 10 s**. El hilo
  principal estaba en `do_epoll_wait`, de modo que eframe se comporta de forma reactiva.

## Rendimiento: clones y caché

- No se clona el documento en cada frame. `edit()` clona una vez por gesto: 54 µs con 1000 formas.
  `is_modified` compara el documento solo cuando cambia `doc_gen` (`mod.rs:189-194`): 15 µs con 1000
  formas.
- En cambio, durante un arrastre `doc_gen` sube en cada frame. Eso fuerza la comparación y la
  re-rasterización completa en cada uno (I1).

## Identidad visual (`docs/captura.png`)

- Tema oscuro sobrio (`#1b1d1c` y `#232625`) con acento matcha `#8fb573` en la herramienta activa, la
  capa seleccionada, los tiradores y la marca de cambios.
- No hay gradientes, sombras (`Shadow::NONE`), tarjetas decorativas ni animaciones. El radio es de
  2 px. Se usa la tipografía del sistema (feature `system_fonts`).
- Los iconos se dibujan con el `Painter` (`src/app/icons.rs`), sin fuentes de iconos ni imágenes.
- Los nombres de comandos y de la interfaz son propios y en español («Mesa de trabajo», «Ruta», «Al
  frente/Al fondo»). No se copia la interfaz de Figma.
- Las letras de herramienta V/R/L/P coinciden con convenciones comunes del sector. E para la elipse no
  es la de Figma (O) ni la de Illustrator (L), así que no hay copia.
- Valoración: correcta. Solo quedan los detalles de M5 y M6.

## Para aprobar

1. B1: añadir al README la sección «No implementado / fuera de alcance».
2. I1: aplicar al menos el descarte por vista y la composición con la textura previa durante el paneo,
   o documentar en el README la cota de formas para que la interacción sea fluida.
3. M1-M6 son recomendables, pero no bloquean.

---

# Re-revisión (commits da264cf..d00a03c; HEAD 3d3ee99, que solo añade CLAUDE.md)

## Veredicto: **APROBADO**

B1, I1, M1, M2, M3, M4, M5 y M6 están corregidos, y lo he comprobado midiendo, no solo leyendo el código. La
caché de capas no introduce regresiones funcionales. `request_repaint_after` no deja ningún repintado
periódico en reposo. Quedan tres observaciones menores (R1–R3) que no impiden aprobar.

## Cifras nuevas

| Métrica | Antes | Ahora | Evidencia |
|---|---|---|---|
| Binario release | 9 042 928 B | **9 054 736 B** | `cargo build --release`; `ls -l target/release/trazo` |
| RSS máx. en modo humo | 133 600 kB | **133 660 kB** | `xvfb-run … /usr/bin/time -v target/release/trazo --smoke …` → `SMOKE OK svg=1014 png=18426 screenshot=1280x800`, `Exit status: 0` |
| RSS tras interactuar (zoom, paneo, mover) | — | VmHWM 131 492 kB | `/proc/<pid>/status` |
| Hilos | 10 | **10**: el principal, 4 de llvmpipe, 4 de la cola de gallium y `disk$0`; ninguno es propio | `ls /proc/<pid>/task`, `ps -T` |
| CPU en reposo | 0 ticks/3 s | **0 ticks/3 s**; **0 ticks en 5 s tras 6 pasos de rueda**; **0 ticks en 5 s tras paneo y arrastre** | `xdotool click 4`, arrastre con el botón 2 y con el 1, `/proc/<pid>/stat` |
| `repaint_delay` en reposo tras el zoom | — | `u64::MAX` (no hay repintado programado) | bench `src/bin/frame2.rs`, `FullOutput.viewport_output` |
| Frame de zoom con rueda | 54,7 ms (1000) | **0,20 ms (1000) / 0,17 ms (5000)**; 0 re-rasterizados mientras gira la rueda y 1 unos 130 ms después del último paso | `frame2` |
| Frame de paneo con botón central | ~55 ms | **0,18 ms (1000) / 0,20 ms (5000)**; 0 re-rasterizados durante el paneo y 1 al soltar (40 ms / 225 ms) | `frame2` |
| Frame al mover la forma de arriba | ~55 ms | **2,7 ms (1000) / 3,4 ms (5000)** | `frame2` |
| Frame al escalar con tirador la forma del fondo | ~55 ms | **4,6 ms (1000) / 5,3 ms (5000)** | `frame2` |
| `cargo test` | 144 | **151 pasan, 0 fallan, 0 ignoradas** | `cargo test` |
| Humo repetido | — | **10/10 OK**, ningún pánico | bucle de 10 ejecuciones de `xvfb-run … --smoke` |
| Cierre normal sin cambios (WM_DELETE_WINDOW) | — | **8/8 con rc=0**, ningún pánico de winit | python-xlib envía `WM_DELETE_WINDOW` bajo Xvfb |

En el primer frame de un gesto de mover o escalar se construye la caché. Ese frame cuesta lo mismo que un
re-rasterizado completo: unos 60 ms con 1000 formas.

## Comprobación de las correcciones

- **B1**: el README tiene ahora las secciones «No implementado», «Fuera de alcance» y «Rendimiento medido».
  - Contrasté la lista con el código. `grep -rni "rotat|grupo|clipboard|portapapeles|paste|pegar|snap|alinear|booleana" src/app` no encuentra ninguna implementación ni ningún control para esas funciones.
  - Los menús siguen teniendo solo Nuevo, Abrir, Guardar, Guardar como, Exportar SVG/PNG, Deshacer, Rehacer, Duplicar, Eliminar, Seleccionar todo y Ajustar vista, y todos funcionan. No hay botones falsos.
  - Lo que dice el README («el canal alfa del color sí se respeta») coincide con `Alpha::OnlyBlend`.
- **I1**: se aplican los cuatro mecanismos.
  - Descarte por vista: `render.rs`, `shape_may_be_visible` y `draw_layers`.
  - Paneo y zoom diferidos: `canvas.rs:285-303`.
  - Caché de capas: `canvas.rs:377-433`.
  - Lista de capas virtualizada: `panels.rs:107-124`.
  - Las cifras del README coinciden con las mías dentro del margen de ruido.
- **M1**: `mod.rs:187-197` confirma la edición pendiente cuando cambia el widget con foco. Con mi bench `hist`, en el que antes salía 1 entrada, la prueba `tests.rs` que cubre el mismo caso da ahora 2 entradas, y un deshacer solo revierte Y.
- **M2**: `editable_ids` se usa para mover y escalar (`canvas.rs:183-190`, `499-503` y `549`). Escenario D de `regr`: con la forma oculta y la bloqueada en la selección, las dos quedan intactas.
- **M3**: `mod.rs:560-570`. Con el documento modificado, `WM_DELETE_WINDOW` deja el proceso vivo y muestra «Cambios sin guardar» con los botones «Cancelar» y «Descartar cambios» (captura en `/tmp/claude-0/s/188302480086/scratchpad/close_dialog.png`). Al pulsar «Descartar cambios» el proceso termina, sin salida de error.
- **M4**: `ScrollArea::show_rows`. El frame con el ratón en movimiento baja de 3,8 ms a 0,22 ms con 1000 formas.
- **M5**: la nueva `docs/captura.png` ya no muestra rutas en la barra de estado, porque la captura se toma antes de exportar (`smoke.rs:56-77`). Muestra «Sin título *» y «Elipse 2 copia», el estado real de la prueba de humo; es aceptable.
- **M6**: las muestras de color llevan un borde `TEXT_DIM` (`panels.rs:509-520`) y el trazo de la demo pasa a `#4d6b3c`. En la captura, la muestra de trazo ya se distingue. La identidad visual se mantiene: tema oscuro, acento matcha, sin gradientes ni sombras.
- **Pánico de winit**: el modo de humo termina con `process::exit(0)` tras escribir `SMOKE OK` (`smoke.rs:83-88`). Está documentado en D12.8 y en el README («Problema conocido con Xvfb»). En modo normal no lo reproduje (8/8 cierres limpios).

## Regresiones de la caché de capas

Lo comprobé con `src/bin/regr.rs`. Compara la última textura que se sube a egui (`textures_delta`) con un
`render_document` completo usando la misma cámara.

```
A soltar tras mover: movida=true sel=true; textura vs render completo: (2, 18836) (max, bytes distintos)
B deshacer a mitad: doc==original true historial undo=0 redo=1; textura vs completo (0, 0)
  rehacer: doc==original false textura vs completo (0, 0)
C redimensionar a mitad: durante (2, 17711), tras soltar (2, 17711), tamaño textura Some((786, 646)), historial 1
D oculta+bloqueada en selección: oculta intacta true bloqueada intacta true visible movida true; textura durante (2, 5254) tras soltar (2, 5254)
```

- **Deshacer durante un gesto (B)**: correcto. `undo` cancela el gesto, confirma el cambio parcial y lo
  deshace. El arrastre que sigue no edita nada. La textura coincide exactamente con el render completo.
- **Cambiar el tamaño de la ventana a media operación (C)**: correcto. El tamaño forma parte de la clave
  de la caché, así que se reconstruye y la textura pasa a 786×646.
- **Ocultas y bloqueadas (D)**: correcto. `draw_layers` filtra `visible`, y el tramo central se repinta en
  cada frame, así que las formas bloqueadas no se mueven.
- **Ventana del zoom con rueda**: termina. El desplazamiento suave de egui sigue emitiendo deltas unos
  0,15 s y el re-rasterizado llega unos 130 ms después del último. A partir de ahí `repaint_delay` vale
  `MAX`.

## Observaciones menores pendientes (no bloquean)

- **R1 — menor.** Al soltar un mover o escalar **no** se vuelve a rasterizar todo. Se queda en pantalla la
  textura compuesta. Tampoco se libera `layer_cache`, es decir, dos pixmaps del tamaño del lienzo (unos
  2,9 MB cada uno a 1x), hasta el siguiente re-rasterizado fuera de gesto.
  - Evidencia: con `frame2`, «tras soltar renders 0» en los cuatro casos. En el escenario A, la textura
    difiere del render completo hasta en 2 niveles en 18 836 bytes.
  - Visualmente no se nota. Pero contradice D12.3 («al terminar el gesto se vuelve a rasterizar
    completo») y, en rigor, lo que se ve no coincide píxel a píxel con lo que se exporta (D2).
  - Arreglo de una línea: en `finish_gesture` (`canvas.rs:615`), cuando el gesto era `Move` o `Resize`,
    poner `app.canvas.key = None` y `app.canvas.layer_cache = None`.
- **R2 — menor.** D12.3 dice que la diferencia es «como mucho 2 niveles». Con 1000 formas aleatorias con
  antialiasing compuestas por capas, mi medición da un máximo de **3**: `composicion vs completo (1000
  formas AA): max diff 3`, en `frame2`. Conviene corregir la cifra, o desaparece con R1.
- **R3 — menor, decisión de diseño.** Durante el paneo, las zonas que entran en la vista quedan vacías hasta
  soltar. Durante el zoom con rueda, la textura se escala con `NEAREST` y se ve pixelada unos 130 ms. Las
  dos cosas están documentadas en D12.2 y en el README, y son aceptables.
