//! Exportación a SVG generado a mano (ver D4).

use crate::model::{Cap, Color, Document, Join, Shape, ShapeKind};
use std::fmt::Write;

/// Escapa texto para atributos y contenido XML.
pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // Caracteres no permitidos en XML 1.0 (controles C0 salvo tab/LF/CR,
            // y los no-caracteres U+FFFE y U+FFFF): se omiten.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            '\u{FFFE}' | '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

/// Número compacto: sin decimales superfluos, sin "-0" y sin notación exponencial.
pub fn fmt_num(v: f32) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let r = (v as f64 * 1000.0).round() / 1000.0;
    if r == 0.0 {
        return "0".into();
    }
    let s = format!("{r:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn paint_attrs(out: &mut String, kind: &str, color: Option<Color>) {
    match color {
        Some(c) => {
            let _ = write!(out, " {kind}=\"#{:02x}{:02x}{:02x}\"", c.r, c.g, c.b);
            if c.a < 255 {
                let _ = write!(out, " {kind}-opacity=\"{}\"", fmt_num(c.a as f32 / 255.0));
            }
        }
        None => {
            let _ = write!(out, " {kind}=\"none\"");
        }
    }
}

fn style_attrs(shape: &Shape) -> String {
    let st = &shape.style;
    let mut out = String::new();
    let fill = if matches!(shape.kind, ShapeKind::Line { .. }) {
        None
    } else {
        st.fill
    };
    paint_attrs(&mut out, "fill", fill);
    let stroke = if st.stroke_width > 0.0 {
        st.stroke
    } else {
        None
    };
    paint_attrs(&mut out, "stroke", stroke);
    if stroke.is_some() {
        let _ = write!(out, " stroke-width=\"{}\"", fmt_num(st.stroke_width));
        // Solo se escriben cuando no son los valores por defecto de SVG
        // (butt / miter / continuo), así el SVG de documentos antiguos no cambia.
        if let Some([on, off]) = shape.dash_pattern() {
            let _ = write!(
                out,
                " stroke-dasharray=\"{} {}\"",
                fmt_num(on),
                fmt_num(off)
            );
        }
        match st.cap {
            Cap::Butt => {}
            Cap::Round => out.push_str(" stroke-linecap=\"round\""),
            Cap::Square => out.push_str(" stroke-linecap=\"square\""),
        }
        match st.join {
            Join::Miter => {}
            Join::Round => out.push_str(" stroke-linejoin=\"round\""),
            Join::Bevel => out.push_str(" stroke-linejoin=\"bevel\""),
        }
    }
    out
}

/// Atributo `d` de una ruta SVG para cualquier forma (usado para `Path`).
pub fn path_data(kind: &ShapeKind) -> String {
    let (segs, closed) = kind.outline_cubics();
    let mut d = String::new();
    let Some(first) = segs.first() else {
        return d;
    };
    let _ = write!(d, "M{} {}", fmt_num(first[0].x), fmt_num(first[0].y));
    for s in &segs {
        if s[1] == s[0] && s[2] == s[3] {
            let _ = write!(d, " L{} {}", fmt_num(s[3].x), fmt_num(s[3].y));
        } else {
            let _ = write!(
                d,
                " C{} {} {} {} {} {}",
                fmt_num(s[1].x),
                fmt_num(s[1].y),
                fmt_num(s[2].x),
                fmt_num(s[2].y),
                fmt_num(s[3].x),
                fmt_num(s[3].y)
            );
        }
    }
    if closed {
        d.push_str(" Z");
    }
    d
}

fn shape_element(shape: &Shape) -> Option<String> {
    let mut ident = format!(
        "id=\"shape-{}\" data-name=\"{}\"",
        shape.id,
        escape_xml(&shape.name)
    );
    // Los grupos se marcan en cada miembro (sin `<g>`, para no romper el orden z).
    if let Some(g) = shape.group {
        let _ = write!(ident, " data-group=\"{g}\"");
    }
    let style = style_attrs(shape);
    let el = match &shape.kind {
        ShapeKind::Rect { rect } => {
            let r = rect.normalized();
            format!(
                "<rect {ident} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{style}/>",
                fmt_num(r.min.x),
                fmt_num(r.min.y),
                fmt_num(r.width()),
                fmt_num(r.height())
            )
        }
        ShapeKind::Ellipse { rect } => {
            let r = rect.normalized();
            let c = r.center();
            format!(
                "<ellipse {ident} cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{style}/>",
                fmt_num(c.x),
                fmt_num(c.y),
                fmt_num(r.width() * 0.5),
                fmt_num(r.height() * 0.5)
            )
        }
        ShapeKind::Line { a, b } => format!(
            "<line {ident} x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{style}/>",
            fmt_num(a.x),
            fmt_num(a.y),
            fmt_num(b.x),
            fmt_num(b.y)
        ),
        ShapeKind::Path { .. } => {
            let d = path_data(&shape.kind);
            if d.is_empty() {
                return None;
            }
            format!("<path {ident} d=\"{d}\"{style}/>")
        }
    };
    Some(el)
}

/// Documento completo como SVG 1.1: `viewBox="0 0 width height"`, fondo como
/// `<rect>` y cada forma visible en orden (fondo a frente).
pub fn to_svg(doc: &Document) -> String {
    let (w, h) = (fmt_num(doc.width), fmt_num(doc.height));
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">"
    );
    let mut bg = String::new();
    paint_attrs(&mut bg, "fill", Some(doc.background));
    let _ = writeln!(
        out,
        "  <rect id=\"background\" x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\"{bg}/>"
    );
    for s in doc.shapes.iter().filter(|s| s.visible) {
        if let Some(el) = shape_element(s) {
            let _ = writeln!(out, "  {el}");
        }
    }
    out.push_str("</svg>\n");
    out
}

/// SVG con solo las formas `ids` (visibles, en orden z) y sin fondo. El `viewBox`
/// es el rectángulo que las contiene, con el trazo incluido (y mínimo 1 x 1); sin
/// formas se usa la mesa de trabajo. Es lo que Copiar deja en el portapapeles.
pub fn selection_svg(doc: &Document, ids: &[u64]) -> String {
    let shapes: Vec<&Shape> = doc
        .shapes
        .iter()
        .filter(|s| s.visible && ids.contains(&s.id))
        .collect();
    let bounds = shapes
        .iter()
        .map(|s| s.bounds_with_stroke())
        .reduce(|a, b| a.union(&b))
        .unwrap_or_else(|| doc.artboard());
    let (x, y) = (fmt_num(bounds.min.x), fmt_num(bounds.min.y));
    let (w, h) = (
        fmt_num(bounds.width().max(1.0)),
        fmt_num(bounds.height().max(1.0)),
    );
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" version=\"1.1\" width=\"{w}\" height=\"{h}\" viewBox=\"{x} {y} {w} {h}\">"
    );
    for s in shapes {
        if let Some(el) = shape_element(s) {
            let _ = writeln!(out, "  {el}");
        }
    }
    out.push_str("</svg>\n");
    out
}

pub fn save_svg(doc: &Document, path: impl AsRef<std::path::Path>) -> Result<(), String> {
    std::fs::write(path.as_ref(), to_svg(doc))
        .map_err(|e| format!("no se pudo escribir {}: {e}", path.as_ref().display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, Vec2};
    use crate::model::{PathNode, Style};

    #[test]
    fn numbers() {
        assert_eq!(fmt_num(10.0), "10");
        assert_eq!(fmt_num(-0.0), "0");
        assert_eq!(fmt_num(2.5), "2.5");
        assert_eq!(fmt_num(1.0 / 3.0), "0.333");
        assert_eq!(fmt_num(1e-7), "0");
        assert_eq!(fmt_num(123456.0), "123456");
    }

    #[test]
    fn escaping() {
        assert_eq!(
            escape_xml("a&b<c>\"d\"'e'"),
            "a&amp;b&lt;c&gt;&quot;d&quot;&apos;e&apos;"
        );
        assert_eq!(
            escape_xml("x\u{FFFE}y\u{FFFF}z\u{1}\u{10000}"),
            "xyz\u{10000}"
        );
    }

    fn svg_of(style: Style) -> String {
        let mut d = Document::new();
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 10.0, 10.0),
            },
            style,
        );
        to_svg(&d)
    }

    #[test]
    fn stroke_options_become_svg_attributes() {
        let base = Style {
            fill: None,
            stroke: Some(Color::BLACK),
            stroke_width: 3.0,
            ..Style::default()
        };
        // Por defecto no se escribe nada nuevo: el SVG de documentos antiguos no cambia.
        let plain = svg_of(base);
        assert!(!plain.contains("stroke-dasharray"));
        assert!(!plain.contains("stroke-linecap"));
        assert!(!plain.contains("stroke-linejoin"));
        let s = svg_of(Style {
            cap: Cap::Round,
            join: Join::Bevel,
            dash: [6.0, 2.5],
            ..base
        });
        assert!(s.contains(" stroke-width=\"3\" stroke-dasharray=\"6 2.5\" stroke-linecap=\"round\" stroke-linejoin=\"bevel\""));
        let s = svg_of(Style {
            cap: Cap::Square,
            join: Join::Round,
            ..base
        });
        assert!(s.contains("stroke-linecap=\"square\"") && s.contains("stroke-linejoin=\"round\""));
        assert!(!s.contains("stroke-dasharray"));
        // Punteado de puntos: raya de longitud 0 con extremo redondo.
        let s = svg_of(Style {
            cap: Cap::Round,
            dash: [0.0, 6.0],
            ..base
        });
        assert!(s.contains("stroke-dasharray=\"0 6\""));
        // Sin trazo (o grosor 0) no se escribe ninguna opción de trazo.
        let s = svg_of(Style {
            stroke: None,
            cap: Cap::Round,
            dash: [1.0, 1.0],
            ..base
        });
        assert!(!s.contains("stroke-"));
    }

    #[test]
    fn svg_contains_elements() {
        let mut d = Document::new();
        d.background = Color::rgb(0xee, 0xee, 0xee);
        let r = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(10.0, 20.0, 30.0, 40.0),
            },
            Style {
                fill: Some(Color::rgba(255, 0, 0, 128)),
                stroke: None,
                stroke_width: 0.0,
                ..Style::default()
            },
        );
        d.get_mut(r).unwrap().name = "<Mi \"rect\"> & 'co'".into();
        d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(0.0, 0.0, 20.0, 10.0),
            },
            Style {
                fill: None,
                stroke: Some(Color::BLACK),
                stroke_width: 2.5,
                ..Style::default()
            },
        );
        d.add(
            ShapeKind::Line {
                a: Vec2::new(1.0, 2.0),
                b: Vec2::new(3.0, 4.0),
            },
            Style {
                fill: Some(Color::WHITE),
                stroke: Some(Color::rgba(0, 0, 255, 51)),
                stroke_width: 1.0,
                ..Style::default()
            },
        );
        d.add(
            ShapeKind::Path {
                nodes: vec![
                    PathNode {
                        p: Vec2::new(0.0, 0.0),
                        c_in: None,
                        c_out: Some(Vec2::new(0.0, 10.0)),
                    },
                    PathNode {
                        p: Vec2::new(10.0, 0.0),
                        c_in: Some(Vec2::new(10.0, 10.0)),
                        c_out: None,
                    },
                    PathNode::corner(Vec2::new(5.0, -5.0)),
                ],
                closed: true,
            },
            Style::default(),
        );
        let hidden = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
            },
            Style::default(),
        );
        d.get_mut(hidden).unwrap().visible = false;

        let svg = to_svg(&d);
        assert!(svg.contains("viewBox=\"0 0 800 600\""));
        assert!(svg.contains("<rect id=\"background\" x=\"0\" y=\"0\" width=\"800\" height=\"600\" fill=\"#eeeeee\"/>"));
        assert!(svg.contains("data-name=\"&lt;Mi &quot;rect&quot;&gt; &amp; &apos;co&apos;\""));
        assert!(svg.contains("x=\"10\" y=\"20\" width=\"30\" height=\"40\" fill=\"#ff0000\" fill-opacity=\"0.502\" stroke=\"none\"/>"));
        assert!(svg.contains("<ellipse id=\"shape-2\""));
        assert!(svg.contains("cx=\"10\" cy=\"5\" rx=\"10\" ry=\"5\" fill=\"none\" stroke=\"#000000\" stroke-width=\"2.5\""));
        assert!(svg.contains("<line id=\"shape-3\""));
        assert!(svg.contains("x1=\"1\" y1=\"2\" x2=\"3\" y2=\"4\" fill=\"none\" stroke=\"#0000ff\" stroke-opacity=\"0.2\""));
        assert!(svg.contains("d=\"M0 0 C0 10 10 10 10 0 L5 -5 L0 0 Z\""));
        assert!(
            !svg.contains("shape-5"),
            "las formas ocultas no se exportan"
        );
        assert!(svg.trim_end().ends_with("</svg>"));
        // Orden: fondo antes que las formas, formas en orden del documento.
        let i_bg = svg.find("id=\"background\"").unwrap();
        let i1 = svg.find("shape-1").unwrap();
        let i4 = svg.find("shape-4").unwrap();
        assert!(i_bg < i1 && i1 < i4);
    }

    #[test]
    fn group_members_carry_data_group() {
        let mut d = Document::new();
        let mut ids = Vec::new();
        for i in 0..3 {
            ids.push(d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(i as f32 * 10.0, 0.0, 5.0, 5.0),
                },
                Style::default(),
            ));
        }
        let g = crate::ops::group(&mut d, &[ids[0], ids[2]]).unwrap();
        let svg = to_svg(&d);
        let attr = format!("data-group=\"{g}\"");
        assert_eq!(svg.matches(&attr).count(), 2);
        let line = |id: u64| {
            svg.lines()
                .find(|l| l.contains(&format!("id=\"shape-{id}\"")))
                .unwrap()
        };
        assert!(line(ids[0]).contains(&attr) && line(ids[2]).contains(&attr));
        assert!(!line(ids[1]).contains("data-group"));
        assert!(!svg.contains("<g"), "sin <g>: el orden z se conserva");
    }

    #[test]
    fn selection_svg_only_selected_with_stroke_bbox() {
        let mut d = Document::new();
        let a = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(10.0, 20.0, 30.0, 40.0),
            },
            Style {
                fill: Some(Color::BLACK),
                stroke: Some(Color::WHITE),
                stroke_width: 4.0,
                ..Style::default()
            },
        );
        let b = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(100.0, 100.0, 10.0, 10.0),
            },
            Style::default(),
        );
        let hidden = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
            },
            Style::default(),
        );
        d.get_mut(hidden).unwrap().visible = false;
        let svg = selection_svg(&d, &[a, hidden]);
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg "));
        assert!(svg.contains("viewBox=\"8 18 34 44\""), "{svg}");
        assert!(svg.contains(&format!("id=\"shape-{a}\"")));
        assert!(!svg.contains(&format!("shape-{b}")) && !svg.contains("background"));
        assert!(!svg.contains(&format!("shape-{hidden}")));
        assert!(svg.trim_end().ends_with("</svg>"));
        // Sin formas: la mesa de trabajo.
        assert!(selection_svg(&d, &[]).contains("viewBox=\"0 0 800 600\""));
    }
}
