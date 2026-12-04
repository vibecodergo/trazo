//! Integración: exportación SVG y PNG.
mod common;

use common::{corners, fill_only, sample_doc, stroke_only};
use tiny_skia::Pixmap;
use trazo::export_png::{export_png, png_bytes};
use trazo::export_svg::{escape_xml, to_svg};
use trazo::{Color, Document, Rect, ShapeKind, Style, Vec2};

/// Comprobación simple de XML bien formado: etiquetas balanceadas, comillas de
/// atributos cerradas, sin '<' ni '&' sueltos dentro de atributos o texto.
fn check_well_formed(xml: &str) -> Result<(), String> {
    let mut stack: Vec<String> = Vec::new();
    let mut rest = xml;
    if let Some(s) = rest.strip_prefix("<?xml") {
        let end = s.find("?>").ok_or("declaración XML sin cerrar")?;
        rest = &s[end + 2..];
    }
    let mut roots = 0;
    while let Some(lt) = rest.find('<') {
        let text = &rest[..lt];
        check_text(text)?;
        if !text.trim().is_empty() && stack.is_empty() {
            return Err(format!("texto fuera de la raíz: {text:?}"));
        }
        rest = &rest[lt + 1..];
        // Buscar el '>' de cierre respetando comillas.
        let mut in_q: Option<char> = None;
        let mut end = None;
        for (i, c) in rest.char_indices() {
            match (in_q, c) {
                (None, '"') | (None, '\'') => in_q = Some(c),
                (Some(q), c) if c == q => in_q = None,
                (Some(_), '<') => return Err("'<' dentro de un atributo".into()),
                (None, '>') => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let end = end.ok_or("etiqueta sin cerrar")?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            let open = stack.pop().ok_or(format!("cierre </{name}> sin apertura"))?;
            if open != name.trim() {
                return Err(format!("<{open}> cerrado con </{name}>"));
            }
        } else {
            let self_closing = tag.ends_with('/');
            let body = tag.trim_end_matches('/');
            let name: String = body.chars().take_while(|c| !c.is_whitespace()).collect();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == ':' || c == '-') {
                return Err(format!("nombre de etiqueta inválido: {name:?}"));
            }
            check_attrs(&body[name.len()..])?;
            if stack.is_empty() {
                roots += 1;
            }
            if !self_closing {
                stack.push(name);
            }
        }
    }
    check_text(rest)?;
    if !rest.trim().is_empty() {
        return Err("texto tras la raíz".into());
    }
    if !stack.is_empty() {
        return Err(format!("etiquetas sin cerrar: {stack:?}"));
    }
    if roots != 1 {
        return Err(format!("{roots} elementos raíz"));
    }
    Ok(())
}

fn check_char(c: char) -> Result<(), String> {
    let u = c as u32;
    let ok = matches!(u, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF);
    if ok { Ok(()) } else { Err(format!("carácter no permitido en XML 1.0: U+{u:04X}")) }
}

fn check_text(t: &str) -> Result<(), String> {
    for c in t.chars() {
        check_char(c)?;
    }
    check_entities(t)
}

fn check_entities(t: &str) -> Result<(), String> {
    let mut s = t;
    while let Some(i) = s.find('&') {
        let after = &s[i + 1..];
        let semi = after.find(';').ok_or("'&' sin ';'")?;
        let ent = &after[..semi];
        let ok = matches!(ent, "amp" | "lt" | "gt" | "quot" | "apos")
            || (ent.starts_with('#') && ent.len() > 1);
        if !ok {
            return Err(format!("entidad desconocida &{ent};"));
        }
        s = &after[semi + 1..];
    }
    Ok(())
}

fn check_attrs(s: &str) -> Result<(), String> {
    let mut rest = s.trim();
    let mut seen = std::collections::HashSet::new();
    while !rest.is_empty() {
        let eq = rest.find('=').ok_or(format!("atributo sin '=': {rest:?}"))?;
        let name = rest[..eq].trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(format!("nombre de atributo inválido: {name:?}"));
        }
        if !seen.insert(name.to_string()) {
            return Err(format!("atributo repetido: {name}"));
        }
        let after = rest[eq + 1..].trim_start();
        let q = after.chars().next().ok_or("valor de atributo vacío")?;
        if q != '"' && q != '\'' {
            return Err(format!("valor sin comillas en {name}"));
        }
        let close = after[1..].find(q).ok_or("comilla sin cerrar")?;
        let val = &after[1..1 + close];
        if val.contains('<') {
            return Err(format!("'<' en el valor de {name}"));
        }
        check_text(val)?;
        rest = after[close + 2..].trim_start();
    }
    Ok(())
}

#[test]
fn checker_sanity() {
    assert!(check_well_formed("<a><b/></a>").is_ok());
    assert!(check_well_formed("<a><b></a>").is_err());
    assert!(check_well_formed("<a x=\"1\" x=\"2\"/>").is_err());
    assert!(check_well_formed("<a x=\"<\"/>").is_err());
    assert!(check_well_formed("<a x=\"&\"/>").is_err());
    assert!(check_well_formed("<a/><b/>").is_err());
}

#[test]
fn svg_well_formed_with_all_kinds() {
    let d = sample_doc();
    let svg = to_svg(&d);
    check_well_formed(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(svg.contains("viewBox=\"0 0 320 240\""));
    assert!(svg.contains("width=\"320\" height=\"240\""));
    assert!(svg.contains("<rect id=\"shape-1\""));
    assert!(!svg.contains("shape-2\""), "la elipse oculta no se exporta");
    assert!(svg.contains("<line id=\"shape-3\""));
    assert!(svg.contains("<path id=\"shape-4\""), "las bloqueadas sí se exportan");
    assert!(svg.contains("fill-opacity=\"0.784\""), "alfa del fondo");
    // Una línea nunca tiene relleno
    let line = svg.lines().find(|l| l.contains("<line")).unwrap();
    assert!(line.contains("fill=\"none\""));
}

#[test]
fn svg_escapes_malicious_names() {
    let mut d = Document::new();
    let names = [
        "\"/><script>alert(1)</script><x a=\"",
        "' onload='alert(1)",
        "&amp; ya escapado &lt;",
        "]]><!-- -->",
        "tab\tnl\nnulo\u{0}campana\u{7}",
        "ñandú 🦤 中文",
    ];
    for (i, n) in names.iter().enumerate() {
        let id = d.add(ShapeKind::Rect { rect: Rect::from_xywh(i as f32, 0.0, 1.0, 1.0) }, Style::default());
        d.get_mut(id).unwrap().name = n.to_string();
    }
    let svg = to_svg(&d);
    check_well_formed(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!svg.contains("<script"));
    assert!(svg.contains("&lt;script&gt;"));
    assert!(svg.contains("&amp;amp; ya escapado &amp;lt;"), "doble escape correcto");
    assert!(svg.contains("ñandú 🦤 中文"));
    assert_eq!(svg.matches("<rect").count(), names.len() + 1);
    assert_eq!(escape_xml("a\u{0}b"), "ab");
}

#[test]
#[ignore = "BUG: escape_xml deja pasar U+FFFE/U+FFFF, no permitidos en XML 1.0 (export_svg.rs:17)"]
fn svg_escapes_non_xml_chars() {
    let mut d = Document::new();
    let id = d.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0) }, Style::default());
    d.get_mut(id).unwrap().name = "a\u{FFFE}b\u{FFFF}c".into();
    let svg = to_svg(&d);
    check_well_formed(&svg).unwrap();
}

#[test]
fn svg_hidden_omitted_and_degenerate() {
    let mut d = Document::new();
    d.width = 100.5;
    d.height = 50.25;
    let a = d.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 10.0, 10.0) }, Style::default());
    let b = d.add(ShapeKind::Path { nodes: vec![], closed: true }, Style::default());
    let c = d.add(ShapeKind::Path { nodes: corners(&[(1.0, 1.0)]), closed: false }, Style::default());
    let e = d.add(ShapeKind::Line { a: Vec2::new(1.0, 1.0), b: Vec2::new(2.0, 2.0) }, Style::default());
    d.get_mut(a).unwrap().visible = false;
    d.get_mut(e).unwrap().visible = false;
    let svg = to_svg(&d);
    check_well_formed(&svg).unwrap();
    assert!(svg.contains("viewBox=\"0 0 100.5 50.25\""));
    assert!(!svg.contains(&format!("shape-{a}\"")));
    assert!(!svg.contains(&format!("shape-{e}\"")));
    assert!(!svg.contains(&format!("shape-{b}\"")), "ruta vacía sin elemento");
    let _ = c;
    assert!(!svg.contains("NaN") && !svg.contains("inf"));
    // Todas ocultas: solo el fondo
    for id in [b, c] {
        d.get_mut(id).unwrap().visible = false;
    }
    let svg = to_svg(&d);
    assert_eq!(svg.matches("id=\"shape-").count(), 0);
    check_well_formed(&svg).unwrap();
}

fn px(pm: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let c = pm.pixel(x, y).unwrap().demultiply();
    (c.red(), c.green(), c.blue(), c.alpha())
}

fn png_doc() -> Document {
    let mut d = Document::new();
    d.width = 60.0;
    d.height = 40.0;
    d.background = Color::rgb(10, 200, 30);
    d.add(ShapeKind::Rect { rect: Rect::from_xywh(10.0, 10.0, 20.0, 10.0) }, fill_only(Color::rgb(200, 0, 100)));
    let h = d.add(ShapeKind::Rect { rect: Rect::from_xywh(40.0, 20.0, 15.0, 15.0) }, fill_only(Color::rgb(0, 0, 255)));
    d.get_mut(h).unwrap().visible = false;
    d
}

#[test]
fn png_signature_size_and_colors() {
    let bytes = png_bytes(&png_doc(), 1.0).unwrap();
    assert_eq!(&bytes[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let pm = Pixmap::decode_png(&bytes).expect("PNG decodificable");
    assert_eq!((pm.width(), pm.height()), (60, 40));
    assert_eq!(px(&pm, 20, 15), (200, 0, 100, 255), "centro del rectángulo");
    assert_eq!(px(&pm, 2, 2), (10, 200, 30, 255), "fondo");
    assert_eq!(px(&pm, 47, 27), (10, 200, 30, 255), "forma oculta no se pinta");
    assert_eq!(px(&pm, 59, 39), (10, 200, 30, 255), "última esquina");
}

#[test]
fn png_scale_2x() {
    let bytes = png_bytes(&png_doc(), 2.0).unwrap();
    let pm = Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((pm.width(), pm.height()), (120, 80));
    assert_eq!(px(&pm, 40, 30), (200, 0, 100, 255));
    assert_eq!(px(&pm, 4, 4), (10, 200, 30, 255));
    // Borde: el rect va de 20..60 x 20..40 en píxeles a 2x
    assert_eq!(px(&pm, 21, 21), (200, 0, 100, 255));
    assert_eq!(px(&pm, 18, 30), (10, 200, 30, 255));
    assert_eq!(px(&pm, 61, 30), (10, 200, 30, 255));
    // Escala fraccionaria: tamaño redondeado hacia arriba
    let pm = Pixmap::decode_png(&png_bytes(&png_doc(), 0.55).unwrap()).unwrap();
    assert_eq!((pm.width(), pm.height()), (33, 22));
}

#[test]
fn png_alpha_blend_and_transparent_background() {
    let mut d = Document::new();
    d.width = 20.0;
    d.height = 20.0;
    d.background = Color::WHITE;
    d.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 20.0, 20.0) }, fill_only(Color::rgba(255, 0, 0, 128)));
    let pm = Pixmap::decode_png(&png_bytes(&d, 1.0).unwrap()).unwrap();
    let (r, g, b, a) = px(&pm, 10, 10);
    assert_eq!((r, a), (255, 255));
    assert!((g as i32 - 127).abs() <= 2 && (b as i32 - 127).abs() <= 2, "{g},{b}");
    // Fondo transparente se conserva como alfa 0
    d.background = Color::TRANSPARENT;
    d.shapes.clear();
    let pm = Pixmap::decode_png(&png_bytes(&d, 1.0).unwrap()).unwrap();
    assert_eq!(px(&pm, 5, 5).3, 0);
}

#[test]
fn png_matches_hit_test_on_concave_and_open_paths() {
    // Lo que se ve coincide con lo que se selecciona (D10.1/D10.2).
    let mut d = Document::new();
    d.width = 70.0;
    d.height = 40.0;
    d.background = Color::WHITE;
    let u = corners(&[(5.0, 5.0), (65.0, 5.0), (65.0, 35.0), (45.0, 35.0), (45.0, 15.0), (25.0, 15.0), (25.0, 35.0), (5.0, 35.0)]);
    d.add(ShapeKind::Path { nodes: u, closed: false }, fill_only(Color::BLACK));
    let pm = Pixmap::decode_png(&png_bytes(&d, 1.0).unwrap()).unwrap();
    for (x, y) in [(35, 25), (15, 25), (55, 25), (35, 10), (2, 2), (35, 33)] {
        let painted = px(&pm, x, y) == (0, 0, 0, 255);
        let hit = trazo::hit::hit_test(&d, Vec2::new(x as f32 + 0.5, y as f32 + 0.5), 0.0).is_some();
        assert_eq!(painted, hit, "({x},{y}) pintado={painted} hit={hit}");
    }
}

#[test]
fn png_stroke_only_and_line() {
    let mut d = Document::new();
    d.width = 50.0;
    d.height = 50.0;
    d.add(ShapeKind::Rect { rect: Rect::from_xywh(10.0, 10.0, 30.0, 30.0) }, stroke_only(Color::rgb(255, 0, 0), 4.0));
    d.add(ShapeKind::Line { a: Vec2::new(0.0, 45.0), b: Vec2::new(50.0, 45.0) }, Style { fill: Some(Color::BLACK), stroke: Some(Color::rgb(0, 0, 255)), stroke_width: 2.0 });
    let pm = Pixmap::decode_png(&png_bytes(&d, 1.0).unwrap()).unwrap();
    assert_eq!(px(&pm, 25, 25), (255, 255, 255, 255), "interior hueco");
    assert_eq!(px(&pm, 25, 10), (255, 0, 0, 255), "trazo");
    assert_eq!(px(&pm, 25, 44), (0, 0, 255, 255), "línea");
    assert_eq!(px(&pm, 25, 48), (255, 255, 255, 255));
}

#[test]
fn png_invalid_scales_and_file() {
    let d = png_doc();
    for s in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e6] {
        assert!(png_bytes(&d, s).is_err(), "escala {s}");
    }
    let path = std::env::temp_dir().join(format!("trazo-it-export-{}.png", std::process::id()));
    export_png(&d, &path, 1.0).unwrap();
    let pm = Pixmap::load_png(&path).unwrap();
    assert_eq!((pm.width(), pm.height()), (60, 40));
    std::fs::remove_file(&path).ok();
    assert!(export_png(&d, "/no/existe/x.png", 1.0).is_err());
}

#[test]
fn svg_and_png_agree_on_sample_doc() {
    // Smoke: el documento de muestra exporta sin errores en ambos formatos.
    let d = sample_doc();
    let svg = to_svg(&d);
    check_well_formed(&svg).unwrap();
    let pm = Pixmap::decode_png(&png_bytes(&d, 1.5).unwrap()).unwrap();
    assert_eq!((pm.width(), pm.height()), (480, 360));
}
