//! Geometría mínima: vectores, rectángulos, curvas Bézier cúbicas.

use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// Vector / punto 2D en coordenadas de mundo o de pantalla.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }

    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }

    pub fn distance(self, o: Vec2) -> f32 {
        (self - o).length()
    }

    pub fn lerp(self, o: Vec2, t: f32) -> Vec2 {
        self + (o - self) * t
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn min(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x.min(o.x), self.y.min(o.y))
    }

    pub fn max(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x.max(o.x), self.y.max(o.y))
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, o: Vec2) {
        *self = *self - o;
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

/// Rectángulo alineado a los ejes. Invariante habitual: `min <= max` por eje
/// (garantizado por `from_points`; los constructores literales no lo comprueban).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    /// Rectángulo normalizado a partir de dos esquinas cualesquiera.
    pub fn from_points(a: Vec2, b: Vec2) -> Self {
        Rect {
            min: a.min(b),
            max: a.max(b),
        }
    }

    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect::from_points(Vec2::new(x, y), Vec2::new(x + w, y + h))
    }

    /// Rectángulo degenerado que contiene un único punto.
    pub fn from_point(p: Vec2) -> Self {
        Rect { min: p, max: p }
    }

    /// Devuelve una copia con `min <= max` en ambos ejes.
    pub fn normalized(self) -> Self {
        Rect::from_points(self.min, self.max)
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    /// Contención con bordes incluidos.
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Intersección con bordes incluidos (rectángulos que se tocan intersectan).
    pub fn intersects(&self, o: &Rect) -> bool {
        self.min.x <= o.max.x
            && o.min.x <= self.max.x
            && self.min.y <= o.max.y
            && o.min.y <= self.max.y
    }

    pub fn union(&self, o: &Rect) -> Rect {
        Rect {
            min: self.min.min(o.min),
            max: self.max.max(o.max),
        }
    }

    /// Amplía el rectángulo a incluir el punto.
    pub fn include(&self, p: Vec2) -> Rect {
        Rect {
            min: self.min.min(p),
            max: self.max.max(p),
        }
    }

    /// Expande `d` en cada lado (negativo encoge; se normaliza si se invierte).
    pub fn expand(&self, d: f32) -> Rect {
        Rect::from_points(self.min - Vec2::new(d, d), self.max + Vec2::new(d, d))
    }

    pub fn translate(&self, d: Vec2) -> Rect {
        Rect {
            min: self.min + d,
            max: self.max + d,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.min.is_finite() && self.max.is_finite()
    }

    /// Las cuatro esquinas en orden: sup-izq, sup-der, inf-der, inf-izq.
    pub fn corners(&self) -> [Vec2; 4] {
        [
            self.min,
            Vec2::new(self.max.x, self.min.y),
            self.max,
            Vec2::new(self.min.x, self.max.y),
        ]
    }
}

/// Distancia de `p` al segmento `a`–`b` (maneja segmentos degenerados).
pub fn dist_point_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq <= f32::EPSILON {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Distancia de `p` a una polilínea (abierta). Infinito si está vacía.
pub fn dist_point_polyline(p: Vec2, pts: &[Vec2]) -> f32 {
    match pts.len() {
        0 => f32::INFINITY,
        1 => p.distance(pts[0]),
        _ => pts
            .windows(2)
            .map(|w| dist_point_segment(p, w[0], w[1]))
            .fold(f32::INFINITY, f32::min),
    }
}

/// Punto de la cúbica de Bézier en el parámetro `t` en [0, 1].
pub fn cubic_point(p0: Vec2, c1: Vec2, c2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let mt = 1.0 - t;
    let a = mt * mt * mt;
    let b = 3.0 * mt * mt * t;
    let c = 3.0 * mt * t * t;
    let d = t * t * t;
    Vec2::new(
        a * p0.x + b * c1.x + c * c2.x + d * p3.x,
        a * p0.y + b * c1.y + c * c2.y + d * p3.y,
    )
}

/// Aplana una cúbica en una polilínea cuya desviación máxima respecto a la curva
/// es aproximadamente `tolerance` (subdivisión uniforme con número de segmentos
/// derivado de la cota de la segunda diferencia del polígono de control;
/// si los controles están a <= `tolerance` de la cuerda se devuelve la cuerda).
/// Incluye ambos extremos. Mínimo 1 segmento, máximo 1000.
pub fn flatten_cubic(p0: Vec2, c1: Vec2, c2: Vec2, p3: Vec2, tolerance: f32) -> Vec<Vec2> {
    let tol = if tolerance.is_finite() && tolerance > 1e-4 {
        tolerance
    } else {
        1e-4
    };
    // La curva está en la envolvente convexa de sus controles: si ambos controles
    // distan <= tol de la cuerda, toda la curva también, y basta un segmento.
    if dist_point_segment(c1, p0, p3).max(dist_point_segment(c2, p0, p3)) <= tol {
        return vec![p0, p3];
    }
    let dd1 = (p0 - c1 * 2.0 + c2).length();
    let dd2 = (c1 - c2 * 2.0 + p3).length();
    let dd = dd1.max(dd2);
    // Cota clásica: error <= (3/4) * dd / n^2  =>  n = sqrt(0.75 * dd / tol).
    let n = (0.75 * dd / tol).sqrt().ceil();
    let n = if n.is_finite() {
        (n as usize).clamp(1, 1000)
    } else {
        1
    };
    let mut out = Vec::with_capacity(n + 1);
    out.push(p0);
    for i in 1..n {
        out.push(cubic_point(p0, c1, c2, p3, i as f32 / n as f32));
    }
    out.push(p3);
    out
}

/// Bbox exacto de una cúbica: extremos más los puntos donde la derivada se anula.
pub fn cubic_bbox(p0: Vec2, c1: Vec2, c2: Vec2, p3: Vec2) -> Rect {
    let mut r = Rect::from_points(p0, p3);
    let mut ts: Vec<f32> = Vec::with_capacity(4);
    for axis in 0..2 {
        let (a0, a1, a2, a3) = if axis == 0 {
            (p0.x, c1.x, c2.x, p3.x)
        } else {
            (p0.y, c1.y, c2.y, p3.y)
        };
        // B'(t)/3 = a t^2 + b t + c, resuelto en f64 con la fórmula estable
        // (evita la cancelación cuando `a` es diminuto frente a `b`).
        let (a0, a1, a2, a3) = (a0 as f64, a1 as f64, a2 as f64, a3 as f64);
        let a = -a0 + 3.0 * a1 - 3.0 * a2 + a3;
        let b = 2.0 * (a0 - 2.0 * a1 + a2);
        let c = a1 - a0;
        let scale = a.abs().max(b.abs()).max(c.abs());
        if scale == 0.0 {
            continue;
        }
        if a.abs() <= 1e-12 * scale {
            if b != 0.0 {
                ts.push((-c / b) as f32);
            }
        } else {
            let disc = b * b - 4.0 * a * c;
            if disc >= 0.0 {
                let q = -0.5 * (b + b.signum() * disc.sqrt());
                if q != 0.0 {
                    ts.push((q / a) as f32);
                    ts.push((c / q) as f32);
                } else {
                    ts.push((-b / (2.0 * a)) as f32);
                }
            }
        }
    }
    for t in ts {
        if t > 0.0 && t < 1.0 {
            r = r.include(cubic_point(p0, c1, c2, p3, t));
        }
    }
    r
}

/// Constante para aproximar un cuarto de elipse con una cúbica.
pub const KAPPA: f32 = 0.552_284_8;

/// Las cuatro cúbicas `[p0, c1, c2, p3]` que aproximan la elipse inscrita en `r`
/// (sentido horario en pantalla empezando por el punto derecho).
pub fn ellipse_cubics(r: &Rect) -> [[Vec2; 4]; 4] {
    let c = r.center();
    let rx = r.width() * 0.5;
    let ry = r.height() * 0.5;
    let kx = rx * KAPPA;
    let ky = ry * KAPPA;
    let right = Vec2::new(c.x + rx, c.y);
    let bottom = Vec2::new(c.x, c.y + ry);
    let left = Vec2::new(c.x - rx, c.y);
    let top = Vec2::new(c.x, c.y - ry);
    [
        [
            right,
            Vec2::new(right.x, right.y + ky),
            Vec2::new(bottom.x + kx, bottom.y),
            bottom,
        ],
        [
            bottom,
            Vec2::new(bottom.x - kx, bottom.y),
            Vec2::new(left.x, left.y + ky),
            left,
        ],
        [
            left,
            Vec2::new(left.x, left.y - ky),
            Vec2::new(top.x - kx, top.y),
            top,
        ],
        [
            top,
            Vec2::new(top.x + kx, top.y),
            Vec2::new(right.x, right.y - ky),
            right,
        ],
    ]
}

/// Punto dentro de polígono (cerrado implícitamente) con regla non-zero winding,
/// la misma que usa el renderizador (`FillRule::Winding`).
pub fn point_in_polygon_nonzero(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut winding = 0i32;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let cross = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
        if a.y <= p.y {
            if b.y > p.y && cross > 0.0 {
                winding += 1;
            }
        } else if b.y <= p.y && cross < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

/// Múltiplo de `step` más cercano a `v` (sin cambios si `step` no es positivo y
/// finito).
pub fn snap_value(v: f32, step: f32) -> f32 {
    if step > 0.0 && step.is_finite() {
        (v / step).round() * step
    } else {
        v
    }
}

/// Corrección (a sumar) que lleva el candidato más cercano a una línea de rejilla
/// de paso `step` hasta ella, si está a `tol` o menos; 0 si ninguno llega. Con
/// varios candidatos gana el de menor corrección (el primero en empates).
pub fn snap_axis(candidates: &[f32], step: f32, tol: f32) -> f32 {
    let mut best: Option<f32> = None;
    for &c in candidates {
        let d = snap_value(c, step) - c;
        if d.abs() <= tol && best.is_none_or(|b| d.abs() < b.abs()) {
            best = Some(d);
        }
    }
    best.unwrap_or(0.0)
}

/// Corrección de un rectángulo desplazado: en cada eje la menor que lleva su borde
/// menor, su centro o su borde mayor a una línea de la rejilla, dentro de `tol`.
pub fn snap_rect_move(r: &Rect, step: f32, tol: f32) -> Vec2 {
    let c = r.center();
    Vec2::new(
        snap_axis(&[r.min.x, c.x, r.max.x], step, tol),
        snap_axis(&[r.min.y, c.y, r.max.y], step, tol),
    )
}

/// Punto ajustado a la rejilla, eje por eje, solo si queda a `tol` o menos.
pub fn snap_point(p: Vec2, step: f32, tol: f32) -> Vec2 {
    Vec2::new(
        p.x + snap_axis(&[p.x], step, tol),
        p.y + snap_axis(&[p.y], step, tol),
    )
}

/// Destinos del ajuste: rejilla (si hay paso) y líneas de guía por eje.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SnapTargets {
    /// Paso de la rejilla, si el ajuste a la rejilla está activo.
    pub step: Option<f32>,
    /// Posiciones x de las guías verticales.
    pub vlines: Vec<f32>,
    /// Posiciones y de las guías horizontales.
    pub hlines: Vec<f32>,
}

/// Como `snap_axis`, pero con la rejilla opcional y además líneas sueltas (guías).
/// Gana la menor corrección; en empate, la primera encontrada (las guías antes que
/// la rejilla).
pub fn snap_axis_all(candidates: &[f32], step: Option<f32>, lines: &[f32], tol: f32) -> f32 {
    let mut best: Option<f32> = None;
    let mut consider = |d: f32| {
        if d.is_finite() && d.abs() <= tol && best.is_none_or(|b| d.abs() < b.abs()) {
            best = Some(d);
        }
    };
    for &c in candidates {
        for &l in lines {
            consider(l - c);
        }
        if let Some(step) = step {
            consider(snap_value(c, step) - c);
        }
    }
    best.unwrap_or(0.0)
}

/// Corrección de un rectángulo desplazado hacia los destinos (ver `snap_rect_move`).
pub fn snap_rect_to(r: &Rect, t: &SnapTargets, tol: f32) -> Vec2 {
    let c = r.center();
    Vec2::new(
        snap_axis_all(&[r.min.x, c.x, r.max.x], t.step, &t.vlines, tol),
        snap_axis_all(&[r.min.y, c.y, r.max.y], t.step, &t.hlines, tol),
    )
}

/// Punto ajustado a los destinos, eje por eje, dentro de `tol`.
pub fn snap_point_to(p: Vec2, t: &SnapTargets, tol: f32) -> Vec2 {
    Vec2::new(
        p.x + snap_axis_all(&[p.x], t.step, &t.vlines, tol),
        p.y + snap_axis_all(&[p.y], t.step, &t.hlines, tol),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn vec_ops() {
        let a = Vec2::new(1.0, 2.0);
        let b = Vec2::new(3.0, -1.0);
        assert_eq!(a + b, Vec2::new(4.0, 1.0));
        assert_eq!(a - b, Vec2::new(-2.0, 3.0));
        assert_eq!(a * 2.0, Vec2::new(2.0, 4.0));
        assert!(approx(Vec2::new(3.0, 4.0).length(), 5.0, 1e-6));
    }

    #[test]
    fn rect_basics() {
        let r = Rect::from_points(Vec2::new(10.0, 20.0), Vec2::new(0.0, 0.0));
        assert_eq!(r.min, Vec2::new(0.0, 0.0));
        assert_eq!(r.max, Vec2::new(10.0, 20.0));
        assert_eq!(r.width(), 10.0);
        assert_eq!(r.height(), 20.0);
        assert_eq!(r.center(), Vec2::new(5.0, 10.0));
        assert!(r.contains(Vec2::new(10.0, 20.0)));
        assert!(!r.contains(Vec2::new(10.1, 20.0)));
        let o = Rect::from_xywh(10.0, 20.0, 5.0, 5.0);
        assert!(r.intersects(&o));
        assert!(!r.intersects(&o.translate(Vec2::new(0.5, 0.0))));
        let u = r.union(&o);
        assert_eq!(u.max, Vec2::new(15.0, 25.0));
        let e = r.expand(2.0);
        assert_eq!(e.min, Vec2::new(-2.0, -2.0));
        assert_eq!(e.max, Vec2::new(12.0, 22.0));
    }

    #[test]
    fn segment_distance() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(10.0, 0.0);
        assert!(approx(
            dist_point_segment(Vec2::new(5.0, 3.0), a, b),
            3.0,
            1e-6
        ));
        assert!(approx(
            dist_point_segment(Vec2::new(-4.0, 3.0), a, b),
            5.0,
            1e-6
        ));
        assert!(approx(
            dist_point_segment(Vec2::new(13.0, 4.0), a, b),
            5.0,
            1e-6
        ));
        // degenerado
        assert!(approx(
            dist_point_segment(Vec2::new(3.0, 4.0), a, a),
            5.0,
            1e-6
        ));
    }

    #[test]
    fn cubic_endpoints_and_line() {
        let p0 = Vec2::new(0.0, 0.0);
        let p3 = Vec2::new(10.0, 0.0);
        assert_eq!(cubic_point(p0, p0, p3, p3, 0.0), p0);
        assert_eq!(cubic_point(p0, p0, p3, p3, 1.0), p3);
        let m = cubic_point(p0, p0, p3, p3, 0.5);
        assert!(approx(m.x, 5.0, 1e-5) && approx(m.y, 0.0, 1e-6));
        // recta degenerada => un único segmento
        assert_eq!(flatten_cubic(p0, p0, p3, p3, 0.1).len(), 2);
    }

    #[test]
    fn flatten_respects_tolerance() {
        let p0 = Vec2::new(0.0, 0.0);
        let c1 = Vec2::new(0.0, 100.0);
        let c2 = Vec2::new(100.0, 100.0);
        let p3 = Vec2::new(100.0, 0.0);
        let tol = 0.25;
        let pts = flatten_cubic(p0, c1, c2, p3, tol);
        assert!(pts.len() > 4);
        assert_eq!(pts[0], p0);
        assert_eq!(*pts.last().unwrap(), p3);
        // muestreo fino: cada punto de la curva debe estar cerca de la polilínea
        for i in 0..=200 {
            let q = cubic_point(p0, c1, c2, p3, i as f32 / 200.0);
            assert!(dist_point_polyline(q, &pts) <= tol * 1.01 + 1e-3);
        }
    }

    #[test]
    fn cubic_bbox_exact() {
        // Arco simétrico: máximo en t = 0.5, y = 75.
        let b = cubic_bbox(
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 100.0),
            Vec2::new(100.0, 100.0),
            Vec2::new(100.0, 0.0),
        );
        assert!(approx(b.min.x, 0.0, 1e-4));
        assert!(approx(b.max.x, 100.0, 1e-4));
        assert!(approx(b.min.y, 0.0, 1e-4));
        assert!(approx(b.max.y, 75.0, 1e-3));
        // El bbox es más pequeño que el del polígono de control.
        assert!(b.max.y < 100.0);
    }

    #[test]
    fn ellipse_cubics_close_loop() {
        let r = Rect::from_xywh(0.0, 0.0, 20.0, 10.0);
        let cs = ellipse_cubics(&r);
        for i in 0..4 {
            assert_eq!(cs[i][3], cs[(i + 1) % 4][0]);
        }
        let mut bb = Rect::from_point(cs[0][0]);
        for c in cs {
            bb = bb.union(&cubic_bbox(c[0], c[1], c[2], c[3]));
        }
        assert!(approx(bb.min.x, 0.0, 1e-4) && approx(bb.max.x, 20.0, 1e-4));
        assert!(approx(bb.min.y, 0.0, 1e-4) && approx(bb.max.y, 10.0, 1e-4));
    }

    #[test]
    fn polygon_nonzero() {
        let sq = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        assert!(point_in_polygon_nonzero(Vec2::new(5.0, 5.0), &sq));
        assert!(!point_in_polygon_nonzero(Vec2::new(15.0, 5.0), &sq));
        // Estrella de 5 puntas: el centro está dentro con non-zero (fuera con even-odd).
        let star: Vec<Vec2> = (0..5)
            .map(|i| {
                let a = std::f32::consts::FRAC_PI_2 + i as f32 * 4.0 * std::f32::consts::PI / 5.0;
                Vec2::new(a.cos() * 10.0, a.sin() * 10.0)
            })
            .collect();
        assert!(point_in_polygon_nonzero(Vec2::ZERO, &star));
    }

    #[test]
    fn snap_value_rounds_to_nearest_multiple() {
        assert_eq!(snap_value(14.9, 10.0), 10.0);
        assert_eq!(snap_value(15.1, 10.0), 20.0);
        assert_eq!(snap_value(-6.0, 10.0), -10.0);
        assert_eq!(snap_value(7.3, 0.0), 7.3);
        assert_eq!(snap_value(7.3, f32::NAN), 7.3);
    }

    #[test]
    fn snap_point_respects_tolerance() {
        let p = snap_point(Vec2::new(103.0, 115.0), 10.0, 4.0);
        assert_eq!(p, Vec2::new(100.0, 115.0), "solo el eje que llega");
        let p = snap_point(Vec2::new(103.0, 115.0), 10.0, 5.0);
        assert_eq!(p, Vec2::new(100.0, 120.0));
        assert_eq!(
            snap_point(Vec2::new(5.1, 5.1), 10.0, 0.0),
            Vec2::new(5.1, 5.1)
        );
    }

    #[test]
    fn snap_rect_move_picks_smallest_correction_among_edges_and_center() {
        // Borde izquierdo a 3 de una línea, derecho a 1 de otra: gana el derecho.
        let r = Rect::from_xywh(7.0, 0.0, 34.0, 20.0); // x: 7, 24, 41
        let c = snap_rect_move(&r, 10.0, 4.0);
        assert_eq!(c.x, -1.0);
        assert_eq!(c.y, 0.0);
        // El centro también cuenta: x 7..37, centro 22 → -2 contra +3 del izquierdo.
        let r = Rect::from_xywh(7.0, 3.0, 30.0, 4.0);
        let c = snap_rect_move(&r, 10.0, 4.0);
        assert_eq!(c.x, -2.0);
        // Fuera de tolerancia no corrige.
        let r = Rect::from_xywh(5.0, 5.0, 10.0, 10.0);
        assert_eq!(snap_rect_move(&r, 10.0, 2.0), Vec2::ZERO);
        // Desactivado con paso no válido.
        assert_eq!(snap_rect_move(&r, 0.0, 100.0), Vec2::ZERO);
    }

    #[test]
    fn snap_to_guides_wins_over_grid_when_closer_and_respects_tolerance() {
        let t = SnapTargets {
            step: Some(10.0),
            vlines: vec![103.0],
            hlines: vec![],
        };
        // x = 101: la guía (103) está a 2, la rejilla (100) a 1: gana la rejilla.
        assert_eq!(
            snap_point_to(Vec2::new(101.0, 55.0), &t, 5.0),
            Vec2::new(100.0, 60.0)
        );
        // x = 104: la guía a 1, la rejilla (100) a 4: gana la guía.
        assert_eq!(
            snap_point_to(Vec2::new(104.0, 51.0), &t, 5.0),
            Vec2::new(103.0, 50.0)
        );
        // Sin rejilla solo cuentan las guías y la tolerancia.
        let g = SnapTargets {
            step: None,
            vlines: vec![103.0],
            hlines: vec![40.0],
        };
        assert_eq!(
            snap_point_to(Vec2::new(106.0, 44.0), &g, 5.0),
            Vec2::new(103.0, 40.0)
        );
        assert_eq!(
            snap_point_to(Vec2::new(106.0, 44.0), &g, 2.0),
            Vec2::new(106.0, 44.0)
        );
        // Un rectángulo ajusta el borde (o el centro) que quede más cerca de la guía.
        let r = Rect::from_xywh(90.0, 0.0, 20.0, 10.0); // x: 90, 100, 110
        assert_eq!(snap_rect_to(&r, &g, 5.0).x, 3.0);
        assert_eq!(snap_rect_to(&r, &SnapTargets::default(), 5.0), Vec2::ZERO);
    }
}
