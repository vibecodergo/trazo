//! Hit-testing: punto -> forma, selección por marquesina y tiradores de escala.
//!
//! Regla de relleno: non-zero winding, igual que el renderizador
//! (`tiny_skia::FillRule::Winding`) y que el valor por defecto de SVG. Igual que en
//! SVG y tiny-skia, una ruta abierta con relleno se rellena cerrándola
//! implícitamente, así que el hit-test también la trata como polígono.

use crate::geom::{Rect, Vec2, dist_point_polyline, flatten_cubic, point_in_polygon_nonzero};
use crate::model::{Document, Shape, ShapeKind};

/// Polilínea aplanada del contorno de una forma (cerrada => repite el primer punto
/// al final). `tol` es la tolerancia de aplanado en unidades de mundo.
pub fn outline_polyline(kind: &ShapeKind, tol: f32) -> Vec<Vec2> {
    let (segs, closed) = kind.outline_cubics();
    let mut pts: Vec<Vec2> = Vec::new();
    if let ShapeKind::Path { nodes, .. } = kind
        && nodes.len() == 1
    {
        return vec![nodes[0].p];
    }
    for s in &segs {
        let f = flatten_cubic(s[0], s[1], s[2], s[3], tol);
        if pts.is_empty() {
            pts.extend(f);
        } else {
            pts.extend(f.into_iter().skip(1));
        }
    }
    if closed
        && let (Some(&first), Some(&last)) = (pts.first(), pts.last())
        && first != last
    {
        pts.push(first);
    }
    pts
}

/// ¿Toca `pt` la forma? `tolerance` en unidades de mundo (p. ej. 4 px / zoom).
pub fn shape_hit(shape: &Shape, pt: Vec2, tolerance: f32) -> bool {
    let tol = tolerance.max(0.0);
    let stroke_half = match shape.style.stroke {
        Some(_) => shape.style.stroke_width.max(0.0) * 0.5,
        None => 0.0,
    };
    // Descarte rápido por bbox.
    if !shape.bounds().expand(tol + stroke_half).contains(pt) {
        return false;
    }
    let filled = shape.style.fill.is_some();
    let flat_tol = (tol * 0.25).clamp(0.01, 0.5);
    match &shape.kind {
        ShapeKind::Rect { rect } => {
            if filled && rect.normalized().contains(pt) {
                return true;
            }
        }
        ShapeKind::Ellipse { rect } => {
            if filled {
                let r = rect.normalized();
                let c = r.center();
                let rx = r.width() * 0.5;
                let ry = r.height() * 0.5;
                if rx > 0.0 && ry > 0.0 {
                    let dx = (pt.x - c.x) / rx;
                    let dy = (pt.y - c.y) / ry;
                    if dx * dx + dy * dy <= 1.0 {
                        return true;
                    }
                }
            }
        }
        ShapeKind::Line { a, b } => {
            return crate::geom::dist_point_segment(pt, *a, *b) <= tol + stroke_half;
        }
        ShapeKind::Path { .. } => {
            if filled {
                let poly = outline_polyline(&shape.kind, flat_tol);
                if point_in_polygon_nonzero(pt, &poly) {
                    return true;
                }
            }
        }
    }
    let poly = outline_polyline(&shape.kind, flat_tol);
    dist_point_polyline(pt, &poly) <= tol + stroke_half
}

/// Forma más alta (última en la lista) bajo `world_pt`, ignorando ocultas y
/// bloqueadas.
pub fn hit_test(doc: &Document, world_pt: Vec2, tolerance_world: f32) -> Option<u64> {
    doc.shapes
        .iter()
        .rev()
        .filter(|s| s.visible && !s.locked)
        .find(|s| shape_hit(s, world_pt, tolerance_world))
        .map(|s| s.id)
}

/// Formas visibles y no bloqueadas cuyo bbox geométrico intersecta `rect`, en
/// orden del documento (fondo a frente).
pub fn marquee_select(doc: &Document, rect: Rect) -> Vec<u64> {
    let r = rect.normalized();
    doc.shapes
        .iter()
        .filter(|s| s.visible && !s.locked && s.bounds().intersects(&r))
        .map(|s| s.id)
        .collect()
}

/// Los 8 tiradores de escala de un bbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::TopLeft,
        Handle::Top,
        Handle::TopRight,
        Handle::Right,
        Handle::BottomRight,
        Handle::Bottom,
        Handle::BottomLeft,
        Handle::Left,
    ];

    pub fn is_corner(self) -> bool {
        matches!(
            self,
            Handle::TopLeft | Handle::TopRight | Handle::BottomRight | Handle::BottomLeft
        )
    }

    /// Mueve el borde izquierdo (-1), el derecho (+1) o ninguno (0) en X.
    pub fn x_side(self) -> i8 {
        match self {
            Handle::TopLeft | Handle::Left | Handle::BottomLeft => -1,
            Handle::TopRight | Handle::Right | Handle::BottomRight => 1,
            Handle::Top | Handle::Bottom => 0,
        }
    }

    /// Mueve el borde superior (-1), el inferior (+1) o ninguno (0) en Y.
    pub fn y_side(self) -> i8 {
        match self {
            Handle::TopLeft | Handle::Top | Handle::TopRight => -1,
            Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => 1,
            Handle::Left | Handle::Right => 0,
        }
    }
}

/// Posición de cada tirador sobre `bounds` (en el mismo espacio que `bounds`).
pub fn handle_positions(bounds: &Rect) -> [(Handle, Vec2); 8] {
    let b = bounds.normalized();
    let c = b.center();
    Handle::ALL.map(|h| {
        let x = match h.x_side() {
            -1 => b.min.x,
            1 => b.max.x,
            _ => c.x,
        };
        let y = match h.y_side() {
            -1 => b.min.y,
            1 => b.max.y,
            _ => c.y,
        };
        (h, Vec2::new(x, y))
    })
}

/// Tirador bajo `pt` (cuadrado de semilado `tol`); si varios coinciden (bbox muy
/// pequeño) gana el más cercano, con preferencia por esquinas en caso de empate.
pub fn hit_handle(bounds: &Rect, pt: Vec2, tol: f32) -> Option<Handle> {
    let mut best: Option<(Handle, f32)> = None;
    for (h, p) in handle_positions(bounds) {
        let d = (pt.x - p.x).abs().max((pt.y - p.y).abs());
        let better =
            best.is_none_or(|(bh, bd)| d < bd || (d == bd && h.is_corner() && !bh.is_corner()));
        if d <= tol && better {
            best = Some((h, d));
        }
    }
    best.map(|(h, _)| h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Color, PathNode, Style};

    fn filled() -> Style {
        Style {
            fill: Some(Color::BLACK),
            stroke: None,
            stroke_width: 0.0,
            ..Style::default()
        }
    }
    fn stroked(w: f32) -> Style {
        Style {
            fill: None,
            stroke: Some(Color::BLACK),
            stroke_width: w,
            ..Style::default()
        }
    }

    #[test]
    fn rect_fill_vs_stroke_only() {
        let mut d = Document::new();
        let a = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 100.0, 100.0),
            },
            filled(),
        );
        assert_eq!(hit_test(&d, Vec2::new(50.0, 50.0), 1.0), Some(a));
        assert_eq!(hit_test(&d, Vec2::new(105.0, 50.0), 1.0), None);

        let mut d = Document::new();
        let b = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 100.0, 100.0),
            },
            stroked(4.0),
        );
        assert_eq!(
            hit_test(&d, Vec2::new(50.0, 50.0), 1.0),
            None,
            "interior hueco"
        );
        assert_eq!(
            hit_test(&d, Vec2::new(102.5, 50.0), 1.0),
            Some(b),
            "borde + medio trazo + tol"
        );
        assert_eq!(hit_test(&d, Vec2::new(104.0, 50.0), 1.0), None);
    }

    #[test]
    fn ellipse_inside() {
        let mut d = Document::new();
        let e = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(0.0, 0.0, 100.0, 50.0),
            },
            filled(),
        );
        assert_eq!(hit_test(&d, Vec2::new(50.0, 25.0), 0.5), Some(e));
        // esquina del bbox: fuera de la elipse
        assert_eq!(hit_test(&d, Vec2::new(3.0, 3.0), 0.5), None);
        // borde de una elipse sin relleno
        let mut d2 = Document::new();
        let e2 = d2.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(0.0, 0.0, 100.0, 50.0),
            },
            stroked(2.0),
        );
        assert_eq!(hit_test(&d2, Vec2::new(100.0, 25.0), 0.5), Some(e2));
        assert_eq!(hit_test(&d2, Vec2::new(50.0, 25.0), 0.5), None);
    }

    #[test]
    fn line_distance_includes_stroke() {
        let mut d = Document::new();
        let l = d.add(
            ShapeKind::Line {
                a: Vec2::new(0.0, 0.0),
                b: Vec2::new(100.0, 0.0),
            },
            stroked(6.0),
        );
        assert_eq!(hit_test(&d, Vec2::new(50.0, 3.9), 1.0), Some(l));
        assert_eq!(hit_test(&d, Vec2::new(50.0, 4.1), 1.0), None);
    }

    #[test]
    fn path_closed_fill_and_open_stroke() {
        let tri: Vec<PathNode> = [(0.0, 0.0), (100.0, 0.0), (50.0, 100.0)]
            .iter()
            .map(|&(x, y)| PathNode::corner(Vec2::new(x, y)))
            .collect();
        let mut d = Document::new();
        let p = d.add(
            ShapeKind::Path {
                nodes: tri.clone(),
                closed: true,
            },
            filled(),
        );
        assert_eq!(hit_test(&d, Vec2::new(50.0, 30.0), 0.5), Some(p));
        assert_eq!(hit_test(&d, Vec2::new(5.0, 90.0), 0.5), None);

        let mut d = Document::new();
        let q = d.add(
            ShapeKind::Path {
                nodes: tri,
                closed: false,
            },
            stroked(2.0),
        );
        assert_eq!(hit_test(&d, Vec2::new(50.0, 30.0), 0.5), None);
        assert_eq!(hit_test(&d, Vec2::new(75.0, 50.0), 0.5), Some(q)); // sobre el 2º lado
        assert_eq!(hit_test(&d, Vec2::new(25.0, 50.0), 0.5), None); // lado de cierre inexistente
    }

    #[test]
    fn topmost_wins_and_skips_hidden_locked() {
        let mut d = Document::new();
        let r = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        let a = d.add(ShapeKind::Rect { rect: r }, filled());
        let b = d.add(ShapeKind::Rect { rect: r }, filled());
        let pt = Vec2::new(5.0, 5.0);
        assert_eq!(hit_test(&d, pt, 0.0), Some(b));
        d.get_mut(b).unwrap().visible = false;
        assert_eq!(hit_test(&d, pt, 0.0), Some(a));
        d.get_mut(a).unwrap().locked = true;
        assert_eq!(hit_test(&d, pt, 0.0), None);
    }

    #[test]
    fn marquee() {
        let mut d = Document::new();
        let a = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 10.0, 10.0),
            },
            filled(),
        );
        let b = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(50.0, 50.0, 10.0, 10.0),
            },
            filled(),
        );
        let c = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(5.0, 5.0, 10.0, 10.0),
            },
            filled(),
        );
        d.get_mut(c).unwrap().locked = true;
        // rectángulo invertido: se normaliza
        let sel = marquee_select(
            &d,
            Rect {
                min: Vec2::new(55.0, 55.0),
                max: Vec2::new(-1.0, -1.0),
            },
        );
        assert_eq!(sel, vec![a, b]);
        assert!(marquee_select(&d, Rect::from_xywh(20.0, 20.0, 5.0, 5.0)).is_empty());
    }

    #[test]
    fn handles() {
        let b = Rect::from_xywh(0.0, 0.0, 100.0, 50.0);
        let pos = handle_positions(&b);
        assert_eq!(pos[0], (Handle::TopLeft, Vec2::new(0.0, 0.0)));
        assert_eq!(pos[1], (Handle::Top, Vec2::new(50.0, 0.0)));
        assert_eq!(pos[4], (Handle::BottomRight, Vec2::new(100.0, 50.0)));
        assert_eq!(pos[7], (Handle::Left, Vec2::new(0.0, 25.0)));
        assert_eq!(
            hit_handle(&b, Vec2::new(98.0, 52.0), 3.0),
            Some(Handle::BottomRight)
        );
        assert_eq!(hit_handle(&b, Vec2::new(50.0, 1.0), 3.0), Some(Handle::Top));
        assert_eq!(hit_handle(&b, Vec2::new(50.0, 25.0), 3.0), None);
    }
}
