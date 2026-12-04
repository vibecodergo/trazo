//! Operaciones puras sobre el documento.
//!
//! Convención: las operaciones geométricas (`translate`, `scale_to_bounds`,
//! `set_position`, `set_size`) ignoran las formas bloqueadas; el resto (borrar,
//! duplicar, orden Z, visibilidad, nombre) actúan sobre cualquier forma. Los ids
//! inexistentes se ignoran sin error.

use crate::geom::{Rect, Vec2};
use crate::hit::Handle;
use crate::model::{Document, PathNode, Shape, ShapeKind};
use std::collections::HashMap;

fn contains(ids: &[u64], id: u64) -> bool {
    ids.contains(&id)
}

/// Desplaza las formas indicadas (no bloqueadas).
pub fn translate(doc: &mut Document, ids: &[u64], delta: Vec2) {
    for s in doc
        .shapes
        .iter_mut()
        .filter(|s| !s.locked && contains(ids, s.id))
    {
        s.kind.map_points(|p| p + delta);
    }
}

/// Mapeo afín por eje que lleva `old` sobre `new` (si `old` tiene ancho/alto nulo
/// en un eje, ese eje solo se traslada).
fn axis_map(o_min: f32, o_len: f32, n_min: f32, n_len: f32) -> impl Fn(f32) -> f32 {
    let scale = if o_len.abs() > 1e-9 {
        n_len / o_len
    } else {
        1.0
    };
    move |v| n_min + (v - o_min) * scale
}

/// Escala las formas para que lo que ocupaba `old_bounds` pase a ocupar
/// `new_bounds`. Se aplica a todos los puntos (incluidos controles Bézier). Los
/// rectángulos/elipses se normalizan si quedan invertidos. El grosor de trazo no
/// se escala.
pub fn scale_to_bounds(doc: &mut Document, ids: &[u64], old_bounds: Rect, new_bounds: Rect) {
    let fx = axis_map(
        old_bounds.min.x,
        old_bounds.width(),
        new_bounds.min.x,
        new_bounds.width(),
    );
    let fy = axis_map(
        old_bounds.min.y,
        old_bounds.height(),
        new_bounds.min.y,
        new_bounds.height(),
    );
    for s in doc
        .shapes
        .iter_mut()
        .filter(|s| !s.locked && contains(ids, s.id))
    {
        s.kind.map_points(|p| Vec2::new(fx(p.x), fy(p.y)));
    }
}

fn sign_or(v: f32, default: f32) -> f32 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        default
    }
}

/// Nuevo bbox al arrastrar `handle` hasta `world_pt`. El borde/esquina opuesto
/// queda fijo. Si el arrastre cruza el ancla el resultado se voltea (se devuelve
/// normalizado). Con `keep_ratio` se conserva la proporción original: en esquinas
/// se usa la mayor de las escalas |dx|/ancho y |dy|/alto (el cursor queda dentro
/// o sobre el borde de la caja, también al encoger); en lados, la otra dimensión
/// se escala simétricamente respecto al centro.
pub fn resize_with_handle(
    old_bounds: Rect,
    handle: Handle,
    world_pt: Vec2,
    keep_ratio: bool,
) -> Rect {
    let b = old_bounds.normalized();
    let (ow, oh) = (b.width(), b.height());
    let c = b.center();
    let xs = handle.x_side() as f32;
    let ys = handle.y_side() as f32;
    // Ancla: borde opuesto al tirador (o el centro en el eje que no se mueve).
    let anchor = Vec2::new(
        if xs < 0.0 { b.max.x } else { b.min.x },
        if ys < 0.0 { b.max.y } else { b.min.y },
    );
    // Extensiones con signo medidas desde el ancla; el signo por defecto es la
    // dirección original del tirador.
    let mut dx = if xs != 0.0 { world_pt.x - anchor.x } else { ow };
    let mut dy = if ys != 0.0 { world_pt.y - anchor.y } else { oh };
    let ratio_ok = keep_ratio && ow > 1e-9 && oh > 1e-9;
    if handle.is_corner() {
        if ratio_ok {
            let s = (dx.abs() / ow).max(dy.abs() / oh);
            dx = sign_or(dx, xs) * ow * s;
            dy = sign_or(dy, ys) * oh * s;
        }
        return Rect::from_points(anchor, anchor + Vec2::new(dx, dy));
    }
    if xs != 0.0 {
        // Lado izquierdo o derecho.
        let (y0, y1) = if ratio_ok {
            let h = oh * dx.abs() / ow;
            (c.y - h * 0.5, c.y + h * 0.5)
        } else {
            (b.min.y, b.max.y)
        };
        Rect::from_points(Vec2::new(anchor.x, y0), Vec2::new(anchor.x + dx, y1))
    } else {
        let (x0, x1) = if ratio_ok {
            let w = ow * dy.abs() / oh;
            (c.x - w * 0.5, c.x + w * 0.5)
        } else {
            (b.min.x, b.max.x)
        };
        Rect::from_points(Vec2::new(x0, anchor.y), Vec2::new(x1, anchor.y + dy))
    }
}

/// Elimina las formas indicadas y disuelve los grupos que se quedan con una sola
/// forma.
pub fn delete(doc: &mut Document, ids: &[u64]) {
    doc.shapes.retain(|s| !contains(ids, s.id));
    normalize_groups(doc);
}

/// Disuelve (`group = None`) los grupos con menos de 2 miembros.
pub fn normalize_groups(doc: &mut Document) {
    let mut counts: HashMap<u64, usize> = HashMap::new();
    for g in doc.shapes.iter().filter_map(|s| s.group) {
        *counts.entry(g).or_insert(0) += 1;
    }
    for s in &mut doc.shapes {
        if s.group
            .is_some_and(|g| counts.get(&g).copied().unwrap_or(0) < 2)
        {
            s.group = None;
        }
    }
}

/// Agrupa las formas indicadas (que existan; hacen falta al menos 2) en un grupo
/// nuevo y devuelve su id. Si alguna ya estaba en un grupo, ese grupo se funde en
/// el nuevo (todos sus miembros pasan a él). No cambia el orden z ni mira
/// bloqueo/visibilidad. Con menos de 2 formas no hace nada y devuelve `None`.
pub fn group(doc: &mut Document, ids: &[u64]) -> Option<u64> {
    let members: Vec<u64> = doc
        .shapes
        .iter()
        .filter(|s| contains(ids, s.id))
        .map(|s| s.id)
        .collect();
    if members.len() < 2 {
        return None;
    }
    let old: Vec<u64> = doc
        .shapes
        .iter()
        .filter(|s| contains(&members, s.id))
        .filter_map(|s| s.group)
        .collect();
    let g = doc.alloc_id();
    for s in &mut doc.shapes {
        if contains(&members, s.id) || s.group.is_some_and(|og| old.contains(&og)) {
            s.group = Some(g);
        }
    }
    Some(g)
}

/// Deshace los grupos de las formas indicadas (todos los miembros de cada grupo
/// tocado quedan sueltos). Devuelve `true` si algo cambió.
pub fn ungroup(doc: &mut Document, ids: &[u64]) -> bool {
    let gs: Vec<u64> = doc
        .shapes
        .iter()
        .filter(|s| contains(ids, s.id))
        .filter_map(|s| s.group)
        .collect();
    let mut changed = false;
    for s in &mut doc.shapes {
        if s.group.is_some_and(|g| gs.contains(&g)) {
            s.group = None;
            changed = true;
        }
    }
    changed
}

/// Amplía `ids` con todos los miembros de los grupos a los que pertenece alguna
/// de ellas. Devuelve ids existentes en orden del documento (fondo a frente);
/// los inexistentes se ignoran. No filtra por bloqueo ni visibilidad.
pub fn expand_to_groups(doc: &Document, ids: &[u64]) -> Vec<u64> {
    let gs: Vec<u64> = doc
        .shapes
        .iter()
        .filter(|s| contains(ids, s.id))
        .filter_map(|s| s.group)
        .collect();
    doc.shapes
        .iter()
        .filter(|s| contains(ids, s.id) || s.group.is_some_and(|g| gs.contains(&g)))
        .map(|s| s.id)
        .collect()
}

/// Duplica las formas indicadas desplazadas `offset`; cada copia se inserta justo
/// encima de su original con nombre "<nombre> copia". Las copias de formas de un
/// mismo grupo forman un grupo nuevo (no se unen al original; si solo se copia un
/// miembro, la copia queda suelta). Devuelve los nuevos ids en orden del documento
/// (fondo a frente).
pub fn duplicate(doc: &mut Document, ids: &[u64], offset: Vec2) -> Vec<u64> {
    let mut idx: Vec<usize> = (0..doc.shapes.len())
        .filter(|&i| contains(ids, doc.shapes[i].id))
        .collect();
    idx.reverse(); // de arriba abajo para que los índices pendientes sigan siendo válidos
    let mut new_ids = Vec::with_capacity(idx.len());
    let mut remap: HashMap<u64, u64> = HashMap::new();
    for i in idx {
        let mut copy = doc.shapes[i].clone();
        if let Some(g) = copy.group {
            copy.group = Some(*remap.entry(g).or_insert_with(|| doc.alloc_id()));
        }
        copy.id = doc.alloc_id();
        copy.name = format!("{} copia", copy.name);
        copy.kind.map_points(|p| p + offset);
        new_ids.push(copy.id);
        doc.shapes.insert(i + 1, copy);
    }
    normalize_groups(doc);
    // Ids asignados de arriba abajo; devolver en orden del documento.
    doc.shapes
        .iter()
        .map(|s| s.id)
        .filter(|id| new_ids.contains(id))
        .collect()
}

/// Alineación de varias unidades respecto al rectángulo que las contiene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
}

/// Eje de una distribución.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Tolerancia por debajo de la cual un desplazamiento no cuenta como movimiento: un
/// mínimo absoluto más unos pocos épsilon de `f32` por la magnitud de las
/// coordenadas (a ~5000 un `f32` solo distingue unas 5e-4 unidades, y mover formas
/// redondea). Así repetir Alinear o Distribuir sobre el resultado no cambia nada ni
/// crea entradas de historial espurias; no garantiza más que eso.
fn move_eps(magnitude: f64) -> f64 {
    1e-4 + 8.0 * f32::EPSILON as f64 * magnitude
}

/// Mayor magnitud de coordenada en el eje de las unidades (para `move_eps`).
fn magnitude(units: &[(Vec<u64>, Rect)]) -> f64 {
    units
        .iter()
        .flat_map(|u| [u.1.min.x, u.1.max.x, u.1.min.y, u.1.max.y])
        .fold(0.0f64, |m, v| m.max(v.abs() as f64))
}

/// Unidades de alineado: cada grupo presente en `ids` es una unidad (sus miembros
/// seleccionados) y cada forma suelta es otra. Se ignoran las ocultas, las
/// bloqueadas y los ids inexistentes. Orden: el del documento (por la primera
/// forma de cada unidad). Cada unidad lleva sus ids y su bbox geométrico.
fn align_units(doc: &Document, ids: &[u64]) -> Vec<(Vec<u64>, Rect)> {
    let mut units: Vec<(Option<u64>, Vec<u64>, Rect)> = Vec::new();
    for s in doc
        .shapes
        .iter()
        .filter(|s| s.visible && !s.locked && contains(ids, s.id))
    {
        let b = s.bounds();
        match s
            .group
            .and_then(|g| units.iter_mut().find(|u| u.0 == Some(g)))
        {
            Some(u) => {
                u.1.push(s.id);
                u.2 = u.2.union(&b);
            }
            None => units.push((s.group, vec![s.id], b)),
        }
    }
    units.into_iter().map(|(_, ids, b)| (ids, b)).collect()
}

/// Número de unidades de alineado de `ids` (ver `align`): lo que decide si Alinear
/// (≥ 2) y Distribuir (≥ 3) aplican.
pub fn align_unit_count(doc: &Document, ids: &[u64]) -> usize {
    align_units(doc, ids).len()
}

fn axis_range(r: &Rect, axis: Axis) -> (f32, f32) {
    match axis {
        Axis::Horizontal => (r.min.x, r.max.x),
        Axis::Vertical => (r.min.y, r.max.y),
    }
}

fn axis_vec(axis: Axis, d: f32) -> Vec2 {
    match axis {
        Axis::Horizontal => Vec2::new(d, 0.0),
        Axis::Vertical => Vec2::new(0.0, d),
    }
}

/// Alinea las unidades (grupos y formas sueltas, visibles y desbloqueadas) entre
/// sí, respecto al rectángulo que las contiene. Requiere al menos 2 unidades;
/// un grupo se mueve como bloque. Devuelve `true` si algo se movió.
pub fn align(doc: &mut Document, ids: &[u64], how: Align) -> bool {
    let units = align_units(doc, ids);
    if units.len() < 2 {
        return false;
    }
    let total = units
        .iter()
        .map(|u| u.1)
        .reduce(|a, b| a.union(&b))
        .unwrap();
    let eps = move_eps(magnitude(&units));
    let mut changed = false;
    for (members, b) in &units {
        let delta = match how {
            Align::Left => Vec2::new(total.min.x - b.min.x, 0.0),
            Align::Right => Vec2::new(total.max.x - b.max.x, 0.0),
            Align::CenterH => Vec2::new(total.center().x - b.center().x, 0.0),
            Align::Top => Vec2::new(0.0, total.min.y - b.min.y),
            Align::Bottom => Vec2::new(0.0, total.max.y - b.max.y),
            Align::CenterV => Vec2::new(0.0, total.center().y - b.center().y),
        };
        if (delta.x.abs() as f64) > eps || (delta.y.abs() as f64) > eps {
            translate(doc, members, delta);
            changed = true;
        }
    }
    changed
}

/// Reparte las unidades a lo largo de `axis`. Requiere al menos 3 unidades; se
/// ordenan por su centro en el eje (empate: orden del documento) y la primera y la
/// última de ese orden no se mueven. Si caben sin solaparse (`libre >= 0`, el
/// espacio entre el inicio de la primera y el final de la última menos la suma de
/// anchos) los huecos quedan iguales; si no caben se reparten los centros de modo
/// uniforme entre el de la primera y el de la última. El orden por centro se
/// conserva, así que una segunda pasada no cambia nada. Devuelve `true` si algo se
/// movió.
pub fn distribute(doc: &mut Document, ids: &[u64], axis: Axis) -> bool {
    let mut units = align_units(doc, ids);
    let n = units.len();
    if n < 3 {
        return false;
    }
    let range = |u: &(Vec<u64>, Rect)| {
        let (lo, hi) = axis_range(&u.1, axis);
        (lo as f64, hi as f64)
    };
    let center = |u: &(Vec<u64>, Rect)| {
        let (lo, hi) = range(u);
        (lo + hi) * 0.5
    };
    // `sort_by` es estable: el empate conserva el orden del documento.
    units.sort_by(|a, b| center(a).total_cmp(&center(b)));
    let width = |u: &(Vec<u64>, Rect)| {
        let (lo, hi) = range(u);
        hi - lo
    };
    let first_lo = range(&units[0]).0;
    let last_hi = range(&units[n - 1]).1;
    let free = (last_hi - first_lo) - units.iter().map(width).sum::<f64>();
    let (c_first, c_last) = (center(&units[0]), center(&units[n - 1]));
    let eps = move_eps(magnitude(&units));
    let mut cursor = first_lo;
    let mut changed = false;
    for (i, unit) in units.iter().enumerate().take(n - 1).skip(1) {
        let w = width(unit);
        let target_lo = if free >= 0.0 {
            // Huecos iguales, colocando en secuencia desde el inicio de la primera.
            cursor += width(&units[i - 1]) + free / (n - 1) as f64;
            cursor
        } else {
            c_first + (c_last - c_first) * i as f64 / (n - 1) as f64 - w * 0.5
        };
        let d = target_lo - range(unit).0;
        if d.abs() > eps {
            translate(doc, &unit.0, axis_vec(axis, d as f32));
            changed = true;
        }
    }
    changed
}

/// Copia (clona) las formas indicadas que existan, en orden z (fondo a frente).
/// No modifica el documento; el resultado es lo que guarda el portapapeles.
pub fn copy_shapes(doc: &Document, ids: &[u64]) -> Vec<Shape> {
    doc.shapes
        .iter()
        .filter(|s| contains(ids, s.id))
        .cloned()
        .collect()
}

/// Máximo de desplazamientos de `paste_offset` (evita bucles con un documento
/// absurdamente repleto de copias).
const PASTE_MAX_STEPS: u32 = 1000;

/// Paso con el que se desplaza una copia cuando el sitio está ocupado.
const PASTE_STEP: f32 = 10.0;

/// Desplazamiento con el que pegar `clip`: cero (misma posición) si no hay ya en
/// el documento una forma con la geometría idéntica a la de la primera forma que
/// se pegaría ahí; si la hay, se suma (10, 10) hasta encontrar un sitio libre
/// (con un límite de `PASTE_MAX_STEPS`).
pub fn paste_offset(doc: &Document, clip: &[Shape]) -> Vec2 {
    let Some(first) = clip.first() else {
        return Vec2::ZERO;
    };
    let mut offset = Vec2::ZERO;
    for step in 0..=PASTE_MAX_STEPS {
        let mut kind = first.kind.clone();
        kind.map_points(|p| p + offset);
        if !doc.shapes.iter().any(|s| s.kind == kind) {
            break;
        }
        offset = Vec2::new(
            (step + 1) as f32 * PASTE_STEP,
            (step + 1) as f32 * PASTE_STEP,
        );
    }
    offset
}

/// Pega `clip` encima de todo, desplazado `offset`, en el mismo orden z. Las formas
/// reciben ids nuevos; los miembros de un mismo grupo copiado acaban en un único
/// grupo nuevo (un grupo que queda con una sola forma se disuelve). Conserva
/// nombre, estilo, visibilidad y bloqueo. Devuelve los ids nuevos en orden z; con
/// el portapapeles vacío no cambia nada.
pub fn paste(doc: &mut Document, clip: &[Shape], offset: Vec2) -> Vec<u64> {
    let mut remap: HashMap<u64, u64> = HashMap::new();
    let mut new_ids = Vec::with_capacity(clip.len());
    for src in clip {
        let mut copy = src.clone();
        copy.id = doc.alloc_id();
        if let Some(g) = copy.group {
            copy.group = Some(*remap.entry(g).or_insert_with(|| doc.alloc_id()));
        }
        copy.kind.map_points(|p| p + offset);
        new_ids.push(copy.id);
        doc.shapes.push(copy);
    }
    normalize_groups(doc);
    new_ids
}

/// Sube un puesto cada forma seleccionada (las que ya están arriba o tienen otra
/// seleccionada encima no adelantan a ésta).
pub fn bring_forward(doc: &mut Document, ids: &[u64]) {
    let n = doc.shapes.len();
    if n < 2 {
        return;
    }
    for i in (0..n - 1).rev() {
        if contains(ids, doc.shapes[i].id) && !contains(ids, doc.shapes[i + 1].id) {
            doc.shapes.swap(i, i + 1);
        }
    }
}

/// Baja un puesto cada forma seleccionada.
pub fn send_backward(doc: &mut Document, ids: &[u64]) {
    for i in 1..doc.shapes.len() {
        if contains(ids, doc.shapes[i].id) && !contains(ids, doc.shapes[i - 1].id) {
            doc.shapes.swap(i, i - 1);
        }
    }
}

/// Lleva las formas seleccionadas al frente, conservando su orden relativo.
pub fn bring_to_front(doc: &mut Document, ids: &[u64]) {
    let (sel, rest): (Vec<_>, Vec<_>) = doc.shapes.drain(..).partition(|s| contains(ids, s.id));
    doc.shapes = rest;
    doc.shapes.extend(sel);
}

/// Lleva las formas seleccionadas al fondo, conservando su orden relativo.
pub fn send_to_back(doc: &mut Document, ids: &[u64]) {
    let (mut sel, rest): (Vec<_>, Vec<_>) = doc.shapes.drain(..).partition(|s| contains(ids, s.id));
    sel.extend(rest);
    doc.shapes = sel;
}

/// Devuelve `false` si el id no existe.
pub fn set_visible(doc: &mut Document, id: u64, visible: bool) -> bool {
    doc.get_mut(id).map(|s| s.visible = visible).is_some()
}

/// Devuelve `false` si el id no existe.
pub fn set_locked(doc: &mut Document, id: u64, locked: bool) -> bool {
    doc.get_mut(id).map(|s| s.locked = locked).is_some()
}

/// Devuelve `false` si el id no existe.
pub fn rename(doc: &mut Document, id: u64, name: &str) -> bool {
    doc.get_mut(id).map(|s| s.name = name.to_string()).is_some()
}

/// Mueve la forma para que la esquina superior izquierda de su bbox geométrico
/// quede en (x, y). Devuelve `false` si no existe o está bloqueada.
pub fn set_position(doc: &mut Document, id: u64, x: f32, y: f32) -> bool {
    let Some(s) = doc.get(id) else { return false };
    if s.locked || !x.is_finite() || !y.is_finite() {
        return false;
    }
    let b = s.bounds();
    translate(doc, &[id], Vec2::new(x, y) - b.min);
    true
}

/// Escala la forma desde la esquina superior izquierda de su bbox hasta medir
/// w x h (cada uno mínimo 1.0). En un eje de tamaño nulo (p. ej. línea
/// horizontal) no se puede escalar y ese eje no cambia. Devuelve `false` si no
/// existe o está bloqueada.
pub fn set_size(doc: &mut Document, id: u64, w: f32, h: f32) -> bool {
    let Some(s) = doc.get(id) else { return false };
    if s.locked || !w.is_finite() || !h.is_finite() {
        return false;
    }
    let b = s.bounds();
    let nw = if b.width() > 1e-9 {
        w.max(1.0)
    } else {
        b.width()
    };
    let nh = if b.height() > 1e-9 {
        h.max(1.0)
    } else {
        b.height()
    };
    let nb = Rect {
        min: b.min,
        max: b.min + Vec2::new(nw, nh),
    };
    scale_to_bounds(doc, &[id], b, nb);
    true
}

/// Voltea (espeja) las formas indicadas visibles y no bloqueadas (D12.4) respecto al
/// centro del bbox geométrico de todas ellas a la vez: `Axis::Horizontal` invierte
/// izquierda y derecha, `Axis::Vertical` arriba y abajo. Se espejan puntos y manijas
/// Bézier; los rectángulos y elipses siguen normalizados. Devuelve `true` si hubo
/// alguna forma que voltear (las ocultas y las bloqueadas no se mueven ni cuentan
/// para el centro).
pub fn flip(doc: &mut Document, ids: &[u64], axis: Axis) -> bool {
    let Some(bounds) = movable_bounds(doc, ids) else {
        return false;
    };
    let (sum_x, sum_y) = (bounds.min.x + bounds.max.x, bounds.min.y + bounds.max.y);
    for s in doc
        .shapes
        .iter_mut()
        .filter(|s| s.visible && !s.locked && contains(ids, s.id))
    {
        match axis {
            Axis::Horizontal => s.kind.map_points(|p| Vec2::new(sum_x - p.x, p.y)),
            Axis::Vertical => s.kind.map_points(|p| Vec2::new(p.x, sum_y - p.y)),
        }
    }
    true
}

/// Bbox geométrico de las formas indicadas que existan, estén visibles y no estén
/// bloqueadas (las que una operación geométrica sí mueve; D12.4). Su centro es el de
/// giro por defecto.
pub fn movable_bounds(doc: &Document, ids: &[u64]) -> Option<Rect> {
    doc.shapes
        .iter()
        .filter(|s| s.visible && !s.locked && contains(ids, s.id))
        .map(|s| s.bounds())
        .reduce(|a, b| a.union(&b))
}

/// Si `radians` es (casi) un múltiplo de 90°, cuántos cuartos de vuelta (0..=3,
/// en el sentido de `rotate`, a derechas en pantalla).
fn quarter_turns(radians: f32) -> Option<u8> {
    let k = radians / std::f32::consts::FRAC_PI_2;
    ((k - k.round()).abs() < 1e-4).then(|| (k.round() as i64).rem_euclid(4) as u8)
}

/// Gira `ids` (visibles y no bloqueadas) `radians` alrededor de `center`. Con `y` hacia abajo
/// un ángulo positivo gira a derechas (sentido horario en pantalla). Se giran los
/// puntos y las manijas, no se guarda ningún ángulo. Los múltiplos de 90° usan
/// senos y cosenos exactos: `Rect` y `Ellipse` siguen siéndolo (90° y 270° intercambian
/// ancho y alto). Con otro ángulo se convierten en `Path` equivalente (rectángulo:
/// cuatro nodos rectos cerrados; elipse: cuatro nodos con `geom::ellipse_cubics`).
/// Devuelve `true` si había alguna forma que girar.
pub fn rotate(doc: &mut Document, ids: &[u64], center: Vec2, radians: f32) -> bool {
    let quarter = quarter_turns(radians);
    let (sin, cos) = match quarter {
        Some(0) => (0.0, 1.0),
        Some(1) => (1.0, 0.0),
        Some(2) => (0.0, -1.0),
        Some(_) => (-1.0, 0.0),
        None => radians.sin_cos(),
    };
    let turn = |p: Vec2| {
        let d = p - center;
        center + Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos)
    };
    let mut any = false;
    for s in doc
        .shapes
        .iter_mut()
        .filter(|s| s.visible && !s.locked && contains(ids, s.id))
    {
        any = true;
        if quarter.is_none() {
            s.kind = match &s.kind {
                ShapeKind::Rect { rect } => {
                    let c = rect.corners();
                    ShapeKind::Path {
                        nodes: [c[0], c[1], c[2], c[3]]
                            .into_iter()
                            .map(PathNode::corner)
                            .collect(),
                        closed: true,
                    }
                }
                ShapeKind::Ellipse { rect } => {
                    let segs = crate::geom::ellipse_cubics(rect);
                    ShapeKind::Path {
                        nodes: (0..4)
                            .map(|i| PathNode {
                                p: segs[i][0],
                                c_in: Some(segs[(i + 3) % 4][2]),
                                c_out: Some(segs[i][1]),
                            })
                            .collect(),
                        closed: true,
                    }
                }
                other => other.clone(),
            };
        }
        s.kind.map_points(turn);
    }
    any
}

/// Ángulo de giro de un gesto: el que lleva la dirección `center -> start` a
/// `center -> current`; con `snap` se redondea a múltiplos de 15°.
pub fn rotation_angle(center: Vec2, start: Vec2, current: Vec2, snap: bool) -> f32 {
    let a0 = (start.y - center.y).atan2(start.x - center.x);
    let a1 = (current.y - center.y).atan2(current.x - center.x);
    let mut d = a1 - a0;
    if snap {
        let step = 15f32.to_radians();
        d = (d / step).round() * step;
    }
    d
}

/// Unión de los bbox geométricos de las formas indicadas que existan.
pub fn selection_bounds(doc: &Document, ids: &[u64]) -> Option<Rect> {
    doc.shapes
        .iter()
        .filter(|s| contains(ids, s.id))
        .map(|s| s.bounds())
        .reduce(|a, b| a.union(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PathNode, ShapeKind, Style};

    fn rect_doc(n: usize) -> (Document, Vec<u64>) {
        let mut d = Document::new();
        let ids = (0..n)
            .map(|i| {
                d.add(
                    ShapeKind::Rect {
                        rect: Rect::from_xywh(i as f32 * 10.0, 0.0, 5.0, 5.0),
                    },
                    Style::default(),
                )
            })
            .collect();
        (d, ids)
    }

    fn order(d: &Document) -> Vec<u64> {
        d.shapes.iter().map(|s| s.id).collect()
    }

    fn flip_path_doc() -> (Document, u64) {
        let mut d = Document::new();
        let id = d.add(
            ShapeKind::Path {
                nodes: vec![
                    PathNode {
                        p: Vec2::new(0.0, 0.0),
                        c_in: None,
                        c_out: Some(Vec2::new(4.0, 8.0)),
                    },
                    PathNode {
                        p: Vec2::new(10.0, 10.0),
                        c_in: Some(Vec2::new(6.0, 2.0)),
                        c_out: None,
                    },
                ],
                closed: false,
            },
            Style::default(),
        );
        (d, id)
    }

    #[test]
    fn flip_twice_restores_document_and_keeps_bounds() {
        let (mut d, ids) = rect_doc(3);
        let (pd, _) = flip_path_doc();
        let path = pd.shapes[0].kind.clone();
        let pid = d.add(path, Style::default());
        let mut all = ids.clone();
        all.push(pid);
        let before = d.clone();
        let b0 = selection_bounds(&d, &all).unwrap();
        for axis in [Axis::Horizontal, Axis::Vertical] {
            assert!(flip(&mut d, &all, axis));
            assert_eq!(selection_bounds(&d, &all).unwrap(), b0);
            assert_ne!(d, before);
            assert!(flip(&mut d, &all, axis));
            assert_eq!(d, before);
        }
    }

    #[test]
    fn flip_horizontal_mirrors_group_around_common_center() {
        let (mut d, ids) = rect_doc(2); // x 0..5 y 0..5
        flip(&mut d, &ids, Axis::Horizontal);
        assert_eq!(
            d.get(ids[0]).unwrap().bounds(),
            Rect::from_xywh(10.0, 0.0, 5.0, 5.0)
        );
        assert_eq!(
            d.get(ids[1]).unwrap().bounds(),
            Rect::from_xywh(0.0, 0.0, 5.0, 5.0)
        );
        for id in &ids {
            if let ShapeKind::Rect { rect } = d.get(*id).unwrap().kind {
                assert!(rect.min.x <= rect.max.x && rect.min.y <= rect.max.y);
            }
        }
    }

    #[test]
    fn flip_path_mirrors_handles_too() {
        let (mut d, id) = flip_path_doc();
        flip(&mut d, &[id], Axis::Horizontal);
        let ShapeKind::Path { nodes, .. } = &d.get(id).unwrap().kind else {
            panic!()
        };
        assert_eq!(nodes[0].p, Vec2::new(10.0, 0.0));
        assert_eq!(nodes[0].c_out, Some(Vec2::new(6.0, 8.0)));
        assert_eq!(nodes[1].c_in, Some(Vec2::new(4.0, 2.0)));
        flip(&mut d, &[id], Axis::Vertical);
        let ShapeKind::Path { nodes, .. } = &d.get(id).unwrap().kind else {
            panic!()
        };
        assert_eq!(nodes[0].p, Vec2::new(10.0, 10.0));
        assert_eq!(nodes[0].c_out, Some(Vec2::new(6.0, 2.0)));
    }

    #[test]
    fn flip_skips_hidden_and_ignores_them_for_the_center() {
        let (mut d, ids) = rect_doc(3);
        d.get_mut(ids[2]).unwrap().visible = false;
        let hidden = d.get(ids[2]).unwrap().clone();
        assert!(flip(&mut d, &ids, Axis::Horizontal));
        assert_eq!(d.get(ids[0]).unwrap().bounds().min.x, 10.0);
        assert_eq!(*d.get(ids[2]).unwrap(), hidden);
        for id in &ids[..2] {
            d.get_mut(*id).unwrap().visible = false;
        }
        let all_hidden = d.clone();
        assert!(!flip(&mut d, &ids, Axis::Horizontal));
        assert_eq!(d, all_hidden);
    }

    #[test]
    fn flip_skips_locked_and_ignores_them_for_the_center() {
        let (mut d, ids) = rect_doc(2);
        d.get_mut(ids[1]).unwrap().locked = true;
        let before = d.clone();
        flip(&mut d, &ids, Axis::Horizontal);
        // Solo cuenta ids[0] (x 0..5): su espejo cae en el mismo sitio.
        assert_eq!(d, before);
        d.get_mut(ids[0]).unwrap().locked = true;
        let all_locked = d.clone();
        assert!(!flip(&mut d, &ids, Axis::Vertical));
        assert_eq!(d, all_locked);
        assert!(!flip(&mut d, &[], Axis::Vertical));
        // Con un tercero bloqueado fuera del centro, solo cuentan los libres.
        let (mut d, ids) = rect_doc(3);
        d.get_mut(ids[2]).unwrap().locked = true;
        flip(&mut d, &ids, Axis::Horizontal);
        assert_eq!(d.get(ids[0]).unwrap().bounds().min.x, 10.0);
        assert_eq!(d.get(ids[2]).unwrap().bounds().min.x, 20.0);
    }

    fn approx(a: Vec2, b: Vec2) -> bool {
        a.distance(b) < 1e-3
    }

    #[test]
    fn rotate_four_quarter_turns_is_identity() {
        let (mut d, ids) = rect_doc(2);
        let (pd, _) = flip_path_doc();
        let pid = d.add(pd.shapes[0].kind.clone(), Style::default());
        let el = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(3.0, 4.0, 10.0, 6.0),
            },
            Style::default(),
        );
        let mut all = ids.clone();
        all.extend([pid, el]);
        let before = d.clone();
        let c = Vec2::new(7.0, 3.0);
        for _ in 0..4 {
            assert!(rotate(&mut d, &all, c, std::f32::consts::FRAC_PI_2));
        }
        for (a, b) in d.shapes.iter().zip(&before.shapes) {
            assert_eq!(
                std::mem::discriminant(&a.kind),
                std::mem::discriminant(&b.kind)
            );
            for (p, q) in a.kind.all_points().into_iter().zip(b.kind.all_points()) {
                assert!(approx(p, q), "{p:?} {q:?}");
            }
        }
    }

    #[test]
    fn rotate_90_swaps_width_and_height_and_stays_rect() {
        let mut d = Document::new();
        let r = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 40.0, 10.0),
            },
            Style::default(),
        );
        let e = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(0.0, 20.0, 40.0, 10.0),
            },
            Style::default(),
        );
        let c = d.get(r).unwrap().bounds().center();
        rotate(&mut d, &[r, e], c, std::f32::consts::FRAC_PI_2);
        let b = d.get(r).unwrap().bounds();
        assert_eq!((b.width(), b.height()), (10.0, 40.0));
        assert!(matches!(d.get(r).unwrap().kind, ShapeKind::Rect { .. }));
        let b = d.get(e).unwrap().bounds();
        assert_eq!((b.width(), b.height()), (10.0, 40.0));
        assert!(matches!(d.get(e).unwrap().kind, ShapeKind::Ellipse { .. }));
        // 270° y 90° a izquierdas también.
        rotate(&mut d, &[r], c, -std::f32::consts::FRAC_PI_2);
        let b = d.get(r).unwrap().bounds();
        assert_eq!((b.width(), b.height()), (40.0, 10.0));
    }

    #[test]
    fn rotate_90_is_clockwise_on_screen() {
        let mut d = Document::new();
        let l = d.add(
            ShapeKind::Line {
                a: Vec2::new(0.0, 0.0),
                b: Vec2::new(10.0, 0.0),
            },
            Style::default(),
        );
        rotate(&mut d, &[l], Vec2::ZERO, std::f32::consts::FRAC_PI_2);
        let ShapeKind::Line { b, .. } = d.get(l).unwrap().kind else {
            panic!()
        };
        assert!(approx(b, Vec2::new(0.0, 10.0)), "{b:?}");
    }

    #[test]
    fn rotate_30_converts_to_path_matching_hit_and_render() {
        use crate::{hit, render};
        let mut d = Document::new();
        d.width = 100.0;
        d.height = 100.0;
        let style = Style {
            fill: Some(crate::model::Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            }),
            stroke: None,
            stroke_width: 0.0,
            ..Style::default()
        };
        let r = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(10.0, 40.0, 80.0, 10.0),
            },
            style,
        );
        let e = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(40.0, 70.0, 20.0, 20.0),
            },
            style,
        );
        let c = Vec2::new(50.0, 45.0);
        rotate(&mut d, &[r, e], c, 30f32.to_radians());
        for id in [r, e] {
            assert!(matches!(
                d.get(id).unwrap().kind,
                ShapeKind::Path { closed: true, .. }
            ));
        }
        let pm = render::render_artboard(&d, 1.0);
        let painted = |p: Vec2| {
            let px = pm.pixel(p.x as u32, p.y as u32).unwrap();
            px.red() > 200 && px.green() < 60
        };
        // Dentro del rectángulo girado: el extremo derecho de su eje sube/baja 30°.
        let inside = c + Vec2::new(
            30.0 * 30f32.to_radians().cos(),
            30.0 * 30f32.to_radians().sin(),
        );
        // Un punto fuera del giro pero dentro del original.
        let outside = Vec2::new(88.0, 42.0);
        assert!(hit::hit_test(&d, inside, 0.5) == Some(r) && painted(inside));
        assert!(
            hit::hit_test(&d, outside, 0.5).is_none(),
            "hit {:?}",
            hit::hit_test(&d, outside, 0.5)
        );
        assert!(!painted(outside), "pintado");
        // El centro de la elipse girada.
        let el_c = c + {
            let v = Vec2::new(50.0, 80.0) - c;
            let (s, co) = 30f32.to_radians().sin_cos();
            Vec2::new(v.x * co - v.y * s, v.x * s + v.y * co)
        };
        assert!(hit::hit_test(&d, el_c, 0.5) == Some(e) && painted(el_c));
    }

    #[test]
    fn rotate_skips_hidden() {
        let (mut d, ids) = rect_doc(2);
        d.get_mut(ids[1]).unwrap().visible = false;
        let hidden = d.get(ids[1]).unwrap().clone();
        assert!(rotate(&mut d, &ids, Vec2::ZERO, 0.5));
        assert_eq!(*d.get(ids[1]).unwrap(), hidden);
        d.get_mut(ids[0]).unwrap().visible = false;
        assert!(!rotate(&mut d, &ids, Vec2::ZERO, 0.5));
        assert!(movable_bounds(&d, &ids).is_none());
    }

    #[test]
    fn rotate_skips_locked() {
        let (mut d, ids) = rect_doc(2);
        d.get_mut(ids[1]).unwrap().locked = true;
        let before = d.get(ids[1]).unwrap().clone();
        assert!(rotate(&mut d, &ids, Vec2::ZERO, 0.5));
        assert_eq!(*d.get(ids[1]).unwrap(), before);
        assert!(matches!(
            d.get(ids[0]).unwrap().kind,
            ShapeKind::Path { .. }
        ));
        d.get_mut(ids[0]).unwrap().locked = true;
        let all_locked = d.clone();
        assert!(!rotate(&mut d, &ids, Vec2::ZERO, 0.5));
        assert_eq!(d, all_locked);
    }

    #[test]
    fn rotation_angle_snaps_to_15_degrees_with_shift() {
        let c = Vec2::ZERO;
        let start = Vec2::new(0.0, -50.0);
        let cur = Vec2::new(50.0 * 0.3f32.sin(), -50.0 * 0.3f32.cos()); // ~17,2°
        let free = rotation_angle(c, start, cur, false);
        assert!((free - 0.3).abs() < 1e-3);
        let snapped = rotation_angle(c, start, cur, true);
        assert!((snapped - 15f32.to_radians()).abs() < 1e-5);
        for deg in [-170.0f32, -44.0, 7.0, 23.0, 91.0] {
            let a = deg.to_radians();
            let cur = Vec2::new(50.0 * a.sin(), -50.0 * a.cos());
            let r = rotation_angle(c, start, cur, true) / 15f32.to_radians();
            assert!((r - r.round()).abs() < 1e-4, "{deg}: {r}");
        }
    }

    #[test]
    fn translate_skips_locked() {
        let (mut d, ids) = rect_doc(2);
        d.get_mut(ids[1]).unwrap().locked = true;
        translate(&mut d, &ids, Vec2::new(3.0, 4.0));
        assert_eq!(d.get(ids[0]).unwrap().bounds().min, Vec2::new(3.0, 4.0));
        assert_eq!(d.get(ids[1]).unwrap().bounds().min, Vec2::new(10.0, 0.0));
    }

    #[test]
    fn scale_maps_all_points() {
        let mut d = Document::new();
        let nodes = vec![
            PathNode {
                p: Vec2::new(0.0, 0.0),
                c_in: None,
                c_out: Some(Vec2::new(5.0, 10.0)),
            },
            PathNode::corner(Vec2::new(10.0, 10.0)),
        ];
        let p = d.add(
            ShapeKind::Path {
                nodes,
                closed: false,
            },
            Style::default(),
        );
        let old = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        let new = Rect::from_xywh(100.0, 100.0, 20.0, 5.0);
        scale_to_bounds(&mut d, &[p], old, new);
        if let ShapeKind::Path { nodes, .. } = &d.get(p).unwrap().kind {
            assert_eq!(nodes[0].p, Vec2::new(100.0, 100.0));
            assert_eq!(nodes[0].c_out, Some(Vec2::new(110.0, 105.0)));
            assert_eq!(nodes[1].p, Vec2::new(120.0, 105.0));
        } else {
            panic!()
        }
    }

    #[test]
    fn scale_flip_normalizes_rect() {
        let (mut d, ids) = rect_doc(1);
        let old = Rect::from_xywh(0.0, 0.0, 5.0, 5.0);
        // Volteo horizontal: min.x > max.x en el destino.
        let new = Rect {
            min: Vec2::new(5.0, 0.0),
            max: Vec2::new(-5.0, 10.0),
        };
        scale_to_bounds(&mut d, &ids, old, new);
        let ShapeKind::Rect { rect } = d.get(ids[0]).unwrap().kind else {
            panic!()
        };
        assert_eq!(rect, Rect::from_xywh(-5.0, 0.0, 10.0, 10.0));
    }

    #[test]
    fn resize_handles() {
        let b = Rect::from_xywh(0.0, 0.0, 100.0, 50.0);
        assert_eq!(
            resize_with_handle(b, Handle::BottomRight, Vec2::new(200.0, 60.0), false),
            Rect::from_xywh(0.0, 0.0, 200.0, 60.0)
        );
        assert_eq!(
            resize_with_handle(b, Handle::TopLeft, Vec2::new(-10.0, -10.0), false),
            Rect::from_xywh(-10.0, -10.0, 110.0, 60.0)
        );
        // Lado: solo cambia un eje.
        assert_eq!(
            resize_with_handle(b, Handle::Right, Vec2::new(150.0, 999.0), false),
            Rect::from_xywh(0.0, 0.0, 150.0, 50.0)
        );
        assert_eq!(
            resize_with_handle(b, Handle::Top, Vec2::new(999.0, 20.0), false),
            Rect::from_xywh(0.0, 20.0, 100.0, 30.0)
        );
        // Cruce del ancla: volteo normalizado.
        assert_eq!(
            resize_with_handle(b, Handle::Right, Vec2::new(-30.0, 0.0), false),
            Rect::from_xywh(-30.0, 0.0, 30.0, 50.0)
        );
        // Proporción en esquina: manda el mayor cambio relativo (x2).
        assert_eq!(
            resize_with_handle(b, Handle::BottomRight, Vec2::new(200.0, 60.0), true),
            Rect::from_xywh(0.0, 0.0, 200.0, 100.0)
        );
        // Proporción en lado: la otra dimensión crece centrada.
        assert_eq!(
            resize_with_handle(b, Handle::Right, Vec2::new(200.0, 0.0), true),
            Rect::from_xywh(0.0, -25.0, 200.0, 100.0)
        );
    }

    #[test]
    fn delete_and_duplicate() {
        let (mut d, ids) = rect_doc(3);
        let new = duplicate(&mut d, &[ids[0], ids[2]], Vec2::new(1.0, 1.0));
        assert_eq!(new.len(), 2);
        assert_eq!(order(&d), vec![ids[0], new[0], ids[1], ids[2], new[1]]);
        let c = d.get(new[0]).unwrap();
        assert_eq!(c.name, "Rectángulo 1 copia");
        assert_eq!(c.bounds().min, Vec2::new(1.0, 1.0));
        assert!(new.iter().all(|&id| id >= 4) && new[0] != new[1]);
        assert!(d.next_id > *new.iter().max().unwrap());
        delete(&mut d, &[ids[1], new[1], 999]);
        assert_eq!(order(&d), vec![ids[0], new[0], ids[2]]);
    }

    #[test]
    fn z_order() {
        let (mut d, ids) = rect_doc(4); // [1,2,3,4]
        bring_forward(&mut d, &[ids[0]]);
        assert_eq!(order(&d), vec![2, 1, 3, 4]);
        bring_forward(&mut d, &[ids[3]]); // ya arriba
        assert_eq!(order(&d), vec![2, 1, 3, 4]);
        send_backward(&mut d, &[3]);
        assert_eq!(order(&d), vec![2, 3, 1, 4]);
        bring_to_front(&mut d, &[2, 3]);
        assert_eq!(order(&d), vec![1, 4, 2, 3]);
        send_to_back(&mut d, &[4, 3]);
        assert_eq!(order(&d), vec![4, 3, 1, 2]);
        // Bloque contiguo seleccionado sube junto.
        bring_forward(&mut d, &[4, 3]);
        assert_eq!(order(&d), vec![1, 4, 3, 2]);
    }

    #[test]
    fn props_position_size() {
        let (mut d, ids) = rect_doc(1);
        let id = ids[0];
        assert!(set_visible(&mut d, id, false) && !d.get(id).unwrap().visible);
        assert!(rename(&mut d, id, "Fondo") && d.get(id).unwrap().name == "Fondo");
        assert!(!rename(&mut d, 42, "x"));
        assert!(set_position(&mut d, id, 30.0, 40.0));
        assert_eq!(
            d.get(id).unwrap().bounds(),
            Rect::from_xywh(30.0, 40.0, 5.0, 5.0)
        );
        assert!(set_size(&mut d, id, 20.0, 0.2));
        assert_eq!(
            d.get(id).unwrap().bounds(),
            Rect::from_xywh(30.0, 40.0, 20.0, 1.0)
        );
        assert!(set_locked(&mut d, id, true));
        assert!(!set_position(&mut d, id, 0.0, 0.0));
        assert!(!set_size(&mut d, id, 50.0, 50.0));
    }

    #[test]
    fn set_size_horizontal_line() {
        let mut d = Document::new();
        let l = d.add(
            ShapeKind::Line {
                a: Vec2::new(0.0, 5.0),
                b: Vec2::new(10.0, 5.0),
            },
            Style::default(),
        );
        assert!(set_size(&mut d, l, 30.0, 50.0));
        assert_eq!(
            d.get(l).unwrap().bounds(),
            Rect::from_xywh(0.0, 5.0, 30.0, 0.0)
        );
    }

    #[test]
    fn selection_bounds_union() {
        let (d, ids) = rect_doc(3);
        assert_eq!(
            selection_bounds(&d, &[ids[0], ids[2]]),
            Some(Rect::from_xywh(0.0, 0.0, 25.0, 5.0))
        );
        assert_eq!(selection_bounds(&d, &[]), None);
        assert_eq!(selection_bounds(&d, &[77]), None);
    }

    fn group_of(d: &Document, id: u64) -> Option<u64> {
        d.get(id).unwrap().group
    }

    #[test]
    fn group_and_ungroup() {
        let (mut d, ids) = rect_doc(4);
        let before = order(&d);
        let g = group(&mut d, &[ids[0], ids[2]]).unwrap();
        assert!(g >= 5, "el id de grupo sale de alloc_id");
        assert_eq!(group_of(&d, ids[0]), Some(g));
        assert_eq!(group_of(&d, ids[2]), Some(g));
        assert_eq!(group_of(&d, ids[1]), None);
        assert_eq!(order(&d), before, "agrupar no cambia el orden z");
        // Desagrupar desde un solo miembro suelta a todos.
        assert!(ungroup(&mut d, &[ids[2]]));
        assert!(d.shapes.iter().all(|s| s.group.is_none()));
        assert!(!ungroup(&mut d, &ids), "sin grupos no hay cambio");
    }

    #[test]
    fn group_needs_two_shapes() {
        let (mut d, ids) = rect_doc(3);
        let snap = d.clone();
        assert_eq!(group(&mut d, &[]), None);
        assert_eq!(group(&mut d, &[ids[0]]), None);
        assert_eq!(group(&mut d, &[ids[0], 999]), None);
        assert_eq!(group(&mut d, &[ids[1], ids[1]]), None);
        assert_eq!(d, snap, "no se consume ningún id ni se toca nada");
    }

    #[test]
    fn group_merges_existing_groups() {
        let (mut d, ids) = rect_doc(5);
        let g1 = group(&mut d, &[ids[0], ids[1]]).unwrap();
        let g2 = group(&mut d, &[ids[2], ids[3]]).unwrap();
        // Agrupar un miembro de g1 con uno de g2 funde ambos grupos enteros.
        let g3 = group(&mut d, &[ids[1], ids[2]]).unwrap();
        assert!(g3 != g1 && g3 != g2);
        for &i in &ids[..4] {
            assert_eq!(group_of(&d, i), Some(g3));
        }
        assert_eq!(group_of(&d, ids[4]), None);
    }

    #[test]
    fn expand_selects_whole_group() {
        let (mut d, ids) = rect_doc(4);
        let _ = group(&mut d, &[ids[0], ids[2]]);
        assert_eq!(expand_to_groups(&d, &[ids[2]]), vec![ids[0], ids[2]]);
        assert_eq!(expand_to_groups(&d, &[ids[1]]), vec![ids[1]]);
        assert_eq!(
            expand_to_groups(&d, &[ids[3], ids[0], 999]),
            vec![ids[0], ids[2], ids[3]]
        );
        assert!(expand_to_groups(&d, &[]).is_empty());
    }

    #[test]
    fn duplicate_remaps_groups() {
        let (mut d, ids) = rect_doc(3);
        let g = group(&mut d, &[ids[0], ids[1]]).unwrap();
        let new = duplicate(&mut d, &[ids[0], ids[1]], Vec2::new(1.0, 1.0));
        let (ga, gb) = (group_of(&d, new[0]), group_of(&d, new[1]));
        assert!(ga.is_some() && ga == gb, "las copias forman un grupo");
        assert_ne!(ga, Some(g), "y no se unen al original");
        assert_eq!(group_of(&d, ids[0]), Some(g));
        assert!(d.next_id > ga.unwrap());
        // Copiar solo un miembro deja la copia suelta.
        let one = duplicate(&mut d, &[ids[0]], Vec2::ZERO);
        assert_eq!(group_of(&d, one[0]), None);
        assert_eq!(group_of(&d, ids[0]), Some(g));
    }

    #[test]
    fn delete_dissolves_group_of_one() {
        let (mut d, ids) = rect_doc(4);
        let _ = group(&mut d, &[ids[0], ids[1], ids[2]]);
        delete(&mut d, &[ids[0]]);
        assert!(group_of(&d, ids[1]).is_some() && group_of(&d, ids[2]).is_some());
        delete(&mut d, &[ids[1]]);
        assert_eq!(group_of(&d, ids[2]), None, "un grupo de 1 se disuelve");
    }

    #[test]
    fn move_group_respects_locked_members() {
        let (mut d, ids) = rect_doc(3);
        d.get_mut(ids[1]).unwrap().locked = true;
        let g = group(&mut d, &ids).unwrap();
        let sel = expand_to_groups(&d, &[ids[0]]);
        translate(&mut d, &sel, Vec2::new(3.0, 4.0));
        assert_eq!(d.get(ids[0]).unwrap().bounds().min, Vec2::new(3.0, 4.0));
        assert_eq!(d.get(ids[1]).unwrap().bounds().min, Vec2::new(10.0, 0.0));
        assert_eq!(d.get(ids[2]).unwrap().bounds().min, Vec2::new(23.0, 4.0));
        assert_eq!(group_of(&d, ids[1]), Some(g), "sigue en el grupo");
    }

    #[test]
    fn normalize_dissolves_singletons() {
        let (mut d, ids) = rect_doc(3);
        d.get_mut(ids[0]).unwrap().group = Some(50);
        d.get_mut(ids[1]).unwrap().group = Some(60);
        d.get_mut(ids[2]).unwrap().group = Some(60);
        normalize_groups(&mut d);
        assert_eq!(group_of(&d, ids[0]), None);
        assert_eq!(group_of(&d, ids[1]), Some(60));
    }

    #[test]
    fn paste_same_position_when_free_and_offset_when_taken() {
        let (mut d, ids) = rect_doc(2);
        let clip = copy_shapes(&d, &[ids[1], ids[0], 999]);
        assert_eq!(
            clip.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![ids[0], ids[1]],
            "en orden z"
        );
        // Los originales siguen ahí: se desplaza.
        assert_eq!(paste_offset(&d, &clip), Vec2::new(10.0, 10.0));
        // Tras cortar (borrar) el sitio está libre: misma posición.
        delete(&mut d, &ids);
        assert_eq!(paste_offset(&d, &clip), Vec2::ZERO);
        let new = paste(&mut d, &clip, Vec2::ZERO);
        assert_eq!(d.get(new[0]).unwrap().bounds(), clip[0].bounds());
        assert_eq!(d.get(new[1]).unwrap().name, clip[1].name);
        assert_eq!(order(&d), new, "se apilan arriba en el mismo orden");
    }

    #[test]
    fn consecutive_pastes_shift_each_time() {
        let (mut d, ids) = rect_doc(1);
        let clip = copy_shapes(&d, &ids);
        let o1 = paste_offset(&d, &clip);
        let p1 = paste(&mut d, &clip, o1);
        let o2 = paste_offset(&d, &clip);
        let p2 = paste(&mut d, &clip, o2);
        assert_eq!((o1, o2), (Vec2::new(10.0, 10.0), Vec2::new(20.0, 20.0)));
        assert_eq!(d.get(p1[0]).unwrap().bounds().min, Vec2::new(10.0, 10.0));
        assert_eq!(d.get(p2[0]).unwrap().bounds().min, Vec2::new(20.0, 20.0));
    }

    #[test]
    fn paste_offset_is_bounded() {
        let (mut d, ids) = rect_doc(1);
        let clip = copy_shapes(&d, &ids);
        // Ocupa todos los sitios posibles: debe terminar igualmente.
        for k in 1..=(PASTE_MAX_STEPS + 1) {
            let mut c = clip[0].clone();
            c.id = d.alloc_id();
            c.kind
                .map_points(|p| p + Vec2::new(k as f32 * 10.0, k as f32 * 10.0));
            d.shapes.push(c);
        }
        let o = paste_offset(&d, &clip);
        assert_eq!(o.x, (PASTE_MAX_STEPS + 1) as f32 * 10.0);
    }

    #[test]
    fn paste_remaps_groups_and_ids_are_unique() {
        let (mut d, ids) = rect_doc(4);
        let g = group(&mut d, &[ids[0], ids[1]]).unwrap();
        let clip = copy_shapes(&d, &[ids[0], ids[1], ids[2]]);
        let new = paste(&mut d, &clip, Vec2::new(5.0, 5.0));
        assert_eq!(new.len(), 3);
        let (ga, gb) = (group_of(&d, new[0]), group_of(&d, new[1]));
        assert!(ga.is_some() && ga == gb && ga != Some(g));
        assert_eq!(group_of(&d, new[2]), None);
        assert_eq!(group_of(&d, ids[0]), Some(g), "el original sigue igual");
        let mut all: Vec<u64> = d.shapes.iter().map(|s| s.id).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), d.shapes.len(), "ids únicos");
        assert!(d.next_id > ga.unwrap() && d.next_id > *all.last().unwrap());
        // Pegar solo un miembro de un grupo lo deja suelto.
        let one = copy_shapes(&d, &[ids[0]]);
        let p = paste(&mut d, &one, Vec2::ZERO);
        assert_eq!(group_of(&d, p[0]), None);
    }

    #[test]
    fn paste_empty_clipboard_changes_nothing() {
        let (mut d, _) = rect_doc(2);
        let snap = d.clone();
        assert_eq!(paste_offset(&d, &[]), Vec2::ZERO);
        assert!(paste(&mut d, &[], Vec2::ZERO).is_empty());
        assert_eq!(d, snap);
    }

    fn rects(specs: &[(f32, f32, f32, f32)]) -> (Document, Vec<u64>) {
        let mut d = Document::new();
        let ids = specs
            .iter()
            .map(|&(x, y, w, h)| {
                d.add(
                    ShapeKind::Rect {
                        rect: Rect::from_xywh(x, y, w, h),
                    },
                    Style::default(),
                )
            })
            .collect();
        (d, ids)
    }

    fn bb(d: &Document, id: u64) -> Rect {
        d.get(id).unwrap().bounds()
    }

    #[test]
    fn six_alignments() {
        // A 10x10 en (0,0) y B 20x40 en (30,20): el rectángulo total es (0,0)-(50,60).
        let spec = [(0.0, 0.0, 10.0, 10.0), (30.0, 20.0, 20.0, 40.0)];
        // (alineación, min de A, min de B)
        let cases = [
            (Align::Left, (0.0, 0.0), (0.0, 20.0)),
            (Align::Right, (40.0, 0.0), (30.0, 20.0)),
            (Align::CenterH, (20.0, 0.0), (15.0, 20.0)),
            (Align::Top, (0.0, 0.0), (30.0, 0.0)),
            (Align::Bottom, (0.0, 50.0), (30.0, 20.0)),
            (Align::CenterV, (0.0, 25.0), (30.0, 10.0)),
        ];
        for (how, a, b) in cases {
            let (mut d, ids) = rects(&spec);
            assert!(align(&mut d, &ids, how), "{how:?}");
            assert_eq!(bb(&d, ids[0]).min, Vec2::new(a.0, a.1), "A {how:?}");
            assert_eq!(bb(&d, ids[1]).min, Vec2::new(b.0, b.1), "B {how:?}");
            // Ya alineado: segunda vez no cambia nada.
            assert!(!align(&mut d, &ids, how), "{how:?} repetido");
        }
    }

    #[test]
    fn align_needs_two_units_and_ignores_locked_hidden() {
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 10.0, 10.0),
            (30.0, 0.0, 10.0, 10.0),
            (60.0, 0.0, 10.0, 10.0),
        ]);
        let snap = d.clone();
        assert!(!align(&mut d, &[ids[0]], Align::Top));
        assert!(!align(&mut d, &[], Align::Top));
        // Con una bloqueada y otra oculta solo queda 1 unidad válida.
        d.get_mut(ids[1]).unwrap().locked = true;
        d.get_mut(ids[2]).unwrap().visible = false;
        assert!(!align(&mut d, &ids, Align::Left));
        assert_eq!(
            d.shapes.iter().map(|s| s.kind.clone()).collect::<Vec<_>>(),
            snap.shapes
                .iter()
                .map(|s| s.kind.clone())
                .collect::<Vec<_>>()
        );
        // La bloqueada no cuenta para el rectángulo ni se mueve.
        let (mut d, ids) = rects(&[
            (10.0, 0.0, 10.0, 10.0),
            (50.0, 5.0, 10.0, 10.0),
            (200.0, 0.0, 10.0, 10.0),
        ]);
        d.get_mut(ids[2]).unwrap().locked = true;
        assert!(align(&mut d, &ids, Align::Left));
        assert_eq!(bb(&d, ids[1]).min.x, 10.0);
        assert_eq!(bb(&d, ids[2]).min.x, 200.0);
    }

    #[test]
    fn group_aligns_as_block() {
        let (mut d, ids) = rects(&[
            (100.0, 0.0, 10.0, 10.0),
            (130.0, 20.0, 10.0, 10.0),
            (0.0, 50.0, 10.0, 10.0),
        ]);
        group(&mut d, &[ids[0], ids[1]]).unwrap();
        assert!(align(&mut d, &ids, Align::Left));
        // El grupo entero se desplaza -100; las posiciones relativas siguen igual.
        assert_eq!(bb(&d, ids[0]).min, Vec2::new(0.0, 0.0));
        assert_eq!(bb(&d, ids[1]).min, Vec2::new(30.0, 20.0));
        assert_eq!(bb(&d, ids[2]).min.x, 0.0);
        // Un grupo con un solo miembro seleccionado cuenta como una unidad.
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 5.0, 5.0),
            (20.0, 0.0, 5.0, 5.0),
            (40.0, 9.0, 5.0, 5.0),
        ]);
        group(&mut d, &[ids[0], ids[1]]).unwrap();
        assert!(align(&mut d, &[ids[1], ids[2]], Align::Top));
        assert_eq!(bb(&d, ids[1]).min.y, 0.0);
        assert_eq!(bb(&d, ids[2]).min.y, 0.0);
    }

    #[test]
    fn distribute_equal_gaps_and_fixed_ends() {
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 10.0, 10.0),
            (15.0, 0.0, 20.0, 10.0),
            (40.0, 0.0, 10.0, 10.0),
            (100.0, 0.0, 30.0, 10.0),
        ]);
        assert!(distribute(&mut d, &ids, Axis::Horizontal));
        let r: Vec<Rect> = ids.iter().map(|&i| bb(&d, i)).collect();
        assert_eq!(r[0].min.x, 0.0);
        assert_eq!(r[3].min.x, 100.0);
        // Huecos: (130 - 0 - (10+20+10+30)) / 3 = 20.
        let g1 = r[1].min.x - r[0].max.x;
        let g2 = r[2].min.x - r[1].max.x;
        let g3 = r[3].min.x - r[2].max.x;
        assert!((g1 - 20.0).abs() < 1e-4 && (g2 - g1).abs() < 1e-4 && (g3 - g1).abs() < 1e-4);
        assert!(!distribute(&mut d, &ids, Axis::Horizontal), "ya repartido");
    }

    #[test]
    fn distribute_vertical_orders_by_position_not_selection() {
        let (mut d, ids) = rects(&[
            (0.0, 90.0, 10.0, 10.0),
            (0.0, 0.0, 10.0, 10.0),
            (0.0, 20.0, 10.0, 10.0),
        ]);
        // ids[1] arriba, ids[2] en medio, ids[0] abajo.
        assert!(distribute(&mut d, &ids, Axis::Vertical));
        assert_eq!(bb(&d, ids[1]).min.y, 0.0);
        assert_eq!(bb(&d, ids[2]).min.y, 45.0);
        assert_eq!(bb(&d, ids[0]).min.y, 90.0);
    }

    #[test]
    fn distribute_needs_three_units_and_moves_group_whole() {
        let (mut d, ids) = rects(&[(0.0, 0.0, 10.0, 10.0), (50.0, 0.0, 10.0, 10.0)]);
        assert!(!distribute(&mut d, &ids, Axis::Horizontal));
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 10.0, 10.0),
            (12.0, 0.0, 10.0, 10.0),
            (22.0, 0.0, 10.0, 10.0),
            (100.0, 0.0, 10.0, 10.0),
        ]);
        // Los dos del medio son un grupo (una unidad): solo hay 3 unidades.
        group(&mut d, &[ids[1], ids[2]]).unwrap();
        assert!(distribute(&mut d, &ids, Axis::Horizontal));
        // Grupo de ancho 20 (12..32): hueco = (100 - 10 - 20) / 2 = 35 -> empieza en 45.
        assert_eq!(bb(&d, ids[1]).min.x, 45.0);
        assert_eq!(bb(&d, ids[2]).min.x, 55.0, "posición relativa intacta");
        // Bloqueadas: no cuentan (quedan 2 unidades) ni se mueven.
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 10.0, 10.0),
            (12.0, 0.0, 10.0, 10.0),
            (100.0, 0.0, 10.0, 10.0),
        ]);
        d.get_mut(ids[1]).unwrap().locked = true;
        assert!(!distribute(&mut d, &ids, Axis::Horizontal));
        assert_eq!(bb(&d, ids[1]).min.x, 12.0);
    }

    #[test]
    fn distribute_overlapping_units_is_idempotent() {
        // Caso del Evaluador: A=[0,100], M=[5,6], B=[10,20] en el eje X.
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 100.0, 10.0),
            (5.0, 0.0, 1.0, 10.0),
            (10.0, 0.0, 10.0, 10.0),
        ]);
        let (a, m, b) = (ids[0], ids[1], ids[2]);
        assert!(distribute(&mut d, &ids, Axis::Horizontal));
        // Orden por centro: M (5,5), B (15), A (50). No caben (libre < 0): los
        // centros quedan equidistantes entre 5,5 y 50.
        let c = |i: u64| bb(&d, i).center().x;
        assert!((c(m) - 5.5).abs() < 1e-4 && (c(a) - 50.0).abs() < 1e-4);
        assert!((c(b) - 27.75).abs() < 1e-4, "{}", c(b));
        let snap: Vec<Rect> = ids.iter().map(|&i| bb(&d, i)).collect();
        assert!(!distribute(&mut d, &ids, Axis::Horizontal), "2ª pasada");
        assert_eq!(snap, ids.iter().map(|&i| bb(&d, i)).collect::<Vec<_>>());
    }

    #[test]
    fn distribute_negative_free_gives_equidistant_centers() {
        let (mut d, ids) = rects(&[
            (0.0, 0.0, 40.0, 10.0),
            (3.0, 0.0, 30.0, 10.0),
            (6.0, 0.0, 30.0, 10.0),
            (10.0, 0.0, 40.0, 10.0),
        ]);
        assert!(distribute(&mut d, &ids, Axis::Horizontal));
        let mut cs: Vec<f32> = ids.iter().map(|&i| bb(&d, i).center().x).collect();
        cs.sort_by(f32::total_cmp);
        let step = cs[1] - cs[0];
        assert!(step > 0.0);
        assert!(((cs[2] - cs[1]) - step).abs() < 1e-3 && ((cs[3] - cs[2]) - step).abs() < 1e-3);
        assert!(!distribute(&mut d, &ids, Axis::Horizontal));
    }

    #[test]
    fn align_and_distribute_are_idempotent_at_large_coordinates() {
        // Pseudoaleatorio determinista (LCG): coordenadas ~5000, anchos variados y 0.
        let mut seed = 12345u64;
        let mut next = |lo: f32, hi: f32| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            lo + (hi - lo) * ((seed >> 40) as f32 / (1u64 << 24) as f32)
        };
        for case in 0..200 {
            let n = 3 + case % 5;
            let specs: Vec<_> = (0..n)
                .map(|_| {
                    let w = if next(0.0, 1.0) < 0.2 {
                        0.0
                    } else {
                        next(0.1, 300.0)
                    };
                    let h = if next(0.0, 1.0) < 0.2 {
                        0.0
                    } else {
                        next(0.1, 300.0)
                    };
                    (next(4000.0, 6000.0), next(4000.0, 6000.0), w, h)
                })
                .collect();
            for axis in [Axis::Horizontal, Axis::Vertical] {
                let (mut d, ids) = rects(&specs);
                distribute(&mut d, &ids, axis);
                assert!(!distribute(&mut d, &ids, axis), "caso {case} {axis:?}");
            }
            for how in [
                Align::Left,
                Align::CenterH,
                Align::Right,
                Align::Top,
                Align::CenterV,
                Align::Bottom,
            ] {
                let (mut d, ids) = rects(&specs);
                align(&mut d, &ids, how);
                assert!(!align(&mut d, &ids, how), "caso {case} {how:?}");
            }
        }
    }

    #[test]
    fn geometric_ops_keep_stroke_options_unscaled() {
        use crate::model::{Cap, Join};
        let mut d = Document::new();
        let style = Style {
            stroke_width: 3.0,
            cap: Cap::Round,
            join: Join::Bevel,
            dash: [6.0, 2.0],
            ..Style::default()
        };
        let id = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 10.0, 10.0),
            },
            style,
        );
        let old = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        scale_to_bounds(&mut d, &[id], old, Rect::from_xywh(0.0, 0.0, 40.0, 20.0));
        rotate(&mut d, &[id], Vec2::ZERO, 0.5);
        assert_eq!(d.get(id).unwrap().style, style);
    }
}
