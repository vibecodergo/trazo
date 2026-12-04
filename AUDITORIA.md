# Auditoría de funciones (tanda 3)

Estado comprobado **en el código y en las pruebas**, no en la documentación.
Base: commit `99e378b`. `cargo test` = 191 pruebas en verde (122 lib + 69 de integración,
3 de ellas de humo con Xvfb) una vez instalada `libxkbcommon-x11-0`, requisito ya
documentado; `cargo clippy --all-targets` sin avisos.

Leyenda: **Implementada** (código + prueba) · **Parcial** (se dice qué falta) ·
**No implementada** · **Fuera de alcance**.

La columna «Después» se rellena al cerrar cada función, con el commit y las pruebas.

## F1. Selección, organización y precisión

| Función | Antes | Evidencia / qué falta | Después |
|---|---|---|---|
| Agrupar, desagrupar, selección como unidad | Implementada | `ops::group/ungroup/expand_to_groups`; `app::tests::ctrl_g_groups_and_undo_redo_is_one_entry`, `click_on_member_selects_whole_group_and_drag_moves_it` | Implementada (sin cambios) |
| Copiar, cortar, pegar | Implementada | `ops::copy_shapes/paste`, `Action::Copy/Cut/Paste`; `copy_paste_creates_shifted_copies_with_one_entry_each`, `cut_is_one_entry_and_undo_restores` | Implementada (sin cambios) |
| Pegar en el mismo sitio | Parcial | Pegar usa la misma posición solo si está libre; si hay una copia idéntica desplaza +10. Falta una orden explícita que pegue siempre en la posición original | **Implementada** (959674f): `Action::PasteInPlace`, Ctrl+Mayús+V; `paste_in_place_*` |
| Copiar como SVG | Implementada | `export_svg::selection_svg` + `ctx.copy_text`; portapapeles del sistema solo con la feature `portapapeles-sistema` (D15) | Implementada (sin cambios) |
| Alinear y distribuir | Implementada | `ops::align/distribute`; `align_is_one_history_entry_and_undoes` y pruebas de `ops` | Implementada (sin cambios) |
| Guías | No implementada | No hay modelo ni dibujo de guías | **Implementada** (9238ccc, a9dcc87): `Document.guides`, esquema 3, `edit_guides`; pruebas `drag_from_*_ruler_*`, `moving_a_guide_*`, `exports_ignore_guides`, `v2_fixture_opens_and_migrates_without_guides` |
| Reglas | No implementada | — | **Implementada** (a9dcc87): `paint_rulers`, `ruler_step`, Ctrl+K; `ruler_step_adapts_to_zoom`, `rulers_do_not_shift_world_coordinates` |
| Rejilla | No implementada | — | **Implementada** (25db5cc) para la rejilla: `GridSettings`, `geom::snap_*`, `paint_grid`; pruebas `grid_*`, `snap_*`, `*_with_snap_*`. El ajuste a guías depende del punto 6 |
| Ajuste (snap) al mover y escalar | No implementada | Solo Shift restringe al crear (`canvas::constrain`) | **Implementada** (25db5cc, a9dcc87): rejilla y guías al crear, mover y escalar, Alt lo suspende; `geom::snap_*`, `*_with_snap_*`, `snap_to_guides_for_create_move_and_resize` |
| Rotación con Shift (15°) | No implementada | Sin rotación en el modelo ni en la interfaz | **Implementada** (a59ea03): `ops::rotate`, `ops::rotation_angle`, `rotate_handle_*`, `rotate90_shortcuts_menu_actions_and_undo` |
| Voltear horizontal y vertical | No implementada | Solo un escalado negativo se normaliza (`scale_flip_normalizes_rect`); no hay orden de voltear | **Implementada** (85afbd1, b52a8d1): `ops::flip`, `flip_*`, `flip_ignores_hidden_shapes_and_needs_a_visible_one` |
| Bloquear y ocultar | Implementada | `ops::set_visible/set_locked`; `layers_toggle_visibility_and_lock_with_undo` | Implementada (sin cambios) |
| Búsqueda de capas por nombre | No implementada | El panel Capas no tiene filtro | **Implementada** (fbf9cee): filtro en `panels.rs`; `layer_search_*`, `shortcuts_ignored_while_search_field_has_focus` |

## F2. Edición vectorial

| Función | Antes | Evidencia / qué falta |
|---|---|---|
| Editar nodos (mover puntos y manijas, añadir, borrar) | No implementada | `PathNode` guarda `c_in/c_out` pero no hay herramienta ni `ops` de nodos |
| Trazo discontinuo, extremos, uniones, alineación | No implementada | `Style` solo tiene `fill`, `stroke`, `stroke_width` |
| Booleanas (unir, restar, intersecar, excluir) | No implementada | — |
| Lápiz a mano alzada | No implementada | Solo la pluma Bézier por clics (`Tool::Pen`) |
| Máscaras de recorte | No implementada | — |
| Importar SVG simple | No implementada | Solo se abre `.trazo.json` |

## F3. Estilo y efectos

| Función | Antes | Evidencia / qué falta |
|---|---|---|
| Relleno y trazo sólidos | Implementada | `Style.fill/stroke: Option<Color>` con alfa; pruebas de render y export |
| Degradado lineal y radial | No implementada | — |
| Relleno de imagen | No implementada | — |
| Opacidad por objeto | No implementada | Solo el alfa del color |
| Modos de fusión | No implementada | — |
| Sombra y desenfoque | No implementada | — |
| Estilos guardados de color y de efecto | No implementada | — |

## F4. Texto y marcos

| Función | Antes | Evidencia / qué falta |
|---|---|---|
| Texto (fuente del sistema, tamaño, peso, alineación, interlineado, color) | No implementada | No hay `ShapeKind::Text` ni rasterizador de fuentes |
| Estilos de texto guardados | No implementada | — |
| Marcos (artboards) con recorte | Parcial | Hay una única mesa de trabajo fija (`Document.width/height`) que recorta la exportación; no hay marcos como objetos ni varios |
| Cuadrículas de diseño | No implementada | — |
| Restricciones al redimensionar el marco | No implementada | — |
| Auto layout básico | No implementada | — |

## F5. Componentes y variables

| Función | Antes |
|---|---|
| Componentes con instancias | No implementada |
| Variantes con propiedades simples | No implementada |
| Variables de color y número | No implementada |

## F6. Prototipado local

| Función | Antes |
|---|---|
| Enlaces entre marcos | No implementada |
| Vista previa que sigue los enlaces | No implementada |
| Transiciones simples | No implementada |

## F7. Exportación

| Función | Antes | Evidencia / qué falta |
|---|---|---|
| Exportar a varias escalas | Parcial | PNG a 1x y 2x del documento entero (`dialogs.rs`); falta 3x y exportar solo la selección |
| PNG | Implementada | `export_png::png_bytes`; `tests/export.rs` decodifica y comprueba píxeles |
| SVG | Implementada | `export_svg::to_svg`; `tests/export.rs` |
| JPG | No implementada | — |
| PDF | No implementada | — |
| Exportar marcos y grupos con nombre de archivo | No implementada | — |

## F8. Inspección

| Función | Antes |
|---|---|
| Medidas entre objetos con Alt | No implementada |
| Copiar y pegar propiedades | No implementada |
| Copiar valores como texto | No implementada |

## F9. Productividad

| Función | Antes | Evidencia / qué falta |
|---|---|---|
| Comando rápido (Ctrl+/) | No implementada | — |
| Varias páginas | No implementada | — |
| Historial local de versiones en el archivo | No implementada | Solo deshacer en memoria |
| Autoguardado | No implementada | — |
| Archivos recientes | No implementada | — |
| Preferencias | No implementada | — |
| Atajos personalizables | No implementada | Atajos fijos en `app/mod.rs` |
| Tema claro opcional | No implementada | Solo tema oscuro (`theme.rs`) |
| Color de fondo del lienzo | Parcial | `Document.background` (fondo de la mesa, editable en Propiedades) existe; el color del área fuera de la mesa es fijo (`theme::CANVAS_BG`) |

## Fuera de alcance

Colaboración en tiempo real, comentarios compartidos, nube, cuentas, permisos, IA y
agentes, generadores de sitios o apps, pizarras, presentaciones, animación, modo de
desarrollo con servidor, mercado de plugins y servidor MCP. No hay controles para nada
de esto.

## Resultado de la tanda 3

F1 queda **completa**: todas sus funciones están Implementadas, con aprobación del
Evaluador y del Supervisor (ver `docs/tanda3/estado.md`). `cargo test`: 255 pasadas,
1 ignorada (medición); clippy sin avisos; humo `SMOKE OK`. Con 1000 formas, el frame
de interfaz pasa de 0,150 ms a 0,180 ms con rejilla, reglas y 20 guías visibles (sin
regresión apreciable). F2–F9 siguen en el estado «Antes»: no se han empezado.

## Orden de trabajo

Por los criterios de corte («no avanzar de fase si una función no pasa pruebas»), se
trabaja en orden: primero todo lo Parcial/No implementado de F1, después F2, etc. El
avance real, función a función, está en `docs/tanda3/estado.md`.
