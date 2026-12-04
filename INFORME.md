# INFORME — Trazo 0.1.0

Fecha: 2026-12-04. Entorno de verificación: contenedor Linux x86_64, 4 núcleos, sin
GPU (Mesa llvmpipe), Xvfb, Rust 1.97.0.

## Qué funciona (con evidencia)

Cada punto del alcance tiene al menos una prueba automatizada o una ejecución real.
Comandos ejecutados por el coordinador sobre el commit final:

### 1. Pruebas: 151 pasadas, 0 fallidas, 0 ignoradas

```
$ cargo test
unittests src/lib.rs     ok. 84 passed; 0 failed
tests/camera.rs          ok.  5 passed; 0 failed
tests/export.rs          ok. 12 passed; 0 failed
tests/geometry.rs        ok.  8 passed; 0 failed
tests/hit_testing.rs     ok. 12 passed; 0 failed
tests/serialization.rs   ok. 10 passed; 0 failed
tests/smoke.rs           ok.  3 passed; 0 failed
tests/transforms.rs      ok. 12 passed; 0 failed
tests/undo_redo.rs       ok.  5 passed; 0 failed
$ cargo clippy --all-targets   → 0 warnings
```

| Requisito | Dónde se prueba |
|---|---|
| Paneo (Espacio+arrastrar) y zoom con rueda anclado al cursor | `tests/camera.rs` (propiedad: el punto del mundo bajo el cursor no se mueve, muchos puntos y factores); `src/app/tests.rs` (`pan_and_wheel_defer_rasterization`) |
| Rectángulo, elipse, línea, ruta Bézier | `src/app/tests.rs` (creación con eventos de puntero sintéticos); `tests/geometry.rs` (Bézier: extremos, bbox, aplanado) |
| Selección simple/múltiple, mover, escalar con tiradores, eliminar, duplicar | `tests/hit_testing.rs`, `tests/transforms.rs` (8 tiradores, proporción, volteo), `src/app/tests.rs` (marquesina, Mayús+clic, `resize_ignores_hidden_selected_shapes`) |
| Capas: orden z, ocultar, bloquear, renombrar | `tests/transforms.rs` (z con selección no contigua), `src/app/tests.rs` (panel de capas, renombrado con Enter/Esc) |
| Propiedades: posición, tamaño, relleno, trazo | `src/app/tests.rs` (`tab_between_fields_is_one_entry_per_field` y otras), `tests/transforms.rs` (`set_position`/`set_size`) |
| Deshacer/rehacer para toda edición | `tests/undo_redo.rs` (propiedad: 20 semillas × 30–89 operaciones aleatorias; deshacer N devuelve el original, rehacer N el final); `src/app/tests.rs` (un gesto = una entrada). El Supervisor auditó todas las rutas de mutación de la UI (`docs/revision-supervisor.md`) |
| JSON propio con `schema_version` | `tests/serialization.rs` (ida y vuelta, versión ausente/0/futura/no entera, JSON corrupto, ids duplicados o enormes, fixture escrito a mano) |
| Exportar SVG y PNG | `tests/export.rs` (XML bien formado, escape, PNG decodificado con color correcto en 1x y 2x) |
| Prueba de humo: abrir la app y exportar | `tests/smoke.rs`: lanza el binario real bajo Xvfb, comprueba `SMOKE OK`, SVG válido con `<rect>/<ellipse>/<line>/<path>`, PNG del tamaño de la mesa y captura de 1280×800; caso negativo con `schema_version: 999` → `SMOKE FAIL`, código ≠ 0 |

### 2. Binario release y prueba de humo con ese binario

```
$ cargo build --release
$ ls -l target/release/trazo
-rwxr-xr-x  9054928  target/release/trazo
$ xvfb-run -a -s "-screen 0 1280x800x24" /usr/bin/time -f "RSS_KB=%M EXIT=%x T=%es" \
    target/release/trazo --smoke <dir>
SMOKE OK svg=1014 png=18426 screenshot=1280x800
RSS_KB=133428 EXIT=0 T=0.23s
$ file <dir>/*
screenshot.png: PNG image data, 1280 x 800, 8-bit/color RGBA
smoke.png:      PNG image data, 800 x 600, 8-bit/color RGBA
smoke.svg:      SVG Scalable Vector Graphics image
$ ldd dist/trazo-linux-x86_64   → solo libc, libm, libgcc_s (OpenGL/X11 se cargan en tiempo de ejecución)
```

**Comprobación independiente del SVG**: el `smoke.svg` exportado se abrió en
Chromium (Playwright), que encontró 6 elementos. Su captura
(`docs/ejemplo-export-svg-en-chromium.png`) coincide visualmente con el PNG que
rasteriza Trazo (`docs/ejemplo-export.png`). Los archivos exportados están en
`docs/ejemplo-export.svg` y `docs/ejemplo-export.png`.

**Captura de la app real**: `docs/captura.png`, tomada por la propia app en modo humo
bajo Xvfb.

### 3. Rendimiento (medido por el Supervisor, `docs/revision-supervisor.md`)

| Métrica | Valor |
|---|---|
| Binario release (strip, LTO thin) | 9,09 MB |
| RSS máximo | ~133 MB (casi todo de Mesa llvmpipe) |
| CPU en reposo | 0 ticks en 3 s; 0 tras zoom, paneo y arrastre (sin repintado periódico) |
| Hilos | 10, ninguno de Trazo: el principal y 9 de Mesa |
| Frame durante zoom/paneo, 1000 y 5000 formas | ~0,2 ms |
| Frame al mover/escalar, 1000 formas | 2,7–4,6 ms |
| Frame al mover/escalar, 5000 formas | 3,4–5,3 ms |
| Rasterizado completo, 1000 formas | ~60 ms |
| Rasterizado completo, 5000 formas | ~300 ms |
| Procesos en segundo plano | ninguno |
| Red, servidores, wasm | no se usan |

Holgado para un equipo de 8 GB de RAM.

## Tanda 2: grupos, portapapeles, alinear y distribuir

Comandos ejecutados sobre el commit final de la tanda (Linux, Xvfb):

```
$ cargo test
unittests src/lib.rs     test result: ok. 122 passed; 0 failed
tests/camera.rs          test result: ok. 5 passed; 0 failed
tests/export.rs          test result: ok. 12 passed; 0 failed
tests/geometry.rs        test result: ok. 8 passed; 0 failed
tests/hit_testing.rs     test result: ok. 12 passed; 0 failed
tests/serialization.rs   test result: ok. 12 passed; 0 failed
tests/smoke.rs           test result: ok. 3 passed; 0 failed
tests/transforms.rs      test result: ok. 12 passed; 0 failed
tests/undo_redo.rs       test result: ok. 5 passed; 0 failed
(src/main.rs y doc-tests: 0 pruebas)
$ cargo clippy --all-targets                                          → 0 avisos
$ cargo clippy --all-targets --features portapapeles-sistema          → 0 avisos
$ xvfb-run -a -s "-screen 0 1280x800x24" cargo run --release -- --capturas docs/capturas
CAPTURAS OK 01-vista-general.png ... 13-grupo-seleccionado.png ... 14-menu-objeto.png
```

Prueba de humo con el binario real (verificada por el Evaluador):
`SMOKE OK svg=1014 png=18426 screenshot=1280x800`.

Total de pruebas: **191 pasadas, 0 fallidas** (antes de la tanda, 151).

- **Grupos** (D14): `schema_version` 2 con migración desde 1 (`tests/fixtures/ejemplo-v1.trazo.json`).
- **Portapapeles** (D15): interno; el del sistema es la feature opcional `portapapeles-sistema`.
- **Alinear y distribuir** (D16): menú «Objeto».

## Tanda 3: completar la primera versión (en curso)

Comandos ejecutados tras cada punto (Linux, Xvfb); el detalle de cada decisión está en
`DECISIONES.md` (D17 en adelante) y el avance en `docs/tanda3/estado.md`.

- **Punto 1, pegar en el mismo sitio (D17)**: `cargo test` → 194 pasadas, 0 fallidas
  (191 + 3 de interfaz); `cargo clippy --all-targets` → 0 avisos;
  `--capturas` → `CAPTURAS OK ... 15-menu-editar-pegar-en-sitio.png`.
- **Punto 2, voltear (D18)**: `cargo test` → 202 pasadas, 0 fallidas (+4 en `ops`,
  +4 de interfaz); `cargo clippy --all-targets` → 0 avisos; `--capturas` → `CAPTURAS OK
  ... 16-voltear-horizontal.png` (`14-menu-objeto.png` regenerada con las dos entradas
  nuevas). Corrección del Supervisor (voltear y girar solo actúan sobre formas visibles
  y desbloqueadas): +1 prueba en `ops` y +1 de interfaz; total tras ella: 223 pasadas,
  0 fallidas, `clippy` 0 avisos.
- **Punto 3, búsqueda de capas (D19)**: `cargo test` → 207 pasadas, 0 fallidas (+5 de
  interfaz); `cargo clippy --all-targets` → 0 avisos; `--capturas` → `CAPTURAS OK ...
  17-busqueda-de-capas.png`. Todas las capturas se regeneraron porque el panel Capas
  tiene ahora el campo de búsqueda.
- **Punto 4, rotación (D20)**: `cargo test` → 221 pasadas, 0 fallidas (+7 en `ops`, +7 de
  interfaz); `cargo clippy --all-targets` → 0 avisos; `--capturas` → `CAPTURAS OK ...
  18-giro-con-tirador.png` (en a59ea03 solo cambiaron `14-menu-objeto.png`, regenerada, y la
  nueva `18-giro-con-tirador.png`).
- **Punto 5, rejilla y ajuste (D21)**: `cargo test` → 235 pasadas, 0 fallidas, 1 ignorada (la medición);
  `cargo clippy --all-targets` → 0 avisos; `--capturas` → `CAPTURAS OK ...
  19-menu-ver-rejilla.png` (todas las capturas se regeneraron porque la barra de menús
  tiene «Ver»). Medición (`cargo test --release -- --ignored --nocapture
  grid_frame_time`, 1000 formas, frame con teselado, sin GPU): 0,146 ms sin rejilla y
  0,155 ms con ella; es decir, ~0,01 ms más, del orden de los 0,2 ms de zoom/paneo de la
  tabla de rendimiento. No incluye el rasterizado de egui en pantalla.
- **Punto 6, reglas y guías (D22, D23)**: `cargo test` → 255 pasadas, 0 fallidas, 1 ignorada
  (la medición); `cargo clippy --all-targets` → 0 avisos; `--capturas` → `CAPTURAS OK ...
  20-reglas-y-guias.png` (se regeneraron `19-menu-ver-rejilla.png`, que ahora tiene las
  entradas de reglas y guías, y la nueva 20). Esquema 3 con fixture v2 y migración.

## Tanda 4: funciones de la segunda fase (en curso)

- **Punto 1, opciones de trazo (D24)**: `cargo test` → 269 pasadas, 0 fallidas, 2
  ignoradas (las mediciones); `cargo clippy --all-targets` → 0 avisos; `--capturas` →
  `CAPTURAS OK ... 21-opciones-de-trazo.png` (el panel Propiedades tiene filas nuevas:
  cambian las capturas con una forma seleccionada, solo en esa zona; `08-zoom.png` se dejó
  como estaba); `--smoke` → `SMOKE OK`. Esquema 4 con fixture v3. Los documentos
  existentes se rasterizan idénticos byte a byte (`existing_documents_render_byte_identical`).
  Medición de 1000 elipses (rasterizado completo, release): 21,1 ms continuo, 22,9 ms
  discontinuo, 38,1 ms punteado. Alineación dentro/fuera: pendiente, sin control.

## Qué no está implementado

Está listado en `README.md` → «No implementado». Lo principal:
- Editar los nodos de una ruta ya creada.
- Texto.
- Degradados y efectos.
- Opciones de trazo (discontinuo, extremos, uniones).
- Operaciones booleanas.
- Importar SVG.
- Selector de archivos nativo: se usa un diálogo propio con un campo de ruta.
- Varios documentos.
- Autoguardado.

Fuera de alcance: colaboración, componentes, auto-layout, plugins, texto avanzado y
nube. En la interfaz no hay botones para nada de esto.

## Decisiones principales (detalle en `DECISIONES.md`)

- **D1** eframe/egui 0.38 con backend glow, no Slint ni wgpu. Las APIs se
  verificaron en el código fuente; ojo: en 0.38 el método obligatorio de `App` es
  `ui`, no `update`.
- **D2** Un solo rasterizador (tiny-skia) para el lienzo y el PNG: lo que se ve es
  lo que se exporta. egui solo rellena polígonos convexos.
- **D3–D5**:
  - serde/serde_json para el formato de archivo.
  - SVG escrito a mano.
  - Sin `rfd`, para no depender de GTK ni del portal XDG.
- **D6** Deshacer y rehacer guardando copias completas del documento, con un
  límite de 200.
- **D10–D12** Semántica del núcleo, decisiones de la interfaz y optimizaciones del
  lienzo.
- Hay 4 dependencias directas y ~160 crates en total, casi todos de eframe/winit.

## Proceso y equipo

| Rol | Trabajo | Resultado |
|---|---|---|
| Desarrollador | Fases 1–7, correcciones F1–F3, B1, I1, M1–M6 y R1 | Mayoría de los 25 commits del repositorio |
| Evaluador | 67 pruebas de integración y prueba de humo automatizada | Encontró 5 fallos reales: `cubic_bbox` inestable, preferencia de tiradores, pánico con id u64::MAX, pánico con `next_id` u64::MAX y caracteres no válidos en XML. Todos corregidos, con prueba de regresión |
| Supervisor | 1.ª revisión | **DEVUELTO** (README sin «No implementado»; lienzo lento con 1000+ formas) |
| Supervisor | Re-revisión, midiendo de nuevo | **APROBADO** (observaciones R1–R3; R1 corregido después) |

Informes en `docs/evaluacion-nucleo.md` y `docs/revision-supervisor.md`.

## Limitaciones conocidas

1. **Pánico de winit bajo Xvfb.** Ocurrió en 1 de ~90 arranques y al cerrar bajo
   Xvfb, en winit 0.30.13 (`x11/window.rs`, `unwrap` sobre `BadWindow`). Lo provoca
   egui-winit, que consulta la posición de la ventana en cada frame; el código de
   Trazo no la pide. Mitigación:
   - El modo de humo termina con `process::exit` tras escribir sus resultados.
   - La prueba de humo reintenta una vez solo ante esa firma exacta.
   - En cierres normales no se reprodujo (8 de 8 limpios).
2. **Re-rasterizados completos.** Al soltar un paneo o un zoom, al cambiar un color
   o al deshacer, cuestan ~60 ms con 1000 formas y ~300 ms con 5000 sin GPU. El
   límite práctico de fluidez son unas 1000 formas.
3. **Paneo y zoom.** Durante el paneo, las zonas que entran en la vista se ven
   vacías hasta soltar. Durante el zoom con rueda, la textura se ve pixelada unos
   120 ms.
4. **Memoria del historial.** Cada entrada es una copia completa del documento: con
   5000 formas, el historial lleno ocupa ~134 MB.
5. **Requisitos del sistema en Linux.** OpenGL (Mesa), `libxkbcommon-x11-0` y
   `libegl1`. En este contenedor hubo que instalarlos con apt para la prueba de
   humo.
6. **Plataformas.** Solo se ha probado en Linux/X11 (Xvfb). Wayland, Windows y
   macOS no se han verificado.
7. **Plugins.** Los plugins ECC, PONYTAIL y GRAPHIFY que se pidieron no existen en
   la cuenta ni en el catálogo; se trabajó sin ellos (D9).

## Entrega

- Repositorio: la raíz del repositorio (git, rama `master`).
- Documentación: `README.md`, `PLAN.md`, `DECISIONES.md`, `INFORME.md`, `CONTINUAR_CON_IA.md`.
- Licencia: MIT (`LICENSE`).
- Binario release: `dist/trazo-linux-x86_64`, con su SHA-256 en
  `dist/SHA256SUMS`.
- Ejemplo: `ejemplos/demo.trazo.json`. Es un documento de ejemplo y está marcado
  como tal.
