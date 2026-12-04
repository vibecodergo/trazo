//! Rasterizado del documento con tiny-skia (ver D2). Lo usan el lienzo y el PNG.

use crate::geom::{Rect, Vec2};
use crate::model::{Color, Document, Shape, ShapeKind};
use crate::view::Camera;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// Lado máximo (en píxeles) de un pixmap generado; tamaños mayores se recortan.
pub const MAX_DIM: u32 = 16384;

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.r, c.g, c.b, c.a);
    p.anti_alias = true;
    p
}

fn camera_transform(cam: &Camera) -> Transform {
    Transform::from_row(cam.zoom, 0.0, 0.0, cam.zoom, cam.offset.x, cam.offset.y)
}

/// Ruta de tiny-skia (en coordenadas de mundo) para una forma. `None` si la
/// geometría no produce ninguna ruta (p. ej. ruta sin nodos).
pub fn shape_path(kind: &ShapeKind) -> Option<tiny_skia::Path> {
    if let ShapeKind::Ellipse { rect } = kind {
        let r = rect.normalized();
        if let Some(oval) = tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y) {
            return PathBuilder::from_oval(oval);
        }
        // Elipse degenerada: cae al contorno genérico (se ve como segmento).
    }
    let (segs, closed) = kind.outline_cubics();
    let first = segs.first()?;
    let mut pb = PathBuilder::new();
    pb.move_to(first[0].x, first[0].y);
    for s in &segs {
        if s[1] == s[0] && s[2] == s[3] {
            pb.line_to(s[3].x, s[3].y);
        } else {
            pb.cubic_to(s[1].x, s[1].y, s[2].x, s[2].y, s[3].x, s[3].y);
        }
    }
    if closed {
        pb.close();
    }
    pb.finish()
}

/// Dibuja una forma en `pixmap` con la transformación dada (ignora `visible`).
pub fn draw_shape(pixmap: &mut Pixmap, shape: &Shape, transform: Transform) {
    let Some(path) = shape_path(&shape.kind) else {
        return;
    };
    let style = &shape.style;
    if let Some(fill) = style.fill
        && !matches!(shape.kind, ShapeKind::Line { .. })
    {
        pixmap.fill_path(&path, &paint(fill), FillRule::Winding, transform, None);
    }
    if let Some(stroke) = style.stroke
        && style.stroke_width.is_finite()
        && style.stroke_width > 0.0
    {
        let st = Stroke {
            width: style.stroke_width,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint(stroke), &st, transform, None);
    }
}

fn new_pixmap(w: u32, h: u32) -> Pixmap {
    let w = w.clamp(1, MAX_DIM);
    let h = h.clamp(1, MAX_DIM);
    Pixmap::new(w, h)
        .or_else(|| Pixmap::new(1, 1))
        .expect("pixmap 1x1")
}

/// Rasteriza las formas visibles (fondo a frente) vistas con `camera` en un
/// pixmap de `width_px` x `height_px` (transparente). Si `draw_background`, pinta
/// primero la mesa de trabajo (0,0)-(width,height) con `doc.background`.
pub fn render_document(
    doc: &Document,
    camera: &Camera,
    width_px: u32,
    height_px: u32,
    draw_background: bool,
) -> Pixmap {
    let mut pixmap = new_pixmap(width_px, height_px);
    let t = camera_transform(camera);
    if draw_background {
        let r = doc.artboard();
        if let Some(bg) = tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y) {
            pixmap.fill_rect(bg, &paint(doc.background), t, None);
        }
    }
    for s in doc.shapes.iter().filter(|s| s.visible) {
        draw_shape(&mut pixmap, s, t);
    }
    pixmap
}

/// Tamaño en píxeles de la mesa de trabajo a la escala dada (redondeo hacia arriba).
pub fn artboard_size_px(doc: &Document, scale: f32) -> (u32, u32) {
    let w = (doc.width * scale).ceil();
    let h = (doc.height * scale).ceil();
    let conv = |v: f32| {
        if v.is_finite() && v >= 1.0 {
            v.min(u32::MAX as f32) as u32
        } else {
            1
        }
    };
    (conv(w), conv(h))
}

/// Rasteriza la mesa de trabajo completa con fondo a `scale` píxeles por unidad.
pub fn render_artboard(doc: &Document, scale: f32) -> Pixmap {
    let (w, h) = artboard_size_px(doc, scale);
    let cam = Camera {
        offset: Vec2::ZERO,
        zoom: scale,
    };
    render_document(doc, &cam, w, h, true)
}

/// Color (no premultiplicado) del píxel (x, y), útil en pruebas y en la UI.
pub fn pixel_rgba(pixmap: &Pixmap, x: u32, y: u32) -> Option<Color> {
    let c = pixmap.pixel(x, y)?.demultiply();
    Some(Color::rgba(c.red(), c.green(), c.blue(), c.alpha()))
}

/// Rectángulo de pantalla que ocupa la mesa de trabajo con la cámara dada.
pub fn artboard_screen_rect(doc: &Document, camera: &Camera) -> Rect {
    camera.world_rect_to_screen(&doc.artboard())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PathNode, Style};

    fn solid(c: Color) -> Style {
        Style {
            fill: Some(c),
            stroke: None,
            stroke_width: 0.0,
        }
    }

    const RED: Color = Color::rgb(255, 0, 0);
    const BLUE: Color = Color::rgb(0, 0, 255);

    #[test]
    fn artboard_background_and_rect() {
        let mut d = Document::new();
        d.width = 100.0;
        d.height = 50.0;
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(10.0, 10.0, 20.0, 20.0),
            },
            solid(RED),
        );
        let pm = render_artboard(&d, 1.0);
        assert_eq!((pm.width(), pm.height()), (100, 50));
        assert_eq!(pixel_rgba(&pm, 20, 20), Some(RED));
        assert_eq!(pixel_rgba(&pm, 50, 40), Some(Color::WHITE));
        // escala 2: el píxel (40,40) corresponde a (20,20) del mundo
        let pm2 = render_artboard(&d, 2.0);
        assert_eq!((pm2.width(), pm2.height()), (200, 100));
        assert_eq!(pixel_rgba(&pm2, 40, 40), Some(RED));
    }

    #[test]
    fn order_hidden_and_transparent_background() {
        let mut d = Document::new();
        let r = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        d.add(ShapeKind::Rect { rect: r }, solid(RED));
        let top = d.add(ShapeKind::Ellipse { rect: r }, solid(BLUE));
        let cam = Camera::default();
        let pm = render_document(&d, &cam, 20, 20, false);
        assert_eq!(pixel_rgba(&pm, 5, 5), Some(BLUE));
        assert_eq!(pixel_rgba(&pm, 0, 0), Some(RED)); // esquina fuera de la elipse
        assert_eq!(pm.pixel(15, 15).unwrap().alpha(), 0);
        d.get_mut(top).unwrap().visible = false;
        let pm = render_document(&d, &cam, 20, 20, false);
        assert_eq!(pixel_rgba(&pm, 5, 5), Some(RED));
    }

    #[test]
    fn camera_applied() {
        let mut d = Document::new();
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 10.0, 10.0),
            },
            solid(RED),
        );
        let cam = Camera::new(Vec2::new(50.0, 50.0), 2.0); // mundo (0..10) -> pantalla (50..70)
        let pm = render_document(&d, &cam, 100, 100, false);
        assert_eq!(pixel_rgba(&pm, 60, 60), Some(RED));
        assert_eq!(pm.pixel(45, 45).unwrap().alpha(), 0);
        assert_eq!(pm.pixel(75, 75).unwrap().alpha(), 0);
    }

    #[test]
    fn stroke_line_and_concave_path() {
        let mut d = Document::new();
        d.add(
            ShapeKind::Line {
                a: Vec2::new(0.0, 5.0),
                b: Vec2::new(20.0, 5.0),
            },
            Style {
                fill: Some(BLUE),
                stroke: Some(RED),
                stroke_width: 4.0,
            },
        );
        // "U" cóncava: el hueco no debe rellenarse.
        let pts = [
            (30.0, 0.0),
            (60.0, 0.0),
            (60.0, 30.0),
            (50.0, 30.0),
            (50.0, 10.0),
            (40.0, 10.0),
            (40.0, 30.0),
            (30.0, 30.0),
        ];
        let nodes = pts
            .iter()
            .map(|&(x, y)| PathNode::corner(Vec2::new(x, y)))
            .collect();
        d.add(
            ShapeKind::Path {
                nodes,
                closed: true,
            },
            solid(BLUE),
        );
        let pm = render_document(&d, &Camera::default(), 70, 40, false);
        assert_eq!(pixel_rgba(&pm, 10, 5), Some(RED));
        assert_eq!(pm.pixel(10, 9).unwrap().alpha(), 0);
        assert_eq!(pixel_rgba(&pm, 35, 20), Some(BLUE));
        assert_eq!(pm.pixel(45, 20).unwrap().alpha(), 0, "hueco de la U");
    }

    #[test]
    fn degenerate_shapes_do_not_panic() {
        let mut d = Document::new();
        let st = Style::default();
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(5.0, 5.0, 0.0, 10.0),
            },
            st,
        );
        d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(5.0, 5.0, 10.0, 0.0),
            },
            st,
        );
        d.add(
            ShapeKind::Path {
                nodes: vec![],
                closed: true,
            },
            st,
        );
        d.add(
            ShapeKind::Path {
                nodes: vec![PathNode::corner(Vec2::new(1.0, 1.0))],
                closed: false,
            },
            st,
        );
        let pm = render_document(&d, &Camera::default(), 0, 0, true);
        assert_eq!((pm.width(), pm.height()), (1, 1));
    }
}
