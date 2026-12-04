//! Iconos dibujados con el `Painter` de egui (sin fuentes de iconos ni imágenes).
//! Todos se definen en una caja unitaria [0,1]x[0,1] que se escala al rect dado.

use super::theme;
use eframe::egui;
use egui::epaint::CubicBezierShape;
use egui::{Color32, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Select,
    Rect,
    Ellipse,
    Line,
    Pen,
    Eye,
    EyeOff,
    LockOpen,
    LockClosed,
    Up,
    Down,
    ToFront,
    ToBack,
    Close,
}

/// Dibuja `icon` dentro de `rect` con el color dado.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let origin = rect.center() - Vec2::splat(side * 0.5);
    let p = |x: f32, y: f32| Pos2::new(origin.x + x * side, origin.y + y * side);
    let w = (side / 11.0).clamp(1.0, 2.0);
    let st = Stroke::new(w, color);
    let dot = |c: Pos2| Rect::from_center_size(c, Vec2::splat(w * 2.4));
    match icon {
        Icon::Select => {
            let pts = vec![
                p(0.28, 0.12),
                p(0.28, 0.80),
                p(0.44, 0.65),
                p(0.56, 0.90),
                p(0.66, 0.85),
                p(0.54, 0.60),
                p(0.76, 0.60),
            ];
            painter.add(Shape::closed_line(pts, st));
        }
        Icon::Rect => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.24), p(0.84, 0.76)),
                1,
                st,
                StrokeKind::Middle,
            );
        }
        Icon::Ellipse => {
            painter.add(Shape::ellipse_stroke(
                p(0.5, 0.5),
                Vec2::new(side * 0.36, side * 0.27),
                st,
            ));
        }
        Icon::Line => {
            painter.line_segment([p(0.22, 0.78), p(0.78, 0.22)], st);
            painter.rect_filled(dot(p(0.22, 0.78)), 0, color);
            painter.rect_filled(dot(p(0.78, 0.22)), 0, color);
        }
        Icon::Pen => {
            // Curva Bézier con un nodo y su tirador: la herramienta de rutas.
            let a = p(0.14, 0.80);
            let b = p(0.86, 0.70);
            let curve = CubicBezierShape::from_points_stroke(
                [a, p(0.30, 0.18), p(0.62, 0.18), b],
                false,
                Color32::TRANSPARENT,
                st,
            );
            painter.add(curve);
            let h0 = p(0.22, 0.30);
            let h1 = p(0.78, 0.30);
            painter.line_segment([h0, h1], Stroke::new(w * 0.8, color.gamma_multiply(0.7)));
            painter.rect_filled(dot(p(0.5, 0.30)), 0, color);
            painter.circle_filled(h0, w * 1.1, color);
            painter.circle_filled(h1, w * 1.1, color);
        }
        Icon::Eye | Icon::EyeOff => {
            let l = p(0.10, 0.5);
            let r = p(0.90, 0.5);
            for cy in [0.18, 0.82] {
                painter.add(CubicBezierShape::from_points_stroke(
                    [l, p(0.32, cy), p(0.68, cy), r],
                    false,
                    Color32::TRANSPARENT,
                    st,
                ));
            }
            painter.circle_stroke(p(0.5, 0.5), side * 0.11, st);
            if icon == Icon::EyeOff {
                painter.line_segment([p(0.18, 0.84), p(0.82, 0.16)], st);
            }
        }
        Icon::LockOpen | Icon::LockClosed => {
            let body = Rect::from_min_max(p(0.24, 0.46), p(0.76, 0.86));
            let (x0, x1, top, foot) = if icon == Icon::LockClosed {
                (0.34, 0.66, 0.14, 0.46)
            } else {
                (0.50, 0.82, 0.08, 0.36)
            };
            let half = (x1 - x0) * 0.5;
            painter.add(CubicBezierShape::from_points_stroke(
                [
                    p(x0, foot),
                    p(x0, top - 0.02 + half * 0.2),
                    p(x1, top - 0.02 + half * 0.2),
                    p(x1, foot),
                ],
                false,
                Color32::TRANSPARENT,
                st,
            ));
            if icon == Icon::LockClosed {
                painter.rect_filled(body, 1, color);
            } else {
                painter.rect_stroke(body, 1, st, StrokeKind::Middle);
            }
        }
        Icon::Up | Icon::Down => {
            let (a, b, c) = if icon == Icon::Up {
                (p(0.25, 0.62), p(0.5, 0.36), p(0.75, 0.62))
            } else {
                (p(0.25, 0.38), p(0.5, 0.64), p(0.75, 0.38))
            };
            painter.add(Shape::line(vec![a, b, c], st));
        }
        Icon::Close => {
            painter.line_segment([p(0.28, 0.28), p(0.72, 0.72)], st);
            painter.line_segment([p(0.72, 0.28), p(0.28, 0.72)], st);
        }
        Icon::ToFront | Icon::ToBack => {
            let up = icon == Icon::ToFront;
            let (bar, a, b, c) = if up {
                (0.2, p(0.27, 0.58), p(0.5, 0.35), p(0.73, 0.58))
            } else {
                (0.8, p(0.27, 0.42), p(0.5, 0.65), p(0.73, 0.42))
            };
            painter.line_segment([p(0.22, bar), p(0.78, bar)], st);
            painter.add(Shape::line(vec![a, b, c], st));
            let stem = if up {
                [p(0.5, 0.36), p(0.5, 0.82)]
            } else {
                [p(0.5, 0.18), p(0.5, 0.64)]
            };
            painter.line_segment(stem, st);
        }
    }
}

/// Botón cuadrado con icono. `active` lo marca con el acento (herramienta activa,
/// estado activado). El tamaño es el lado del botón en puntos.
pub fn icon_button(ui: &mut Ui, icon: Icon, active: bool, size: f32, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hovered = response.hovered();
        if active {
            painter.rect_filled(rect, theme::RADIUS, theme::ACCENT_FAINT);
            painter.rect_stroke(
                rect.shrink(0.5),
                theme::RADIUS,
                Stroke::new(1.0, theme::ACCENT),
                StrokeKind::Inside,
            );
        } else if hovered {
            painter.rect_filled(rect, theme::RADIUS, theme::WIDGET_HOVER);
        }
        let color = match (active, hovered) {
            (true, true) => theme::ACCENT_HOVER,
            (true, false) => theme::ACCENT,
            (false, true) => Color32::WHITE,
            (false, false) => theme::TEXT,
        };
        let pad = (size * 0.2).round();
        paint_icon(painter, rect.shrink(pad), icon, color);
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

/// Icono pequeño de alternancia (ojo, candado) en filas de capas: tenue cuando
/// está en su estado "normal" y resaltado al pasar el ratón.
pub fn toggle_icon(ui: &mut Ui, icon: Icon, dim: bool, size: f32, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        let color = if response.hovered() {
            theme::ACCENT_HOVER
        } else if dim {
            theme::TEXT_DIM
        } else {
            theme::TEXT
        };
        paint_icon(ui.painter(), rect.shrink(size * 0.15), icon, color);
    }
    response.on_hover_text(tooltip)
}
