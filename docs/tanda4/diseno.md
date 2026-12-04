# Tanda 4: F2 edición vectorial (diseño)

Mismas reglas que la tanda 3 (ver `docs/tanda3/diseno.md`, cabecera). Avance en
`docs/tanda4/estado.md`. Orden por riesgo creciente; no se pasa al siguiente punto si el
anterior no está en verde.

## 1. Opciones de trazo
> Lo vigente es D24 en `DECISIONES.md`: `dash` quedó como `[raya, hueco]` (no `Vec`) y la
> alineación dentro/fuera se aplazó sin control. Este apartado es el plan original.

- `Style` gana `dash: Vec<f32>` (vacío = continuo), `cap: Cap {Butt, Round, Square}`,
  `join: Join {Miter, Round, Bevel}`, `align: StrokeAlign {Center, Inside, Outside}`,
  todo con `#[serde(default)]` (valores por defecto = comportamiento actual). Esquema 4
  (una v3 rechaza; migración trivial), fixture v3.
- Render: `tiny_skia::Stroke { line_cap, line_join, dash: StrokeDash::new }`
  (verificar la API en tiny-skia 0.12). Alineación: Inside = trazo del doble de ancho
  recortado a la forma (máscara); Outside = doble de ancho con la forma restada; en
  formas abiertas y líneas solo Center (documentar).
- SVG: `stroke-dasharray`, `stroke-linecap`, `stroke-linejoin`; Inside/Outside con
  `<clipPath>`/`<mask>` o documentar la equivalencia. Paridad PNG/SVG comprobada.
- Propiedades: controles reales (patrón de discontinuo, extremos, uniones, alineación).

## 2. Editar nodos de rutas
- `Tool::Node` (atajo A) o doble clic sobre una ruta. `hit::hit_node`, `ops::{move_node,
  move_handle, insert_node (en t sobre el segmento, división de De Casteljau sin cambio
  visual), delete_node, set_node_smooth}`. Rect/Ellipse/Line: convertir a ruta al editar
  nodos (documentado) o no editables. Bloqueadas y ocultas excluidas.
- Pruebas: mover nodo/manija; insertar conserva la curva (puntos con `cubic_point`);
  borrar hasta 2 nodos; un arrastre = una entrada.

## 3. Lápiz a mano alzada
- `Tool::Pencil`: recoge puntos, simplifica (Ramer–Douglas–Peucker) y ajusta Bézier
  (Schneider simplificado o Catmull-Rom→Bézier). Pruebas: el resultado queda a menos de
  la tolerancia de los puntos de entrada; un trazo = una forma = una entrada.

## 4. Importar SVG simple
- Lector propio mínimo o dependencia justificada (`roxmltree`, solo XML; `usvg` es
  pesado). Soporta rect, ellipse/circle, line, polyline/polygon, path (M L H V C S Q T Z,
  A convertida a cúbicas), fill/stroke/stroke-width/opacity básicos, transform
  translate/scale/matrix aplicada a los puntos. Lo demás se ignora con aviso.
- Pruebas: ida y vuelta Trazo→SVG→Trazo conserva la geometría; fixtures SVG simples.

## 5. Booleanas
- Requiere aplanar y recortar polígonos: dependencia justificada (candidata `i_overlay`,
  pura Rust, MIT) o implementación propia de Greiner–Hormann (frágil con casos
  degenerados). Resultado como ruta de segmentos rectos (documentar la pérdida de curvas).
- Pruebas: áreas (unión ≥ cada una, intersección ≤ cada una, resta + intersección = A).

## 6. Máscaras de recorte
- `Shape.clip: Option<u64>` o grupo con máscara: la forma inferior recorta al resto del
  grupo. Render con `tiny_skia::Mask`; SVG con `<clipPath>`. Esquema nuevo.
