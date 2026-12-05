//! Integración: formato `.trazo.json` (ida y vuelta, versiones, validación).
mod common;

use common::sample_doc;
use std::path::PathBuf;
use trazo::io::{IoError, SCHEMA_VERSION, from_json, load, save, to_json};
use trazo::{Color, Document, Rect, ShapeKind, Style, Vec2};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("trazo-it-ser-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn with_version(v: serde_json::Value) -> String {
    let mut j: serde_json::Value = serde_json::from_str(&to_json(&sample_doc())).unwrap();
    j["schema_version"] = v;
    j.to_string()
}

fn no_panic<T>(f: impl FnOnce() -> T + std::panic::UnwindSafe) -> Result<T, String> {
    std::panic::catch_unwind(f).map_err(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()
    })
}

#[test]
fn roundtrip_all_kinds_and_alpha() {
    let d = sample_doc();
    let json = to_json(&d);
    let back = from_json(&json).unwrap();
    assert_eq!(back, d);
    assert_eq!(to_json(&back), json, "serialización estable");
    // Colores con alfa en hex de 8 dígitos, opacos con 6.
    assert!(json.contains("\"#ff000080\""));
    assert!(json.contains("\"#0080ff00\""), "alfa 0 se conserva");
    assert!(json.contains("\"#00000001\""));
    assert!(json.contains("\"#010203\""));
    assert!(json.contains("\"#fafaf0c8\""));
    for t in ["\"Rect\"", "\"Ellipse\"", "\"Line\"", "\"Path\""] {
        assert!(json.contains(t), "{t}");
    }
    assert_eq!(back.get(2).unwrap().style.fill, Some(Color::rgba(0, 128, 255, 0)));
    assert!(!back.get(2).unwrap().visible && back.get(4).unwrap().locked);
}

#[test]
fn roundtrip_through_file_and_awkward_floats() {
    let mut d = sample_doc();
    d.add(
        ShapeKind::Rect { rect: Rect::from_xywh(0.1, 1.0 / 3.0, 1e-7, 123456.79) },
        Style { fill: None, stroke: None, stroke_width: 0.0 , ..Style::default()},
    );
    d.add(
        ShapeKind::Line { a: Vec2::new(-0.0, f32::MIN_POSITIVE), b: Vec2::new(3.4e38, -3.4e38) },
        Style::default(),
    );
    let p = tmp("ida-vuelta.trazo.json");
    save(&p, &d).unwrap();
    assert_eq!(load(&p).unwrap(), d, "f32 exactos tras ida y vuelta");
}

#[test]
fn schema_version_missing_future_zero_non_integer() {
    let mut j: serde_json::Value = serde_json::from_str(&to_json(&sample_doc())).unwrap();
    j.as_object_mut().unwrap().remove("schema_version");
    assert_eq!(from_json(&j.to_string()), Err(IoError::MissingVersion));
    assert_eq!(from_json(&with_version(serde_json::Value::Null)), Err(IoError::MissingVersion));

    let e = from_json(&with_version(serde_json::json!(SCHEMA_VERSION + 1))).unwrap_err();
    assert_eq!(e, IoError::UnsupportedVersion { found: SCHEMA_VERSION as u64 + 1, supported: SCHEMA_VERSION });
    assert!(e.to_string().contains("actualiza"));
    let e = from_json(&with_version(serde_json::json!(u64::MAX))).unwrap_err();
    assert!(matches!(e, IoError::UnsupportedVersion { found: u64::MAX, .. }));

    assert!(matches!(from_json(&with_version(serde_json::json!(0))), Err(IoError::InvalidDocument(_))));
    for v in [serde_json::json!(1.5), serde_json::json!(1.0), serde_json::json!(-1), serde_json::json!("1"), serde_json::json!([1]), serde_json::json!(true)] {
        assert!(from_json(&with_version(v.clone())).is_err(), "schema_version {v} debe rechazarse");
    }
    // La versión actual y la anterior (se migra) sí cargan.
    assert!(from_json(&with_version(serde_json::json!(SCHEMA_VERSION))).is_ok());
    assert!(from_json(&with_version(serde_json::json!(1))).is_ok());
    assert!(from_json(&with_version(serde_json::json!(2))).is_ok());
    assert!(from_json(&with_version(serde_json::json!(3))).is_ok());
}

#[test]
fn corrupt_json() {
    let good = to_json(&sample_doc());
    for bad in [
        "",
        "   ",
        "{",
        "null",
        "[]",
        "42",
        "\"texto\"",
        &good[..good.len() / 2],
        &good.replacen("{", "{,", 1),
    ] {
        let r = from_json(bad);
        assert!(r.is_err(), "{bad:?} debe fallar");
    }
    assert!(matches!(from_json("{"), Err(IoError::InvalidJson(_))));
    assert!(matches!(from_json(&good[..good.len() / 2]), Err(IoError::InvalidJson(_))));
    // JSON válido pero estructura mala
    assert!(matches!(from_json(r#"{"schema_version":1}"#), Err(IoError::InvalidDocument(_))));
    assert!(matches!(from_json(r#"{"schema_version":1,"document":[]}"#), Err(IoError::InvalidDocument(_))));
    let bad_color = good.replacen("\"#ff000080\"", "\"#ff00008\"", 1);
    assert!(matches!(from_json(&bad_color), Err(IoError::InvalidDocument(_))));
    let bad_type = good.replacen("\"type\": \"Ellipse\"", "\"type\": \"Triangulo\"", 1);
    assert!(matches!(from_json(&bad_type), Err(IoError::InvalidDocument(_))));
    let neg_width = good.replacen("\"width\": 320.0", "\"width\": -320.0", 1);
    assert_ne!(neg_width, good);
    assert!(matches!(from_json(&neg_width), Err(IoError::InvalidDocument(_))));
    let zero_h = good.replacen("\"height\": 240.0", "\"height\": 0.0", 1);
    assert!(matches!(from_json(&zero_h), Err(IoError::InvalidDocument(_))));
    let huge = good.replacen("\"x\": 300.0", "\"x\": 1e39", 1);
    assert_ne!(huge, good);
    assert!(matches!(from_json(&huge), Err(IoError::InvalidDocument(_))), "coordenada que desborda f32");
}

#[test]
fn duplicate_and_zero_ids_rejected() {
    let mut d = sample_doc();
    d.shapes[3].id = d.shapes[0].id;
    assert!(matches!(from_json(&to_json(&d)), Err(IoError::InvalidDocument(m)) if m.contains("duplicado")));
    let mut d = sample_doc();
    d.shapes[2].id = 0;
    assert!(matches!(from_json(&to_json(&d)), Err(IoError::InvalidDocument(_))));
}

#[test]
fn next_id_repair() {
    for bad in [0u64, 1, 3, 4] {
        let mut d = sample_doc();
        d.next_id = bad;
        let back = from_json(&to_json(&d)).unwrap();
        assert_eq!(back.next_id, 5, "next_id {bad} reparado");
    }
    let mut d = sample_doc();
    d.next_id = 50;
    assert_eq!(from_json(&to_json(&d)).unwrap().next_id, 50, "uno válido se respeta");
    let mut d = Document::new();
    d.next_id = 0;
    assert_eq!(from_json(&to_json(&d)).unwrap().next_id, 1);
    // Tras reparar, añadir no colisiona.
    let mut d = sample_doc();
    d.next_id = 1;
    let mut back = from_json(&to_json(&d)).unwrap();
    let id = back.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0) }, Style::default());
    assert!(back.shapes.iter().filter(|s| s.id == id).count() == 1);
}

#[test]
fn huge_shape_id_does_not_panic() {
    let json = to_json(&sample_doc()).replacen("\"id\": 4", &format!("\"id\": {}", u64::MAX), 1);
    let r = no_panic(|| from_json(&json));
    assert!(r.is_ok(), "from_json entró en pánico: {:?}", r.err());
    // Si carga, añadir una forma no debe entrar en pánico ni repetir id.
    if let Ok(Ok(mut d)) = r {
        let r2 = no_panic(move || {
            let id = d.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0) }, Style::default());
            d.shapes.iter().filter(|s| s.id == id).count()
        });
        assert_eq!(r2, Ok(1));
    }
}

#[test]
fn huge_next_id_then_add_does_not_panic() {
    let mut j: serde_json::Value = serde_json::from_str(&to_json(&sample_doc())).unwrap();
    j["document"]["next_id"] = serde_json::json!(u64::MAX);
    let r = no_panic(move || {
        let mut d = from_json(&j.to_string()).ok()?;
        let a = d.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0) }, Style::default());
        let b = d.add(ShapeKind::Rect { rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0) }, Style::default());
        Some((a, b))
    });
    match r {
        Err(msg) => panic!("pánico al añadir tras cargar next_id=u64::MAX: {msg}"),
        Ok(Some((a, b))) => assert_ne!(a, b, "ids repetidos"),
        Ok(None) => {} // rechazarlo al cargar también sería aceptable
    }
}

#[test]
fn missing_file_and_directory() {
    let r = load(tmp("no-existe-nunca.trazo.json"));
    assert!(matches!(r, Err(IoError::Io(ref m)) if m.contains("no-existe-nunca")));
    let dir = std::env::temp_dir();
    assert!(matches!(load(&dir), Err(IoError::Io(_))));
    assert!(matches!(save(dir.join("no/existe/x.json"), &Document::new()), Err(IoError::Io(_))));
}

#[test]
fn handwritten_fixture_loads() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ejemplo.trazo.json");
    let d = load(path).expect("el fixture escrito a mano debe cargar");
    assert_eq!((d.width, d.height), (640.0, 480.0));
    assert_eq!(d.background, Color::rgb(0xff, 0xfd, 0xf5));
    assert_eq!(d.shapes.len(), 4);
    assert_eq!(d.next_id, 8, "next_id reparado a max(id)+1");
    // Rectángulo invertido reparado
    let ShapeKind::Rect { rect } = d.get(1).unwrap().kind else { panic!() };
    assert_eq!(rect, Rect::from_xywh(0.0, 0.0, 640.0, 300.0));
    // Valores por defecto: name vacío, visible true, locked false, c_in/c_out None
    let sol = d.get(7).unwrap();
    assert_eq!(sol.name, "");
    assert!(sol.visible && sol.locked);
    assert_eq!(sol.style.fill, Some(Color::rgba(0xff, 0xd7, 0, 0x80)));
    assert!(!d.get(3).unwrap().visible && !d.get(3).unwrap().locked);
    let ShapeKind::Path { nodes, closed } = &d.get(4).unwrap().kind else { panic!() };
    assert!(*closed);
    assert_eq!(nodes.len(), 4);
    assert_eq!(nodes[0].c_in, None);
    assert_eq!(nodes[1].c_out, Some(Vec2::new(200.0, 250.0)));
    // Orden del documento conservado
    assert_eq!(d.shapes.iter().map(|s| s.id).collect::<Vec<_>>(), vec![1, 7, 3, 4]);
    // Y vuelve a guardarse y cargarse igual.
    assert_eq!(from_json(&to_json(&d)).unwrap(), d);
}

#[test]
fn v1_fixture_opens_and_migrates() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ejemplo-v1.trazo.json");
    let text = std::fs::read_to_string(path).unwrap();
    let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(raw["schema_version"], 1, "el fixture es de la versión 1");
    let d = load(path).expect("un archivo v1 debe abrirse");
    assert_eq!(d.shapes.len(), 4);
    assert!(d.shapes.iter().all(|s| s.group.is_none()), "v1 no tiene grupos");
    // Al guardar se escribe la versión actual y se vuelve a leer igual.
    let json = to_json(&d);
    let j: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(j["schema_version"], SCHEMA_VERSION);
    assert!(!json.contains("\"group\""), "sin grupos no se escribe el campo");
    assert_eq!(from_json(&json).unwrap(), d);
}

#[test]
fn groups_roundtrip_and_repair() {
    let mut d = sample_doc();
    let ids: Vec<u64> = d.shapes.iter().map(|s| s.id).collect();
    let g = trazo::ops::group(&mut d, &[ids[0], ids[2]]).unwrap();
    let json = to_json(&d);
    assert!(json.contains(&format!("\"group\": {g}")));
    let back = from_json(&json).unwrap();
    assert_eq!(back, d);
    assert_eq!(back.get(ids[0]).unwrap().group, Some(g));
    assert!(back.next_id > g);

    let set = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut j: serde_json::Value = serde_json::from_str(&json).unwrap();
        f(&mut j);
        from_json(&j.to_string())
    };
    // Id de grupo 0 o mayor que MAX_ID: inválido.
    for bad in [0u64, (1u64 << 53) + 1] {
        let r = set(&|j| j["document"]["shapes"][0]["group"] = serde_json::json!(bad));
        assert!(matches!(r, Err(IoError::InvalidDocument(_))), "grupo {bad}");
    }
    // Un grupo de una sola forma se disuelve al cargar.
    let r = set(&|j| j["document"]["shapes"][2]["group"] = serde_json::Value::Null).unwrap();
    assert!(r.shapes.iter().all(|s| s.group.is_none()));
    // next_id se repara por encima de los ids de grupo.
    let r = set(&|j| {
        j["document"]["next_id"] = serde_json::json!(1);
        for i in [0, 2] {
            j["document"]["shapes"][i]["group"] = serde_json::json!(900);
        }
    })
    .unwrap();
    assert_eq!(r.next_id, 901);
}

#[test]
fn v2_fixture_opens_and_migrates_without_guides() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ejemplo-v2.trazo.json");
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(raw["schema_version"], 2, "el fixture es de la versión 2");
    let d = load(path).expect("un archivo v2 debe abrirse");
    assert_eq!(d.shapes.len(), 4);
    assert!(d.guides.is_empty());
    assert_eq!(d.shapes[0].group, Some(10), "los grupos de la v2 se conservan");
    let json = to_json(&d);
    let j: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(j["schema_version"], SCHEMA_VERSION);
    assert!(!json.contains("guides"), "sin guías no se escribe el campo");
    assert_eq!(from_json(&json).unwrap(), d);
}

#[test]
fn v3_fixture_opens_with_guides_and_default_stroke_options() {
    use trazo::{Cap, Join};
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ejemplo-v3.trazo.json");
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(raw["schema_version"], 3, "el fixture es de la versión 3");
    let d = load(path).expect("un archivo v3 debe abrirse");
    assert_eq!(d.guides.len(), 2, "las guías de la v3 se conservan");
    for s in &d.shapes {
        assert_eq!(s.style.cap, Cap::Butt);
        assert_eq!(s.style.join, Join::Miter);
        assert_eq!(s.style.dash, [0.0, 0.0]);
    }
    let json = to_json(&d);
    assert!(!json.contains("\"cap\"") && !json.contains("\"dash\""), "los valores por defecto no se escriben");
    let j: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(j["schema_version"], SCHEMA_VERSION);
    assert_eq!(from_json(&json).unwrap(), d);
}

#[test]
fn stroke_options_roundtrip_and_invalid_dash_is_rejected() {
    use trazo::{Cap, Join};
    let mut d = sample_doc();
    d.shapes[0].style.cap = Cap::Round;
    d.shapes[0].style.join = Join::Bevel;
    d.shapes[0].style.dash = [6.0, 3.5];
    let json = to_json(&d);
    assert!(json.contains("\"round\"") && json.contains("\"bevel\""));
    assert_eq!(from_json(&json).unwrap(), d);
    // Un patrón negativo se rechaza al cargar; NaN/inf no existen en JSON, pero la
    // validación también los rechaza si llegan por otra vía.
    let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
    v["document"]["shapes"][0]["style"]["dash"] = serde_json::json!([-1.0, 2.0]);
    assert!(matches!(from_json(&v.to_string()), Err(IoError::InvalidDocument(_))));
    for bad in [[f32::NAN, 2.0], [2.0, f32::INFINITY], [-1.0, 2.0]] {
        let mut b = d.clone();
        b.shapes[0].style.dash = bad;
        assert!(matches!(trazo::io::validate_and_repair(&mut b), Err(IoError::InvalidDocument(_))));
    }
}

#[test]
fn guides_roundtrip_and_non_finite_guides_are_dropped() {
    use trazo::{Guide, GuideAxis};
    let mut d = sample_doc();
    d.guides = vec![
        Guide { axis: GuideAxis::Horizontal, pos: 120.5 },
        Guide { axis: GuideAxis::Vertical, pos: -30.0 },
    ];
    let json = to_json(&d);
    assert!(json.contains("\"horizontal\"") && json.contains("\"vertical\""));
    assert_eq!(from_json(&json).unwrap(), d);
    // Una guía no finita se descarta al reparar (sin error).
    d.guides.push(Guide { axis: GuideAxis::Vertical, pos: f32::NAN });
    d.guides.push(Guide { axis: GuideAxis::Horizontal, pos: f32::INFINITY });
    trazo::io::validate_and_repair(&mut d).unwrap();
    assert_eq!(d.guides.len(), 2);
    // Una v2 con un campo `guides` colado se queda sin él.
    let mut j: serde_json::Value = serde_json::from_str(&json).unwrap();
    j["schema_version"] = serde_json::json!(2);
    assert!(from_json(&j.to_string()).unwrap().guides.is_empty());
}

#[test]
fn tiny_dash_values_are_repaired_on_load() {
    use trazo::model::{DASH_MIN, normalize_dash};
    assert_eq!(normalize_dash([1e-4, 1e-4]), [0.0, 0.0], "hueco invisible: continuo");
    assert_eq!(normalize_dash([1e-30, 0.0]), [0.0, 0.0]);
    assert_eq!(normalize_dash([0.0, 1e-9]), [0.0, 0.0]);
    assert_eq!(normalize_dash([0.001, 5.0]), [DASH_MIN, 5.0], "raya minúscula sube al mínimo");
    assert_eq!(normalize_dash([0.0, 2.0]), [0.0, 2.0], "puntos: raya 0 se conserva");
    assert_eq!(normalize_dash([6.0, 3.5]), [6.0, 3.5]);
    let mut d = sample_doc();
    d.shapes[0].style.dash = [1e-4, 1e-4];
    d.shapes[1].style.dash = [0.001, 5.0];
    let back = from_json(&to_json(&d)).unwrap();
    assert_eq!(back.shapes[0].style.dash, [0.0, 0.0]);
    assert_eq!(back.shapes[1].style.dash, [DASH_MIN, 5.0]);
}
