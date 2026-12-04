# Evaluación del núcleo: pruebas de integración

Evaluador: pruebas de integración contra la API pública de la librería `trazo`
(`geom`, `view`, `hit`, `ops`, `history`, `io`, `render`, `export_svg`, `export_png`).
No se modificó nada en `src/`. No se añadieron dependencias: el generador
pseudoaleatorio es un xorshift64* propio (`tests/common/mod.rs`) y la comparación
de documentos usa `Document: PartialEq` (ya existe) y `io::to_json`.

Estado del repositorio al ejecutar: HEAD `d0f71a2` (incluye el commit `dbaa6b9`,
«cubic_bbox numéricamente estable y preferencia por esquinas en hit_handle»).
Toolchain: rustc 1.97.0.

## Pruebas por archivo

| Archivo | Pruebas | Pasan | Ignoradas (bug abierto) | Qué cubren |
|---|---:|---:|---:|---|
| `tests/geometry.rs` | 8 | 8 | 0 | Extremos de Bézier exactos; el bbox contiene 257 muestras en 2000 cúbicas aleatorias; cúbicas casi cuadráticas (5 casos fijos y 3000 aleatorias); el aplanado respeta la tolerancia (300 cúbicas con 4 tolerancias); tolerancias inválidas; `dist_point_segment` degenerado y casi degenerado; `Rect` normalizado |
| `tests/camera.rs` | 5 | 5 | 0 | Ida y vuelta mundo↔pantalla (1000 casos); `zoom_at` deja fijo el punto bajo el cursor (2000 casos con factores pequeños, grandes y aleatorios); límites de zoom y factores inválidos (0, negativo, NaN, ±inf); paneo; `fit` (500 casos, centrado, dentro del margen y tocándolo; mundo degenerado) |
| `tests/hit_testing.rs` | 12 | 12 | 0 | Rect, Ellipse, Line y Path con relleno o solo trazo; línea nunca rellena; ruta abierta con relleno (D10.2); puntos sobre la curva; muesca de una U cóncava cerrada y abierta; formas ocultas y bloqueadas; orden z; marquesina (inversa, línea de alto 0, oculta); 8 tiradores; empate esquina/lado; cima de un arco casi simétrico |
| `tests/transforms.rs` | 12 | 12 | 0 | translate en los 4 tipos; scale_to_bounds (min exacto y max a menos de 1e-3 en 2000 casos, curvas, eje de tamaño 0, grosor no escalado); resize_with_handle en los 8 tiradores, con y sin keep_ratio, con volteo (2000 casos aleatorios, ancla fija y resultado normalizado); duplicate (ids, posición z, nombre, bloqueadas); delete; orden z con selección no contigua y propiedad de permutación; set_position y set_size; bloqueadas |
| `tests/serialization.rs` | 10 | 8 | 2 | Ida y vuelta con los 4 tipos y alfa 0, 1, 128 y 200; f32 extremos en fichero; schema_version ausente, null, futura, u64::MAX, 0, 1.5, 1.0, -1, "1", [1] y true; JSON corrupto (9 variantes) y estructura inválida; ids duplicados y 0; reparación de next_id; fichero inexistente o directorio; fixture escrito a mano; ids o next_id iguales a u64::MAX |
| `tests/undo_redo.rs` | 5 | 5 | 0 | Secuencias record/undo/redo; redo se vacía tras un record nuevo; límite (1, 2 y 7); deshacer más allá del inicio devuelve false; propiedad: 20 semillas × 30–89 operaciones aleatorias que cubren todas las de `ops`; deshacer N devuelve el original y rehacer N el final, comparando con `PartialEq` y `to_json` |
| `tests/export.rs` | 12 | 11 | 1 | SVG bien formado (comprobador propio: etiquetas balanceadas, comillas, entidades, atributos repetidos, una sola raíz, caracteres XML 1.0); escape de nombres maliciosos (inyección de `<script>`, comillas, doble escape, caracteres de control y emoji); viewBox; formas ocultas omitidas; PNG: firma, decodificación con `tiny_skia::Pixmap::decode_png` (existe en `tiny-skia-0.12.0/src/pixmap.rs:76`), tamaño, color en el centro del rectángulo y en el fondo, escala 2x y 0.55, mezcla alfa, fondo transparente, solo trazo, línea; coincidencia entre píxel pintado y hit-test en una U abierta |
| **Total** | **64** | **61** | **3** | |

Fixture: `tests/fixtures/ejemplo.trazo.json` está escrito a mano. Incluye un
rectángulo invertido, un next_id bajo (2, cuando el id máximo es 7), campos
omitidos (`name`, `visible`, `locked`, `c_in`, `c_out`), números enteros en lugar
de flotantes, un hex en mayúsculas y orden de ids no monótono. Carga, se repara
(`next_id` = 8 y el rectángulo queda normalizado) y hace la ida y vuelta.

## Resultado de `cargo test` (salida real, resumida)

```
Running unittests src/lib.rs      test result: ok. 77 passed; 0 failed; 0 ignored
Running unittests src/main.rs     test result: ok. 0 passed; 0 failed; 0 ignored
Running tests/camera.rs           test result: ok. 5 passed; 0 failed; 0 ignored
Running tests/export.rs           test result: ok. 11 passed; 0 failed; 1 ignored
Running tests/geometry.rs         test result: ok. 8 passed; 0 failed; 0 ignored
Running tests/hit_testing.rs      test result: ok. 12 passed; 0 failed; 0 ignored
Running tests/serialization.rs    test result: ok. 8 passed; 0 failed; 2 ignored
Running tests/transforms.rs       test result: ok. 12 passed; 0 failed; 0 ignored
Running tests/undo_redo.rs        test result: ok. 5 passed; 0 failed; 0 ignored
Doc-tests trazo                   test result: ok. 0 passed; 0 failed; 0 ignored
```

Las 3 pruebas ignoradas fallan al ejecutarlas con `cargo test -- --ignored`. Cada
una documenta un fallo real que sigue abierto (ver abajo). No hay avisos de
compilación en `tests/`.

## FALLOS

### Abiertos (pruebas marcadas `#[ignore = "BUG: ..."]`)

**F1. Desbordamiento de u64 al reparar `next_id` cuando un id vale u64::MAX: pánico al abrir el fichero**
- Prueba: `tests/serialization.rs::huge_shape_id_does_not_panic`
- Entrada: el documento de muestra con `"id": 18446744073709551615` en una forma (JSON válido, u64 válido).
- Esperado: `from_json` devuelve `Ok` o `Err(InvalidDocument)` sin entrar en pánico.
- Obtenido: `panicked at src/io.rs:136:23` (attempt to add with overflow). La app de depuración se cae al abrir el fichero. En release (sin comprobación de desbordamiento), `max_id + 1` vuelve a 0 y `.max(1)` deja `next_id = 1`. La siguiente forma recibiría el id 1, que ya existe: ids duplicados en silencio. Esto último sale del análisis del código; no se ejecutó en release.
- Sospechoso: `src/io.rs:136` `doc.next_id = max_id + 1;`. Arreglo sugerido: rechazar ids ≥ algún tope razonable (p. ej. 2^53, que además es el límite seguro de los enteros de JSON) o usar `checked_add` y devolver `InvalidDocument`.

**F2. `next_id = u64::MAX` se acepta al cargar y `Document::alloc_id` desborda al añadir**
- Prueba: `tests/serialization.rs::huge_next_id_then_add_does_not_panic`
- Entrada: el documento de muestra con `"next_id": 18446744073709551615`, seguido de dos `doc.add(...)`.
- Esperado: o se rechaza al cargar, o las dos formas añadidas reciben ids distintos sin pánico.
- Obtenido: la carga es correcta, pero el primer `add` entra en pánico en `src/model.rs:307:24` (attempt to add with overflow). En release el siguiente id daría la vuelta a 1 y se repetiría.
- Sospechoso: `src/model.rs:307` `self.next_id = id + 1;` y `src/io.rs::validate_and_repair`, que no acota `next_id`.

**F3. `escape_xml` deja pasar caracteres que no son válidos en XML 1.0 (U+FFFE y U+FFFF)**
- Prueba: `tests/export.rs::svg_escapes_non_xml_chars`
- Entrada: una forma con el nombre `"a\u{FFFE}b\u{FFFF}c"`, exportada con `to_svg`.
- Esperado: un SVG bien formado; esos caracteres se omiten, igual que ya se hace con los controles < 0x20.
- Obtenido: `Err("carácter no permitido en XML 1.0: U+FFFE")` en el comprobador. Un parser XML estricto rechazaría el SVG.
- Sospechoso: `src/export_svg.rs:17`. Solo filtra `< 0x20`; también debería filtrar `U+FFFE` y `U+FFFF`. Gravedad baja: el nombre tiene que contener esos caracteres.

### Encontrados y ya corregidos por el Desarrollador (quedan como pruebas de regresión)

Estos dos fallos se detectaron contra el commit `9a0fd6a`. Mientras se escribían
las pruebas, el Desarrollador publicó `dbaa6b9`, que corrige ambos. Ahora las
pruebas pasan y se dejan sin `#[ignore]` como regresión.

**R1. `cubic_bbox` perdía extremos cuando el coeficiente cúbico era diminuto**
- Pruebas: `geometry.rs::bezier_bbox_near_quadratic_contains_samples`, `geometry.rs::bezier_bbox_near_quadratic_random` y `hit_testing.rs::near_symmetric_arch_top_is_hittable`.
- Entrada: la cúbica (0,0), (0,100), (100,100), (100, 1e-4), es decir, un arco casi simétrico como el que puede salir tras escalar.
- Esperado: un bbox con `max.y` ≥ 75 (la cima está en (50, 75.000015)).
- Obtenido en `9a0fd6a`: `max.y = 74.464836`. Con eps de 1e-5 o menos, la raíz se perdía del todo por la cancelación `-b - sqrt(disc)` en f32. El bbox erróneo afecta a la marquesina, a los tiradores y al descarte rápido del hit-test (`hit.rs`, `bounds().expand(...)`).
- Ubicación original: `src/geom.rs` (fórmula cuadrática ingenua y umbral absoluto `1e-9`). Corregido en `dbaa6b9`: f64, fórmula estable y umbral relativo.

**R2. `hit_handle` no daba preferencia a las esquinas en caso de empate, al contrario de lo que dice su documentación**
- Prueba: `hit_testing.rs::handles_tie_prefers_corners`.
- Entrada: bbox (0,0)–(10,10), tolerancia 3. Puntos (7.5, 0), (10, 7.5) y (2.5, 10).
- Esperado: TopRight, BottomRight y BottomLeft.
- Obtenido en `9a0fd6a`, según el análisis del código: Top, Right y Bottom. La comparación estricta `d < bd` hacía ganar al primero en `Handle::ALL`. No se reejecutó sobre `9a0fd6a`.
- Corregido en `dbaa6b9`.

## Observaciones (no son fallos según D10; sin prueba que falle)

1. **`resize_with_handle` con keep_ratio en esquinas**: el comentario dice «manda el eje con mayor cambio relativo», pero el código usa `max(|dx|/ow, |dy|/oh)`, es decir, la escala mayor. Al encoger en ambos ejes manda el eje que menos cambia. Es un comportamiento habitual en editores (el cursor queda dentro de la caja), pero conviene alinear comentario y código (`src/ops.rs`, `resize_with_handle`).
2. **Mensaje de error engañoso**: con `schema_version` 1.5, -1 o "1" se devuelve `IoError::MissingVersion`, cuyo texto dice «el archivo no indica schema_version». Rechazarlo es correcto; el mensaje debería decir «no es un entero válido».
3. **`next_id` es obligatorio en el JSON**: un fichero escrito a mano sin `next_id` se rechaza con `InvalidDocument`. D10.8 habla de «reparar next_id», pero solo se repara si está presente. Se podría añadir `#[serde(default)]`, porque la reparación ya calcula el valor.
4. **Ruta de un solo nodo**: según el análisis del código, `hit.rs::outline_polyline` la convierte en un punto seleccionable, pero `render` y `export_svg` no dibujan nada (`path_segments` vacío). Es una forma invisible pero seleccionable, contraria al espíritu de D10.2 («lo que se ve, exporta y selecciona coincide»). No hay prueba.
5. `scale_to_bounds` mapea la esquina `min` exactamente. La esquina `max` tiene un error de unos pocos ulp (peor caso < 1e-3 en 2000 casos aleatorios), porque `n_min + (v-o_min)*(n_len/o_len)` no es exacto en f32. No afecta en la práctica.

## Cómo reproducir

```
cargo test --tests                    # todo (61 pasan, 3 ignoradas)
cargo test --tests -- --ignored       # solo los fallos abiertos (3 fallan)
```
