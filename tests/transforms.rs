//! Integración: operaciones del documento (mover, escalar, tiradores, duplicar,
//! borrar, orden z, posición/tamaño, bloqueadas).
mod common;

use common::{Rng, approx, corners, ids, rect_close};
use trazo::ops::*;
use trazo::{Document, Handle, PathNode, Rect, ShapeKind, Style, Vec2};

fn doc_n(n: usize) -> (Document, Vec<u64>) {
    let mut d = Document::new();
    let v = (0..n)
        .map(|i| {
            d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(i as f32 * 10.0, 0.0, 5.0, 5.0),
                },
                Style::default(),
            )
        })
        .collect();
    (d, v)
}

fn all_kinds() -> (Document, Vec<u64>) {
    let mut d = Document::new();
    let st = Style::default();
    let a = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(0.0, 0.0, 10.0, 20.0),
        },
        st,
    );
    let b = d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(5.0, 5.0, 30.0, 10.0),
        },
        st,
    );
    let c = d.add(
        ShapeKind::Line {
            a: Vec2::new(-10.0, 3.0),
            b: Vec2::new(40.0, 50.0),
        },
        st,
    );
    let e = d.add(
        ShapeKind::Path {
            nodes: vec![
                PathNode {
                    p: Vec2::new(0.0, 0.0),
                    c_in: None,
                    c_out: Some(Vec2::new(0.0, 30.0)),
                },
                PathNode {
                    p: Vec2::new(20.0, 0.0),
                    c_in: Some(Vec2::new(20.0, 30.0)),
                    c_out: None,
                },
            ],
            closed: true,
        },
        st,
    );
    (d, vec![a, b, c, e])
}

#[test]
fn translate_all_kinds() {
    let (mut d, v) = all_kinds();
    let before: Vec<Rect> = d.shapes.iter().map(|s| s.bounds()).collect();
    let delta = Vec2::new(12.5, -7.25);
    translate(&mut d, &v, delta);
    for (s, b) in d.shapes.iter().zip(before) {
        assert!(
            rect_close(s.bounds(), b.translate(delta), 1e-4),
            "{}",
            s.name
        );
    }
    // Ida y vuelta
    translate(&mut d, &v, -delta);
    let (orig, _) = all_kinds();
    for (s, o) in d.shapes.iter().zip(&orig.shapes) {
        assert!(rect_close(s.bounds(), o.bounds(), 1e-4));
    }
    // Ids inexistentes se ignoran
    translate(&mut d, &[999], delta);
}

#[test]
fn scale_to_bounds_corners_map_exactly() {
    let mut rng = Rng::new(20);
    let mut worst = 0.0f32;
    for _ in 0..2000 {
        let mut d = Document::new();
        let old = Rect::from_xywh(
            rng.range(-500.0, 500.0),
            rng.range(-500.0, 500.0),
            rng.range(0.5, 300.0),
            rng.range(0.5, 300.0),
        );
        let new = Rect::from_xywh(
            rng.range(-500.0, 500.0),
            rng.range(-500.0, 500.0),
            rng.range(0.5, 300.0),
            rng.range(0.5, 300.0),
        );
        let id = d.add(ShapeKind::Rect { rect: old }, Style::default());
        scale_to_bounds(&mut d, &[id], old, new);
        let got = d.get(id).unwrap().bounds();
        worst = worst
            .max((got.min - new.min).length())
            .max((got.max - new.max).length());
        assert_eq!(got.min, new.min, "la esquina min debe mapear exacto");
        // La esquina max pasa por n_min + (o_max - o_min) * (n_len / o_len): error de ulp.
        assert!(rect_close(got, new, 1e-3), "{got:?} vs {new:?}");
    }
    assert!(worst < 1e-3, "error máximo {worst}");
}

#[test]
fn scale_to_bounds_maps_curves_and_bbox() {
    let (mut d, v) = all_kinds();
    let old = selection_bounds(&d, &v).unwrap();
    let new = Rect::from_xywh(100.0, 200.0, old.width() * 2.0, old.height() * 0.5);
    scale_to_bounds(&mut d, &v, old, new);
    let got = selection_bounds(&d, &v).unwrap();
    assert!(rect_close(got, new, 1e-3), "{got:?} vs {new:?}");
    // El grosor del trazo no se escala (D10.5)
    assert!(d.shapes.iter().all(|s| s.style.stroke_width == 2.0));
    // Eje de tamaño 0 solo se traslada
    let mut d = Document::new();
    let l = d.add(
        ShapeKind::Line {
            a: Vec2::new(0.0, 5.0),
            b: Vec2::new(10.0, 5.0),
        },
        Style::default(),
    );
    let ob = d.get(l).unwrap().bounds();
    scale_to_bounds(&mut d, &[l], ob, Rect::from_xywh(20.0, 30.0, 40.0, 99.0));
    assert_eq!(
        d.get(l).unwrap().bounds(),
        Rect::from_xywh(20.0, 30.0, 40.0, 0.0)
    );
}

/// Comprueba que el lado/esquina opuesto al tirador queda fijo.
fn opposite_fixed(old: Rect, h: Handle, r: Rect) {
    if !r.min.x.is_finite() {
        panic!()
    }
    match h.x_side() {
        -1 => assert!(approx(r.max.x, old.max.x, 1e-3) || approx(r.min.x, old.max.x, 1e-3)),
        1 => assert!(approx(r.min.x, old.min.x, 1e-3) || approx(r.max.x, old.min.x, 1e-3)),
        _ => {}
    }
    match h.y_side() {
        -1 => assert!(approx(r.max.y, old.max.y, 1e-3) || approx(r.min.y, old.max.y, 1e-3)),
        1 => assert!(approx(r.min.y, old.min.y, 1e-3) || approx(r.max.y, old.min.y, 1e-3)),
        _ => {}
    }
}

#[test]
fn resize_with_handle_all_eight_no_ratio() {
    let b = Rect::from_xywh(100.0, 100.0, 200.0, 100.0);
    // Arrastrar cada tirador 30 px hacia fuera en su dirección.
    let cases = [
        (
            Handle::TopLeft,
            Vec2::new(70.0, 70.0),
            Rect::from_xywh(70.0, 70.0, 230.0, 130.0),
        ),
        (
            Handle::Top,
            Vec2::new(0.0, 70.0),
            Rect::from_xywh(100.0, 70.0, 200.0, 130.0),
        ),
        (
            Handle::TopRight,
            Vec2::new(330.0, 70.0),
            Rect::from_xywh(100.0, 70.0, 230.0, 130.0),
        ),
        (
            Handle::Right,
            Vec2::new(330.0, -999.0),
            Rect::from_xywh(100.0, 100.0, 230.0, 100.0),
        ),
        (
            Handle::BottomRight,
            Vec2::new(330.0, 230.0),
            Rect::from_xywh(100.0, 100.0, 230.0, 130.0),
        ),
        (
            Handle::Bottom,
            Vec2::new(999.0, 230.0),
            Rect::from_xywh(100.0, 100.0, 200.0, 130.0),
        ),
        (
            Handle::BottomLeft,
            Vec2::new(70.0, 230.0),
            Rect::from_xywh(70.0, 100.0, 230.0, 130.0),
        ),
        (
            Handle::Left,
            Vec2::new(70.0, 0.0),
            Rect::from_xywh(70.0, 100.0, 230.0, 100.0),
        ),
    ];
    for (h, pt, exp) in cases {
        let r = resize_with_handle(b, h, pt, false);
        assert_eq!(r, exp, "{h:?}");
        opposite_fixed(b, h, r);
    }
    // Arrastrar el tirador a su propia posición no cambia nada.
    for (h, p) in trazo::hit::handle_positions(&b) {
        assert_eq!(resize_with_handle(b, h, p, false), b, "{h:?}");
        assert_eq!(resize_with_handle(b, h, p, true), b, "{h:?} keep_ratio");
    }
}

#[test]
fn resize_with_handle_flip() {
    let b = Rect::from_xywh(0.0, 0.0, 100.0, 50.0);
    // Cruzar el ancla en cada tirador: normalizado y anclado.
    assert_eq!(
        resize_with_handle(b, Handle::Left, Vec2::new(130.0, 0.0), false),
        Rect::from_xywh(100.0, 0.0, 30.0, 50.0)
    );
    assert_eq!(
        resize_with_handle(b, Handle::Top, Vec2::new(0.0, 80.0), false),
        Rect::from_xywh(0.0, 50.0, 100.0, 30.0)
    );
    assert_eq!(
        resize_with_handle(b, Handle::Bottom, Vec2::new(0.0, -20.0), false),
        Rect::from_xywh(0.0, -20.0, 100.0, 20.0)
    );
    assert_eq!(
        resize_with_handle(b, Handle::BottomRight, Vec2::new(-10.0, -10.0), false),
        Rect::from_xywh(-10.0, -10.0, 10.0, 10.0)
    );
    assert_eq!(
        resize_with_handle(b, Handle::TopLeft, Vec2::new(150.0, 70.0), false),
        Rect::from_xywh(100.0, 50.0, 50.0, 20.0)
    );
    // Con proporción y volteo: tamaño proporcional, al otro lado del ancla.
    let r = resize_with_handle(b, Handle::BottomRight, Vec2::new(-200.0, -10.0), true);
    assert!(
        rect_close(r, Rect::from_xywh(-200.0, -100.0, 200.0, 100.0), 1e-3),
        "{r:?}"
    );
    let r = resize_with_handle(b, Handle::Right, Vec2::new(-50.0, 0.0), true);
    assert!(
        rect_close(r, Rect::from_xywh(-50.0, 12.5, 50.0, 25.0), 1e-3),
        "{r:?}"
    );
    // Todos normalizados
    let mut rng = Rng::new(21);
    for _ in 0..2000 {
        let h = Handle::ALL[rng.below(8)];
        let r = resize_with_handle(b, h, rng.vec(-300.0, 300.0), rng.bool());
        assert!(r.min.x <= r.max.x && r.min.y <= r.max.y);
        opposite_fixed(b, h, r);
    }
}

#[test]
fn resize_with_handle_keep_ratio_all_eight() {
    let b = Rect::from_xywh(0.0, 0.0, 200.0, 100.0);
    let ratio = 2.0;
    let mut rng = Rng::new(22);
    for _ in 0..2000 {
        let h = Handle::ALL[rng.below(8)];
        let pt = rng.vec(-400.0, 600.0);
        let r = resize_with_handle(b, h, pt, true);
        if r.height() > 1e-3 {
            assert!(
                approx(r.width() / r.height(), ratio, 1e-3),
                "{h:?} {pt:?} -> {r:?}"
            );
        }
        opposite_fixed(b, h, r);
        // En los lados la otra dimensión queda centrada respecto al original.
        if !h.is_corner() {
            if h.x_side() != 0 {
                assert!(approx(r.center().y, b.center().y, 1e-3));
            } else {
                assert!(approx(r.center().x, b.center().x, 1e-3));
            }
        }
    }
    // Esquinas: el cursor nunca queda fuera del rectángulo resultante en el eje dominante.
    let r = resize_with_handle(b, Handle::BottomRight, Vec2::new(300.0, 120.0), true);
    assert_eq!(r, Rect::from_xywh(0.0, 0.0, 300.0, 150.0));
    let r = resize_with_handle(b, Handle::TopLeft, Vec2::new(0.0, -100.0), true);
    assert_eq!(r, Rect::from_xywh(-200.0, -100.0, 400.0, 200.0));
}

#[test]
fn duplicate_ids_position_names() {
    let (mut d, v) = doc_n(4);
    d.get_mut(v[1]).unwrap().locked = true;
    d.get_mut(v[1]).unwrap().name = "Fondo".into();
    let next_before = d.next_id;
    let new = duplicate(&mut d, &[v[1], v[3], 999], Vec2::new(10.0, 10.0));
    assert_eq!(new.len(), 2);
    // Ids nuevos, únicos, >= next_id anterior
    let mut all = ids(&d);
    all.sort();
    all.dedup();
    assert_eq!(all.len(), d.shapes.len(), "ids únicos");
    assert!(new.iter().all(|&n| n >= next_before && !v.contains(&n)));
    assert!(d.next_id > *new.iter().max().unwrap());
    // Cada copia justo encima de su original
    assert_eq!(ids(&d), vec![v[0], v[1], new[0], v[2], v[3], new[1]]);
    // Nombre y desplazamiento
    assert_eq!(d.get(new[0]).unwrap().name, "Fondo copia");
    assert_eq!(
        d.get(new[1]).unwrap().name,
        format!("Rectángulo {} copia", v[3])
    );
    assert_eq!(
        d.get(new[1]).unwrap().bounds(),
        d.get(v[3])
            .unwrap()
            .bounds()
            .translate(Vec2::new(10.0, 10.0))
    );
    // D10.4: duplicar una bloqueada está permitido; la copia se desplaza.
    assert_eq!(d.get(new[0]).unwrap().bounds().min, Vec2::new(20.0, 10.0));
    // Duplicado contiguo
    let (mut d, v) = doc_n(3);
    let new = duplicate(&mut d, &[v[0], v[1]], Vec2::ZERO);
    assert_eq!(ids(&d), vec![v[0], new[0], v[1], new[1], v[2]]);
    // Selección vacía
    assert!(duplicate(&mut d, &[], Vec2::ZERO).is_empty());
}

#[test]
fn delete_shapes() {
    let (mut d, v) = doc_n(5);
    d.get_mut(v[2]).unwrap().locked = true;
    delete(&mut d, &[v[0], v[2], v[4], 12345]);
    assert_eq!(
        ids(&d),
        vec![v[1], v[3]],
        "D10.4: las bloqueadas se pueden borrar"
    );
    delete(&mut d, &[]);
    assert_eq!(d.shapes.len(), 2);
    // Borrar no reutiliza ids
    let id = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
        },
        Style::default(),
    );
    assert_eq!(id, 6);
}

#[test]
fn z_order_multi_non_contiguous() {
    // [1,2,3,4,5,6], selección {1,3,5}
    let (mut d, _) = doc_n(6);
    bring_forward(&mut d, &[1, 3, 5]);
    assert_eq!(ids(&d), vec![2, 1, 4, 3, 6, 5]);
    send_backward(&mut d, &[1, 3, 5]);
    assert_eq!(ids(&d), vec![1, 2, 3, 4, 5, 6]);
    // Con la de arriba seleccionada: {2, 6}
    bring_forward(&mut d, &[2, 6]);
    assert_eq!(ids(&d), vec![1, 3, 2, 4, 5, 6]);
    send_backward(&mut d, &[1, 4]);
    assert_eq!(ids(&d), vec![1, 3, 4, 2, 5, 6]);
    bring_to_front(&mut d, &[3, 2]);
    assert_eq!(ids(&d), vec![1, 4, 5, 6, 3, 2], "orden relativo conservado");
    send_to_back(&mut d, &[6, 4]);
    assert_eq!(ids(&d), vec![4, 6, 1, 5, 3, 2]);
    // Subir N veces la selección no contigua termina con ella arriba en su orden relativo.
    let (mut d, _) = doc_n(6);
    for _ in 0..10 {
        bring_forward(&mut d, &[1, 4]);
    }
    assert_eq!(ids(&d), vec![2, 3, 5, 6, 1, 4]);
    for _ in 0..10 {
        send_backward(&mut d, &[6, 2]);
    }
    assert_eq!(ids(&d)[..2], [2, 6]);
    // Propiedad: las operaciones z son permutaciones.
    let mut rng = Rng::new(23);
    let (mut d, _) = doc_n(8);
    for _ in 0..500 {
        let sel: Vec<u64> = (1..=8).filter(|_| rng.bool()).collect();
        match rng.below(4) {
            0 => bring_forward(&mut d, &sel),
            1 => send_backward(&mut d, &sel),
            2 => bring_to_front(&mut d, &sel),
            _ => send_to_back(&mut d, &sel),
        }
        let mut s = ids(&d);
        s.sort();
        assert_eq!(s, (1..=8).collect::<Vec<u64>>());
    }
}

#[test]
fn set_position_and_size() {
    let (mut d, v) = all_kinds();
    for &id in &v {
        assert!(set_position(&mut d, id, -33.0, 44.5));
        let b = d.get(id).unwrap().bounds();
        assert!(
            approx(b.min.x, -33.0, 1e-3) && approx(b.min.y, 44.5, 1e-3),
            "{id}: {b:?}"
        );
        assert!(set_size(&mut d, id, 77.0, 22.0));
        let b2 = d.get(id).unwrap().bounds();
        assert!(
            approx(b2.width(), 77.0, 1e-3) && approx(b2.height(), 22.0, 1e-3),
            "{id}: {b2:?}"
        );
        assert!(
            approx(b2.min.x, -33.0, 1e-3) && approx(b2.min.y, 44.5, 1e-3),
            "tamaño desde la esquina sup-izq"
        );
    }
    // Valores no finitos e ids inexistentes
    assert!(!set_position(&mut d, v[0], f32::NAN, 0.0));
    assert!(!set_size(&mut d, v[0], 10.0, f32::INFINITY));
    assert!(!set_position(&mut d, 999, 0.0, 0.0));
    assert!(!set_size(&mut d, 999, 1.0, 1.0));
    // Tamaño mínimo 1
    assert!(set_size(&mut d, v[0], 0.0, -5.0));
    let b = d.get(v[0]).unwrap().bounds();
    assert_eq!((b.width(), b.height()), (1.0, 1.0));
}

#[test]
fn locked_shapes_not_moved_or_scaled() {
    let (mut d, v) = all_kinds();
    for &id in &v {
        set_locked(&mut d, id, true);
    }
    let snap = d.clone();
    translate(&mut d, &v, Vec2::new(5.0, 5.0));
    scale_to_bounds(
        &mut d,
        &v,
        Rect::from_xywh(0.0, 0.0, 10.0, 10.0),
        Rect::from_xywh(0.0, 0.0, 50.0, 50.0),
    );
    for &id in &v {
        assert!(!set_position(&mut d, id, 1.0, 1.0));
        assert!(!set_size(&mut d, id, 3.0, 3.0));
    }
    assert_eq!(d, snap);
    // Sí se pueden renombrar, ocultar, reordenar (D10.4)
    assert!(rename(&mut d, v[0], "X"));
    assert!(set_visible(&mut d, v[0], false));
    bring_to_front(&mut d, &[v[0]]);
    assert_eq!(*ids(&d).last().unwrap(), v[0]);
    // Mezcla: solo se mueven las no bloqueadas
    set_locked(&mut d, v[1], false);
    let b1 = d.get(v[1]).unwrap().bounds();
    let b2 = d.get(v[2]).unwrap().bounds();
    translate(&mut d, &v, Vec2::new(1.0, 2.0));
    assert_eq!(
        d.get(v[1]).unwrap().bounds(),
        b1.translate(Vec2::new(1.0, 2.0))
    );
    assert_eq!(d.get(v[2]).unwrap().bounds(), b2);
}

#[test]
fn path_with_controls_translates_controls() {
    let mut d = Document::new();
    let id = d.add(
        ShapeKind::Path {
            nodes: vec![PathNode {
                p: Vec2::new(1.0, 1.0),
                c_in: Some(Vec2::new(0.0, 0.0)),
                c_out: Some(Vec2::new(2.0, 2.0)),
            }],
            closed: false,
        },
        Style::default(),
    );
    translate(&mut d, &[id], Vec2::new(10.0, 0.0));
    let ShapeKind::Path { nodes, .. } = &d.get(id).unwrap().kind else {
        panic!()
    };
    assert_eq!(nodes[0].c_in, Some(Vec2::new(10.0, 0.0)));
    assert_eq!(nodes[0].c_out, Some(Vec2::new(12.0, 2.0)));
    let _ = corners(&[]);
}
