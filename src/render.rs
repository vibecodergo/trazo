//! Rasterizado del documento con tiny-skia (ver D2). Lo usan el lienzo y el PNG.

use crate::geom::{Rect, Vec2};
use crate::model::{Color, Document, Shape, ShapeKind};
use crate::view::Camera;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform,
};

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
        let st = stroke_for(shape);
        pixmap.stroke_path(&path, &paint(stroke), &st, transform, None);
    }
}

/// Trazo de tiny-skia para un estilo: grosor, extremo, unión y discontinuo. Con
/// los valores por defecto (extremo plano, inglete, continuo) es exactamente el
/// `Stroke` que Trazo usaba antes de las opciones de trazo.
fn stroke_for(shape: &Shape) -> Stroke {
    use crate::model::{Cap, Join};
    let style = &shape.style;
    Stroke {
        width: style.stroke_width,
        line_cap: match style.cap {
            Cap::Butt => LineCap::Butt,
            Cap::Round => LineCap::Round,
            Cap::Square => LineCap::Square,
        },
        line_join: match style.join {
            Join::Miter => LineJoin::Miter,
            Join::Round => LineJoin::Round,
            Join::Bevel => LineJoin::Bevel,
        },
        dash: shape
            .dash_pattern()
            .and_then(|[on, off]| StrokeDash::new(vec![on, off], 0.0)),
        ..Stroke::default()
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
/// Las formas que quedan fuera del pixmap se descartan sin rasterizar.
pub fn render_document(
    doc: &Document,
    camera: &Camera,
    width_px: u32,
    height_px: u32,
    draw_background: bool,
) -> Pixmap {
    render_layers(
        doc,
        camera,
        width_px,
        height_px,
        draw_background,
        0..doc.shapes.len(),
    )
}

/// Como `render_document`, pero solo con las formas de índices `range`.
pub fn render_layers(
    doc: &Document,
    camera: &Camera,
    width_px: u32,
    height_px: u32,
    draw_background: bool,
    range: std::ops::Range<usize>,
) -> Pixmap {
    let mut pixmap = new_pixmap(width_px, height_px);
    if draw_background {
        let t = camera_transform(camera);
        let r = doc.artboard();
        if let Some(bg) = tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y) {
            pixmap.fill_rect(bg, &paint(doc.background), t, None);
        }
    }
    draw_layers(&mut pixmap, doc, camera, range);
    pixmap
}

/// Rect de mundo que cubre un pixmap de `w` x `h` con la cámara dada.
pub fn visible_world_rect(camera: &Camera, w: u32, h: u32) -> Rect {
    camera.screen_rect_to_world(&Rect::from_xywh(0.0, 0.0, w as f32, h as f32))
}

/// ¿Puede la forma pintar algún píxel dentro de `view` (rect de mundo)? Se
/// amplía el bbox con trazo para cubrir las puntas de inglete (límite 4) y un
/// píxel de antialiasing.
pub fn shape_may_be_visible(shape: &Shape, view: &Rect, zoom: f32) -> bool {
    let miter = match shape.style.stroke {
        Some(_) => shape.style.stroke_width.max(0.0) * 1.5,
        None => 0.0,
    };
    shape
        .bounds_with_stroke()
        .expand(miter + 1.0 / zoom.max(1e-6))
        .intersects(view)
}

/// Dibuja sobre `pixmap` las formas visibles de índices `range`, descartando las
/// que caen fuera.
pub fn draw_layers(
    pixmap: &mut Pixmap,
    doc: &Document,
    camera: &Camera,
    range: std::ops::Range<usize>,
) {
    let t = camera_transform(camera);
    let view = visible_world_rect(camera, pixmap.width(), pixmap.height());
    let end = range.end.min(doc.shapes.len());
    let start = range.start.min(end);
    for s in doc.shapes[start..end].iter().filter(|s| s.visible) {
        if shape_may_be_visible(s, &view, camera.zoom) {
            draw_shape(pixmap, s, t);
        }
    }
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
            ..Style::default()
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

    fn line_doc(style: Style) -> Document {
        let mut d = Document::new();
        d.width = 100.0;
        d.height = 40.0;
        d.add(
            ShapeKind::Line {
                a: Vec2::new(20.0, 20.0),
                b: Vec2::new(80.0, 20.0),
            },
            style,
        );
        d
    }

    fn stroked(width: f32) -> Style {
        Style {
            fill: None,
            stroke: Some(Color::BLACK),
            stroke_width: width,
            ..Style::default()
        }
    }

    fn painted(pm: &Pixmap, x: u32, y: u32) -> bool {
        pm.pixel(x, y).unwrap().red() < 128
    }

    #[test]
    fn dash_leaves_gaps_and_continuous_does_not() {
        let cont = render_artboard(&line_doc(stroked(4.0)), 1.0);
        assert!(painted(&cont, 25, 20) && painted(&cont, 35, 20));
        let st = Style {
            dash: [10.0, 10.0],
            ..stroked(4.0)
        };
        let pm = render_artboard(&line_doc(st), 1.0);
        // Rayas en 20..30, 40..50, 60..70; huecos en 30..40, 50..60.
        assert!(painted(&pm, 25, 20) && painted(&pm, 45, 20) && painted(&pm, 65, 20));
        assert!(!painted(&pm, 35, 20) && !painted(&pm, 55, 20));
    }

    #[test]
    fn dash_with_zero_total_is_continuous() {
        let st = Style {
            dash: [0.0, 0.0],
            ..stroked(4.0)
        };
        assert_eq!(st.dash_pattern(), None);
        let a = render_artboard(&line_doc(st), 1.0);
        let b = render_artboard(&line_doc(stroked(4.0)), 1.0);
        assert_eq!(a.data(), b.data());
        // Un patrón no válido (que no debería llegar aquí) no hace entrar en pánico.
        for bad in [[-1.0, 2.0], [f32::NAN, 1.0], [f32::INFINITY, 1.0]] {
            let st = Style {
                dash: bad,
                ..stroked(4.0)
            };
            assert_eq!(st.dash_pattern(), None);
            let _ = render_artboard(&line_doc(st), 1.0);
        }
    }

    #[test]
    fn round_cap_with_zero_dash_draws_dots() {
        let st = Style {
            cap: crate::model::Cap::Round,
            dash: [0.0, 20.0],
            ..stroked(6.0)
        };
        let pm = render_artboard(&line_doc(st), 1.0);
        // Puntos en x = 20, 40, 60, 80 (radio 3).
        for x in [20, 40, 60] {
            assert!(painted(&pm, x, 20), "falta el punto en x={x}");
        }
        assert!(!painted(&pm, 30, 20) && !painted(&pm, 50, 20));
    }

    #[test]
    fn caps_extend_the_line_differently() {
        use crate::model::Cap;
        let at = |cap| {
            render_artboard(
                &line_doc(Style {
                    cap,
                    ..stroked(10.0)
                }),
                1.0,
            )
        };
        let (butt, round, square) = (at(Cap::Butt), at(Cap::Round), at(Cap::Square));
        // Justo antes del extremo (x = 20): solo plano lo deja vacío.
        assert!(!painted(&butt, 17, 20));
        assert!(painted(&round, 17, 20) && painted(&square, 17, 20));
        // La esquina del cuadrado solo la cubre el extremo cuadrado.
        assert!(painted(&square, 15, 15));
        assert!(!painted(&round, 15, 15) && !painted(&butt, 15, 15));
    }

    #[test]
    fn joins_shape_the_outer_corner() {
        use crate::model::Join;
        let at = |join| {
            let mut d = Document::new();
            d.width = 100.0;
            d.height = 100.0;
            d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(20.0, 20.0, 60.0, 60.0),
                },
                Style {
                    join,
                    ..stroked(10.0)
                },
            );
            render_artboard(&d, 1.0)
        };
        let (miter, round, bevel) = (at(Join::Miter), at(Join::Round), at(Join::Bevel));
        assert!(painted(&miter, 15, 15), "el inglete llega a la esquina");
        assert!(!painted(&round, 15, 15) && !painted(&bevel, 15, 15));
        // El bisel corta más que el redondeo en la diagonal.
        assert!(painted(&round, 17, 17) && !painted(&bevel, 17, 17));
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
                ..Style::default()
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
    fn culls_offscreen_shapes_without_changing_pixels() {
        let mut d = Document::new();
        let inside = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(10.0, 10.0, 20.0, 20.0),
            },
            solid(RED),
        );
        // Fuera de la vista, pero con un trazo grueso que entra en ella: no se descarta.
        let thick = d.add(
            ShapeKind::Line {
                a: Vec2::new(-5.0, 40.0),
                b: Vec2::new(-5.0, 60.0),
            },
            Style {
                fill: None,
                stroke: Some(BLUE),
                stroke_width: 30.0,
                ..Style::default()
            },
        );
        let far = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(500.0, 500.0, 20.0, 20.0),
            },
            solid(BLUE),
        );
        let cam = Camera::default();
        let view = visible_world_rect(&cam, 100, 100);
        assert_eq!(view, Rect::from_xywh(0.0, 0.0, 100.0, 100.0));
        assert!(shape_may_be_visible(d.get(inside).unwrap(), &view, 1.0));
        assert!(shape_may_be_visible(d.get(thick).unwrap(), &view, 1.0));
        assert!(!shape_may_be_visible(d.get(far).unwrap(), &view, 1.0));
        // Con la cámara desplazada la forma lejana entra en la vista.
        let cam2 = Camera::new(Vec2::new(-480.0, -480.0), 1.0);
        assert!(shape_may_be_visible(
            d.get(far).unwrap(),
            &visible_world_rect(&cam2, 100, 100),
            1.0
        ));
        // El resultado es idéntico al de dibujar todo sin descarte.
        let culled = render_document(&d, &cam, 100, 100, true);
        let mut full = new_pixmap(100, 100);
        let t = camera_transform(&cam);
        full.fill_rect(
            tiny_skia::Rect::from_ltrb(0.0, 0.0, 800.0, 600.0).unwrap(),
            &paint(d.background),
            t,
            None,
        );
        for s in &d.shapes {
            draw_shape(&mut full, s, t);
        }
        assert_eq!(culled.data(), full.data());
        assert_eq!(
            pixel_rgba(&culled, 2, 50),
            Some(BLUE),
            "el trazo grueso que entra se dibuja"
        );
    }

    #[test]
    fn layers_compose_like_full_render() {
        let mut d = Document::new();
        for i in 0..6 {
            let c = if i % 2 == 0 { RED } else { BLUE };
            d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(i as f32 * 5.0, 0.0, 20.0, 20.0),
                },
                solid(c),
            );
        }
        let cam = Camera::default();
        let full = render_document(&d, &cam, 60, 30, true);
        let mut base = render_layers(&d, &cam, 60, 30, true, 0..3);
        draw_layers(&mut base, &d, &cam, 3..6);
        assert_eq!(base.data(), full.data());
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
