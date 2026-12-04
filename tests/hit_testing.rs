//! Integración: hit-testing por forma, orden z, marquesina y tiradores.
mod common;

use common::{corners, fill_only, stroke_only};
use trazo::geom::cubic_point;
use trazo::hit::{handle_positions, hit_handle, hit_test, marquee_select, shape_hit};
use trazo::{Color, Document, Handle, PathNode, Rect, ShapeKind, Style, Vec2};

const K: Color = Color::BLACK;

fn single(kind: ShapeKind, style: Style) -> (Document, u64) {
    let mut d = Document::new();
    let id = d.add(kind, style);
    (d, id)
}

#[test]
fn rect_filled_and_stroke_only() {
    let r = Rect::from_xywh(10.0, 10.0, 80.0, 40.0);
    let (d, id) = single(ShapeKind::Rect { rect: r }, fill_only(K));
    assert_eq!(hit_test(&d, Vec2::new(50.0, 30.0), 0.0), Some(id));
    assert_eq!(
        hit_test(&d, Vec2::new(10.0, 10.0), 0.0),
        Some(id),
        "esquina"
    );
    assert_eq!(hit_test(&d, Vec2::new(91.5, 30.0), 1.0), None);
    assert_eq!(
        hit_test(&d, Vec2::new(90.9, 30.0), 1.0),
        Some(id),
        "tolerancia"
    );

    let (d, id) = single(ShapeKind::Rect { rect: r }, stroke_only(K, 4.0));
    assert_eq!(
        hit_test(&d, Vec2::new(50.0, 30.0), 1.0),
        None,
        "interior hueco"
    );
    assert_eq!(
        hit_test(&d, Vec2::new(50.0, 12.9), 1.0),
        Some(id),
        "dentro del trazo"
    );
    assert_eq!(
        hit_test(&d, Vec2::new(50.0, 7.1), 1.0),
        Some(id),
        "fuera, dentro del trazo"
    );
    assert_eq!(hit_test(&d, Vec2::new(50.0, 6.9), 1.0), None);
}

#[test]
fn ellipse_filled_and_stroke_only() {
    let r = Rect::from_xywh(0.0, 0.0, 200.0, 100.0);
    let (d, id) = single(ShapeKind::Ellipse { rect: r }, fill_only(K));
    assert_eq!(hit_test(&d, Vec2::new(100.0, 50.0), 0.0), Some(id));
    assert_eq!(hit_test(&d, Vec2::new(199.0, 50.0), 0.0), Some(id));
    assert_eq!(
        hit_test(&d, Vec2::new(10.0, 10.0), 0.5),
        None,
        "esquina del bbox"
    );

    let (d, id) = single(ShapeKind::Ellipse { rect: r }, stroke_only(K, 2.0));
    assert_eq!(hit_test(&d, Vec2::new(100.0, 50.0), 1.0), None);
    assert_eq!(hit_test(&d, Vec2::new(100.0, 0.5), 1.0), Some(id));
    assert_eq!(hit_test(&d, Vec2::new(0.0, 50.0), 1.0), Some(id));
    // Punto a 45°: sobre la elipse ideal
    let a = std::f32::consts::FRAC_PI_4;
    let p = Vec2::new(100.0 + 100.0 * a.cos(), 50.0 + 50.0 * a.sin());
    assert_eq!(hit_test(&d, p, 1.0), Some(id));
}

#[test]
fn line_never_filled() {
    let (d, id) = single(
        ShapeKind::Line {
            a: Vec2::new(0.0, 0.0),
            b: Vec2::new(100.0, 100.0),
        },
        Style {
            fill: Some(K),
            stroke: Some(K),
            stroke_width: 2.0, ..Style::default()
        },
    );
    assert_eq!(hit_test(&d, Vec2::new(50.0, 50.0), 0.5), Some(id));
    assert_eq!(
        hit_test(&d, Vec2::new(70.0, 30.0), 0.5),
        None,
        "la línea no tiene interior"
    );
    assert_eq!(
        hit_test(&d, Vec2::new(-1.0, -1.0), 1.0),
        Some(id),
        "extremo con tolerancia"
    );
    assert_eq!(hit_test(&d, Vec2::new(-3.0, -3.0), 1.0), None);
}

#[test]
fn path_closed_open_filled() {
    let tri = corners(&[(0.0, 0.0), (100.0, 0.0), (50.0, 100.0)]);
    let (d, id) = single(
        ShapeKind::Path {
            nodes: tri.clone(),
            closed: true,
        },
        fill_only(K),
    );
    assert_eq!(hit_test(&d, Vec2::new(50.0, 40.0), 0.5), Some(id));
    assert_eq!(hit_test(&d, Vec2::new(10.0, 80.0), 0.5), None);
    // D10.2: ruta abierta con relleno => se rellena cerrada implícitamente.
    let (d, id) = single(
        ShapeKind::Path {
            nodes: tri.clone(),
            closed: false,
        },
        fill_only(K),
    );
    assert_eq!(hit_test(&d, Vec2::new(50.0, 40.0), 0.5), Some(id));
    // Ruta abierta solo trazo: el lado de cierre no existe.
    let (d, _) = single(
        ShapeKind::Path {
            nodes: tri,
            closed: false,
        },
        stroke_only(K, 2.0),
    );
    assert_eq!(hit_test(&d, Vec2::new(25.0, 50.0), 0.5), None);
}

#[test]
fn curved_path_hit_on_curve() {
    let nodes = vec![
        PathNode {
            p: Vec2::new(0.0, 0.0),
            c_in: None,
            c_out: Some(Vec2::new(0.0, 100.0)),
        },
        PathNode {
            p: Vec2::new(100.0, 0.0),
            c_in: Some(Vec2::new(100.0, 100.0)),
            c_out: None,
        },
    ];
    let (d, id) = single(
        ShapeKind::Path {
            nodes,
            closed: false,
        },
        stroke_only(K, 1.0),
    );
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let q = cubic_point(
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 100.0),
            Vec2::new(100.0, 100.0),
            Vec2::new(100.0, 0.0),
            t,
        );
        assert_eq!(hit_test(&d, q, 0.5), Some(id), "t={t}");
    }
    assert_eq!(hit_test(&d, Vec2::new(50.0, 40.0), 0.5), None);
}

#[test]
fn concave_path_notch_is_outside() {
    // "U": la muesca (45, 20) está fuera.
    let u = corners(&[
        (30.0, 0.0),
        (60.0, 0.0),
        (60.0, 30.0),
        (50.0, 30.0),
        (50.0, 10.0),
        (40.0, 10.0),
        (40.0, 30.0),
        (30.0, 30.0),
    ]);
    for closed in [true, false] {
        let (d, id) = single(
            ShapeKind::Path {
                nodes: u.clone(),
                closed,
            },
            fill_only(K),
        );
        assert_eq!(
            hit_test(&d, Vec2::new(45.0, 20.0), 0.5),
            None,
            "muesca, closed={closed}"
        );
        assert_eq!(
            hit_test(&d, Vec2::new(45.0, 28.0), 0.5),
            None,
            "muesca, closed={closed}"
        );
        assert_eq!(hit_test(&d, Vec2::new(35.0, 20.0), 0.5), Some(id));
        assert_eq!(hit_test(&d, Vec2::new(55.0, 20.0), 0.5), Some(id));
        assert_eq!(hit_test(&d, Vec2::new(45.0, 5.0), 0.5), Some(id));
    }
}

#[test]
fn hidden_and_locked_ignored() {
    let r = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
    let mut d = Document::new();
    let a = d.add(ShapeKind::Rect { rect: r }, fill_only(K));
    let b = d.add(ShapeKind::Ellipse { rect: r }, fill_only(K));
    let c = d.add(
        ShapeKind::Line {
            a: Vec2::ZERO,
            b: Vec2::new(10.0, 10.0),
        },
        stroke_only(K, 1.0),
    );
    let p = Vec2::new(5.0, 5.0);
    assert_eq!(hit_test(&d, p, 0.5), Some(c));
    d.get_mut(c).unwrap().visible = false;
    assert_eq!(hit_test(&d, p, 0.5), Some(b));
    d.get_mut(b).unwrap().locked = true;
    assert_eq!(hit_test(&d, p, 0.5), Some(a));
    d.get_mut(a).unwrap().locked = true;
    assert_eq!(hit_test(&d, p, 0.5), None);
    // shape_hit en sí no mira visibilidad (es geometría pura).
    assert!(shape_hit(d.get(a).unwrap(), p, 0.0));
    assert!(marquee_select(&d, Rect::from_xywh(-1.0, -1.0, 20.0, 20.0)).is_empty());
}

#[test]
fn z_order_topmost_wins() {
    let mut d = Document::new();
    let ids: Vec<u64> = (0..5)
        .map(|i| {
            d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(i as f32 * 10.0, 0.0, 30.0, 30.0),
                },
                fill_only(K),
            )
        })
        .collect();
    // x = 25 está en las formas 0, 1 y 2 => gana la 2 (más arriba).
    assert_eq!(hit_test(&d, Vec2::new(25.0, 5.0), 0.0), Some(ids[2]));
    trazo::ops::bring_to_front(&mut d, &[ids[0]]);
    assert_eq!(hit_test(&d, Vec2::new(25.0, 5.0), 0.0), Some(ids[0]));
    trazo::ops::send_to_back(&mut d, &[ids[0]]);
    assert_eq!(hit_test(&d, Vec2::new(25.0, 5.0), 0.0), Some(ids[2]));
}

#[test]
fn marquee_selection() {
    let mut d = Document::new();
    let a = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(0.0, 0.0, 10.0, 10.0),
        },
        fill_only(K),
    );
    let b = d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(100.0, 0.0, 10.0, 10.0),
        },
        fill_only(K),
    );
    let c = d.add(
        ShapeKind::Line {
            a: Vec2::new(0.0, 50.0),
            b: Vec2::new(100.0, 50.0),
        },
        stroke_only(K, 1.0),
    );
    let e = d.add(
        ShapeKind::Path {
            nodes: corners(&[(200.0, 200.0), (210.0, 220.0)]),
            closed: false,
        },
        stroke_only(K, 1.0),
    );
    let h = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(5.0, 5.0, 2.0, 2.0),
        },
        fill_only(K),
    );
    d.get_mut(h).unwrap().visible = false;
    // Todo, en orden del documento, sin la oculta.
    assert_eq!(
        marquee_select(&d, Rect::from_xywh(-5.0, -5.0, 500.0, 500.0)),
        vec![a, b, c, e]
    );
    // Arrastre en sentido inverso (rect sin normalizar).
    let inv = Rect {
        min: Vec2::new(105.0, 60.0),
        max: Vec2::new(50.0, -5.0),
    };
    assert_eq!(marquee_select(&d, inv), vec![b, c]);
    // Línea horizontal (bbox de alto 0) tocada por el borde.
    assert_eq!(
        marquee_select(&d, Rect::from_xywh(40.0, 50.0, 5.0, 5.0)),
        vec![c]
    );
    assert!(marquee_select(&d, Rect::from_xywh(300.0, 300.0, 5.0, 5.0)).is_empty());
}

#[test]
fn handles_positions_and_hits() {
    let b = Rect::from_xywh(10.0, 20.0, 100.0, 60.0);
    let pos = handle_positions(&b);
    let expected = [
        (Handle::TopLeft, (10.0, 20.0)),
        (Handle::Top, (60.0, 20.0)),
        (Handle::TopRight, (110.0, 20.0)),
        (Handle::Right, (110.0, 50.0)),
        (Handle::BottomRight, (110.0, 80.0)),
        (Handle::Bottom, (60.0, 80.0)),
        (Handle::BottomLeft, (10.0, 80.0)),
        (Handle::Left, (10.0, 50.0)),
    ];
    for (i, (h, (x, y))) in expected.iter().enumerate() {
        assert_eq!(pos[i], (*h, Vec2::new(*x, *y)));
        assert_eq!(hit_handle(&b, Vec2::new(*x + 1.0, *y - 1.0), 2.0), Some(*h));
    }
    assert_eq!(hit_handle(&b, b.center(), 2.0), None);
    // bbox invertido: mismas posiciones
    let inv = Rect {
        min: b.max,
        max: b.min,
    };
    assert_eq!(handle_positions(&inv), pos);
    // bbox degenerado (punto): no entra en pánico, devuelve una esquina
    let p = Rect::from_point(Vec2::new(5.0, 5.0));
    assert!(
        hit_handle(&p, Vec2::new(5.0, 5.0), 1.0)
            .unwrap()
            .is_corner()
    );
}

#[test]
// Regresión: fallaba en 9a0fd6a (el lado ganaba el empate); corregido en dbaa6b9.
fn handles_tie_prefers_corners() {
    // Documentado en hit_handle: "si varios coinciden gana el más cercano, con
    // preferencia por esquinas en caso de empate".
    let b = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
    // (7.5, 0): Top (5,0) y TopRight (10,0) están ambos a 2.5 (Chebyshev).
    assert_eq!(
        hit_handle(&b, Vec2::new(7.5, 0.0), 3.0),
        Some(Handle::TopRight)
    );
    // (10, 7.5): Right (10,5) y BottomRight (10,10) a 2.5.
    assert_eq!(
        hit_handle(&b, Vec2::new(10.0, 7.5), 3.0),
        Some(Handle::BottomRight)
    );
    // (2.5, 10): Bottom (5,10) y BottomLeft (0,10) a 2.5.
    assert_eq!(
        hit_handle(&b, Vec2::new(2.5, 10.0), 3.0),
        Some(Handle::BottomLeft)
    );
}

#[test]
// Regresión: fallaba en 9a0fd6a (bbox erróneo descartaba la cima); corregido en dbaa6b9.
fn near_symmetric_arch_top_is_hittable() {
    // Arco cuyo extremo final está 1e-5 por encima de 0 (p. ej. tras escalar).
    let nodes = vec![
        PathNode {
            p: Vec2::new(0.0, 0.0),
            c_in: None,
            c_out: Some(Vec2::new(0.0, 100.0)),
        },
        PathNode {
            p: Vec2::new(100.0, 1e-5),
            c_in: Some(Vec2::new(100.0, 100.0)),
            c_out: None,
        },
    ];
    let (d, id) = single(
        ShapeKind::Path {
            nodes,
            closed: false,
        },
        stroke_only(K, 2.0),
    );
    let top = Vec2::new(50.0, 75.0);
    assert!(
        d.get(id).unwrap().bounds().max.y >= 74.9,
        "bounds = {:?}",
        d.get(id).unwrap().bounds()
    );
    assert_eq!(hit_test(&d, top, 1.0), Some(id));
}
