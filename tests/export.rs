//! Integración: exportación SVG y PNG.
mod common;

use common::{check_well_formed, corners, fill_only, sample_doc, stroke_only};
use tiny_skia::Pixmap;
use trazo::export_png::{export_png, png_bytes};
use trazo::export_svg::{escape_xml, to_svg};
use trazo::{Color, Document, Rect, ShapeKind, Style, Vec2};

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
    d.add(ShapeKind::Line { a: Vec2::new(0.0, 45.0), b: Vec2::new(50.0, 45.0) }, Style { fill: Some(Color::BLACK), stroke: Some(Color::rgb(0, 0, 255)), stroke_width: 2.0 , ..Style::default()});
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

/// FNV-1a de 64 bits (basta para detectar cambios de render byte a byte).
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// El render de los documentos existentes no cambia ni un byte al añadir opciones
/// de trazo (valores por defecto = comportamiento anterior). Hashes calculados con
/// la versión anterior a las opciones de trazo.
#[test]
fn existing_documents_render_byte_identical() {
    let golden = [
        ("ejemplos/demo.trazo.json", 1.0f32, 0x5b6caaa1dd74c74du64, 16249usize),
        ("ejemplos/demo.trazo.json", 2.0, 0x4885fcba50f4c488, 38213),
        ("tests/fixtures/ejemplo.trazo.json", 1.0, 0x91adf62c736adf68, 10345),
        ("tests/fixtures/ejemplo.trazo.json", 2.0, 0x9450f50db119b954, 18446),
        ("tests/fixtures/ejemplo-v1.trazo.json", 1.0, 0x91adf62c736adf68, 10345),
        ("tests/fixtures/ejemplo-v2.trazo.json", 2.0, 0x9450f50db119b954, 18446),
    ];
    for (f, scale, hash, len) in golden {
        let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), f);
        let d = trazo::io::load(&path).unwrap();
        let png = trazo::export_png::png_bytes(&d, scale).unwrap();
        assert_eq!((fnv1a(&png), png.len()), (hash, len), "{f} a escala {scale}");
    }
}

#[test]
fn svg_with_stroke_options_is_well_formed_and_png_differs() {
    use trazo::{Cap, Join};
    let mut d = Document::new();
    d.width = 100.0;
    d.height = 60.0;
    let style = Style {
        fill: None,
        stroke: Some(Color::BLACK),
        stroke_width: 6.0,
        cap: Cap::Round,
        join: Join::Round,
        dash: [8.0, 5.0],
    };
    d.add(ShapeKind::Rect { rect: Rect::from_xywh(10.0, 10.0, 80.0, 40.0) }, style);
    let svg = to_svg(&d);
    check_well_formed(&svg).unwrap();
    assert!(svg.contains("stroke-dasharray=\"8 5\"") && svg.contains("stroke-linecap=\"round\"") && svg.contains("stroke-linejoin=\"round\""));
    // Un documento con opciones de trazo se rasteriza distinto del mismo sin ellas.
    let mut plain = d.clone();
    plain.shapes[0].style = Style { cap: Cap::Butt, join: Join::Miter, dash: [0.0, 0.0], ..style };
    assert_ne!(png_bytes(&d, 1.0).unwrap(), png_bytes(&plain, 1.0).unwrap());
    // Y sobrevive a guardar/cargar.
    let back = trazo::io::from_json(&trazo::io::to_json(&d)).unwrap();
    assert_eq!(png_bytes(&back, 1.0).unwrap(), png_bytes(&d, 1.0).unwrap());
}

/// Medición (no es una prueba): `cargo test --release --test export -- --ignored --nocapture`.
#[test]
#[ignore = "medición de rendimiento; ejecutar a mano en release"]
fn perf_dashed_vs_continuous_1000_shapes() {
    use std::time::Instant;
    use trazo::Cap;
    let build = |dash: [f32; 2], cap: Cap| {
        let mut d = Document::new();
        d.width = 1600.0;
        d.height = 1000.0;
        for i in 0..1000 {
            let (x, y) = ((i % 40) as f32 * 38.0, (i / 40) as f32 * 38.0);
            d.add(
                ShapeKind::Ellipse { rect: Rect::from_xywh(x, y, 34.0, 30.0) },
                Style { fill: Some(Color::rgb(80, 140, 200)), stroke: Some(Color::BLACK), stroke_width: 2.0, cap, dash, ..Style::default() },
            );
        }
        d
    };
    let time = |d: &Document| {
        let t = Instant::now();
        for _ in 0..5 {
            let _ = trazo::render::render_artboard(d, 1.0);
        }
        t.elapsed().as_secs_f64() * 1000.0 / 5.0
    };
    let cont = time(&build([0.0, 0.0], Cap::Butt));
    let dash = time(&build([6.0, 4.0], Cap::Butt));
    let dots = time(&build([0.0, 4.0], Cap::Round));
    println!("1000 elipses: continuo {cont:.1} ms, discontinuo {dash:.1} ms, punteado {dots:.1} ms");
}
