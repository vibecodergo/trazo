//! Operaciones puras sobre el documento.
//!
//! Convención: las operaciones geométricas (`translate`, `scale_to_bounds`,
//! `set_position`, `set_size`) ignoran las formas bloqueadas; el resto (borrar,
//! duplicar, orden Z, visibilidad, nombre) actúan sobre cualquier forma. Los ids
//! inexistentes se ignoran sin error.

use crate::geom::{Rect, Vec2};
use crate::hit::Handle;
use crate::model::{Document, Shape};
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
}
