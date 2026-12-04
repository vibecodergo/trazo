//! Integración: geometría (Bézier, distancias, rectángulos).
mod common;

use common::{Rng, approx};
use trazo::geom::{
    cubic_bbox, cubic_point, dist_point_polyline, dist_point_segment, flatten_cubic,
};
use trazo::{Rect, Vec2};

fn random_cubic(rng: &mut Rng) -> [Vec2; 4] {
    [
        rng.vec(-500.0, 500.0),
        rng.vec(-500.0, 500.0),
        rng.vec(-500.0, 500.0),
        rng.vec(-500.0, 500.0),
    ]
}

#[test]
fn bezier_endpoints_exact() {
    let mut rng = Rng::new(1);
    for _ in 0..500 {
        let [p0, c1, c2, p3] = random_cubic(&mut rng);
        assert_eq!(cubic_point(p0, c1, c2, p3, 0.0), p0);
        assert_eq!(cubic_point(p0, c1, c2, p3, 1.0), p3);
        let f = flatten_cubic(p0, c1, c2, p3, 0.5);
        assert_eq!(f[0], p0);
        assert_eq!(*f.last().unwrap(), p3);
        assert!(f.len() >= 2 && f.len() <= 1001);
    }
}

#[test]
fn bezier_bbox_contains_samples_random() {
    let mut rng = Rng::new(2);
    for _ in 0..2000 {
        let [p0, c1, c2, p3] = random_cubic(&mut rng);
        let b = cubic_bbox(p0, c1, c2, p3);
        let b_tol = b.expand(1e-2);
        for i in 0..=256 {
            let q = cubic_point(p0, c1, c2, p3, i as f32 / 256.0);
            assert!(b_tol.contains(q), "bbox {b:?} no contiene {q:?}");
        }
        // Y es ajustado: no más grande que el bbox del polígono de control.
        let hull = Rect::from_points(p0, p3).include(c1).include(c2);
        assert!(hull.expand(1e-3).contains(b.min) && hull.expand(1e-3).contains(b.max));
    }
}

/// Cúbicas "casi cuadráticas" en un eje: el coeficiente cúbico `a` de B'(t) es
/// diminuto pero no nulo (típico tras escalar un arco simétrico con redondeo f32).
fn near_quadratic_arch(eps: f32) -> [Vec2; 4] {
    // y: 0, 100, 100, eps  =>  a = -0 + 300 - 300 + eps = eps; máximo y ~ 75 en t ~ 0.5
    [
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 100.0),
        Vec2::new(100.0, 100.0),
        Vec2::new(100.0, eps),
    ]
}

#[test]
// Regresión: fallaba en 9a0fd6a (cancelación en la fórmula cuadrática); corregido en dbaa6b9.
fn bezier_bbox_near_quadratic_contains_samples() {
    for eps in [1e-2f32, 1e-3, 1e-4, 1e-5, 1e-6] {
        let [p0, c1, c2, p3] = near_quadratic_arch(eps);
        let b = cubic_bbox(p0, c1, c2, p3);
        let top = cubic_point(p0, c1, c2, p3, 0.5);
        assert!(
            b.expand(1e-2).contains(top),
            "eps={eps}: bbox {b:?} no contiene la cima {top:?}"
        );
    }
}

#[test]
fn flatten_respects_tolerance_random() {
    let mut rng = Rng::new(3);
    for k in 0..300 {
        let [p0, c1, c2, p3] = random_cubic(&mut rng);
        let tol = [0.05f32, 0.25, 1.0, 4.0][k % 4];
        let pts = flatten_cubic(p0, c1, c2, p3, tol);
        if pts.len() == 1001 {
            continue; // tope documentado de 1000 segmentos
        }
        for i in 0..=400 {
            let q = cubic_point(p0, c1, c2, p3, i as f32 / 400.0);
            let d = dist_point_polyline(q, &pts);
            assert!(d <= tol * 1.02 + 1e-3, "tol {tol}: desviación {d}");
        }
        // Los vértices interiores están sobre la curva.
        let n = pts.len() - 1;
        for (i, p) in pts.iter().enumerate() {
            let q = cubic_point(p0, c1, c2, p3, i as f32 / n as f32);
            assert!((*p - q).length() < 1e-2);
        }
    }
}

#[test]
fn flatten_degenerate_and_invalid_tolerance() {
    let p = Vec2::new(3.0, 4.0);
    assert_eq!(flatten_cubic(p, p, p, p, 0.1), vec![p, p]);
    let a = Vec2::new(0.0, 0.0);
    let b = Vec2::new(10.0, 10.0);
    for tol in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let f = flatten_cubic(a, Vec2::new(0.0, 10.0), Vec2::new(10.0, 0.0), b, tol);
        assert!(
            f.len() >= 2 && f.len() <= 1001,
            "tol {tol}: {} puntos",
            f.len()
        );
        assert!(f.iter().all(|p| p.is_finite()));
    }
}

#[test]
fn dist_point_segment_degenerate() {
    let a = Vec2::new(5.0, 5.0);
    assert!(approx(
        dist_point_segment(Vec2::new(8.0, 9.0), a, a),
        5.0,
        1e-6
    ));
    assert_eq!(dist_point_segment(a, a, a), 0.0);
    // Casi degenerado (len² por debajo de EPSILON) no debe dar NaN.
    let b = a + Vec2::new(1e-5, 0.0);
    let d = dist_point_segment(Vec2::new(5.0, 8.0), a, b);
    assert!(d.is_finite() && approx(d, 3.0, 1e-4));
    // Segmento normal: proyección interior y extremos.
    let s0 = Vec2::new(0.0, 0.0);
    let s1 = Vec2::new(0.0, 10.0);
    assert!(approx(
        dist_point_segment(Vec2::new(2.0, 5.0), s0, s1),
        2.0,
        1e-6
    ));
    assert!(approx(
        dist_point_segment(Vec2::new(0.0, -3.0), s0, s1),
        3.0,
        1e-6
    ));
    assert!(approx(
        dist_point_segment(Vec2::new(0.0, 14.0), s0, s1),
        4.0,
        1e-6
    ));
    // Simetría en el orden de los extremos.
    let mut rng = Rng::new(4);
    for _ in 0..200 {
        let (p, a, b) = (
            rng.vec(-50.0, 50.0),
            rng.vec(-50.0, 50.0),
            rng.vec(-50.0, 50.0),
        );
        assert!(approx(
            dist_point_segment(p, a, b),
            dist_point_segment(p, b, a),
            1e-3
        ));
    }
    assert_eq!(dist_point_polyline(a, &[]), f32::INFINITY);
    assert!(approx(
        dist_point_polyline(Vec2::new(5.0, 9.0), &[a]),
        4.0,
        1e-6
    ));
}

#[test]
fn rect_normalized() {
    let r = Rect {
        min: Vec2::new(10.0, -2.0),
        max: Vec2::new(-4.0, 7.0),
    };
    let n = r.normalized();
    assert_eq!(n.min, Vec2::new(-4.0, -2.0));
    assert_eq!(n.max, Vec2::new(10.0, 7.0));
    assert_eq!(n.normalized(), n, "idempotente");
    assert!(n.width() >= 0.0 && n.height() >= 0.0);
    assert_eq!(
        Rect::from_xywh(5.0, 5.0, -3.0, -2.0),
        Rect::from_xywh(2.0, 3.0, 3.0, 2.0)
    );
    assert_eq!(
        Rect::from_points(Vec2::new(1.0, 9.0), Vec2::new(4.0, 2.0)).corners()[0],
        Vec2::new(1.0, 2.0)
    );
    // expand negativo que invierte => normalizado
    let e = Rect::from_xywh(0.0, 0.0, 10.0, 10.0).expand(-8.0);
    assert!(e.min.x <= e.max.x && e.min.y <= e.max.y);
}

#[test]
fn bezier_bbox_near_quadratic_random() {
    // Cúbicas cuyo coeficiente cúbico en un eje es casi 0 por construcción.
    let mut rng = Rng::new(5);
    for _ in 0..3000 {
        let p0 = rng.vec(-300.0, 300.0);
        let c1 = rng.vec(-300.0, 300.0);
        let c2 = rng.vec(-300.0, 300.0);
        let tiny = rng.range(-1e-3, 1e-3);
        let p3 = Vec2::new(p0.x - 3.0 * c1.x + 3.0 * c2.x + tiny, rng.range(-300.0, 300.0));
        let b = cubic_bbox(p0, c1, c2, p3).expand(2e-2);
        for i in 0..=256 {
            let q = cubic_point(p0, c1, c2, p3, i as f32 / 256.0);
            assert!(b.contains(q), "bbox {b:?} no contiene {q:?} ({p0:?} {c1:?} {c2:?} {p3:?})");
        }
    }
}
