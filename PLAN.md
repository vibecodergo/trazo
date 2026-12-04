# PLAN — Trazo

Editor vectorial de escritorio en Rust (eframe/egui + tiny-skia). Cada fase debe
compilar, pasar sus pruebas (`cargo test`) y dejar `cargo run` ejecutable.

## Arquitectura

```
src/
  lib.rs          re-exporta módulos (todo lo testeable vive en la lib)
  geom.rs         Vec2/Rect/Affine mínimos, aplanado de Bézier, distancia a segmento
  model.rs        Color, Style, ShapeKind (Rect, Ellipse, Line, Path), Shape, Document
  hit.rs          hit-testing (punto→forma, rectángulo de selección, tiradores)
  ops.rs          operaciones puras sobre Document (mover, escalar, borrar, duplicar, z-order…)
  history.rs      deshacer/rehacer por instantáneas del Document
  io.rs           JSON propio con schema_version (guardar/abrir/validar)
  export_svg.rs   Document → SVG (String)
  render.rs       Document → tiny_skia::Pixmap (lo usan el lienzo y el PNG)
  export_png.rs   render + encode PNG
  view.rs         cámara: paneo y zoom centrado en cursor (mundo↔pantalla)
  app/            UI egui: lienzo, herramientas, panel de capas, propiedades, iconos dibujados
  main.rs         arranque; modo `--smoke` para la prueba de humo
tests/            pruebas de integración (serialización, undo, export, humo)
```

## Fases

| # | Entregable | Prueba que lo demuestra |
|---|------------|-------------------------|
| 0 | Esqueleto cargo, deps verificadas, docs base | `cargo build` |
| 1 | `geom`, `model`, `view` (cámara) | unitarias: transformaciones mundo↔pantalla, zoom anclado al cursor, bbox, Bézier |
| 2 | `hit`, `ops` | unitarias: hit-testing por forma, marquesina, tiradores, escalar, duplicar, z-order |
| 3 | `history`, `io` | unitarias: undo/redo, límite de historial, ida y vuelta JSON, rechazo de schema_version desconocido |
| 4 | `render`, `export_svg`, `export_png` | unitarias: SVG contiene elementos esperados; PNG decodificable con píxeles del color esperado |
| 5 | UI: lienzo con paneo/zoom, herramientas de formas y ruta Bézier, selección/mover/escalar | prueba de humo + captura |
| 6 | Panel de capas (z, ocultar, bloquear, renombrar) y propiedades | pruebas de `ops` + captura |
| 7 | Atajos, guardar/abrir/exportar desde la UI, README | humo: abre app, carga ejemplo, exporta SVG+PNG, captura |
| 8 | Revisión del supervisor, corrección, build release, INFORME.md | `cargo test`, `cargo build --release`, tamaño del binario |

## Roles

- **Desarrollador** (subagente): implementa las fases.
- **Evaluador** (subagente): escribe/ejecuta pruebas y reporta fallos con evidencia.
- **Supervisor** (subagente): revisa alcance, rendimiento y regresiones; aprueba o devuelve.
- Coordinación (agente principal): reparte trabajo, integra, documenta.
