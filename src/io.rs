//! Formato de archivo propio (`.trazo.json`) con `schema_version` (ver D3).

use crate::model::{Document, ShapeKind};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::path::Path;

/// Versión del esquema que escribe y entiende esta versión de Trazo.
pub const SCHEMA_VERSION: u32 = 4;
pub const APP_NAME: &str = "trazo";
/// Mayor id de forma admitido al cargar (2^53: entero exacto también en f64/JS).
pub const MAX_ID: u64 = 1 << 53;

/// Envoltorio del archivo en disco.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileFormat {
    pub schema_version: u32,
    #[serde(default)]
    pub app: String,
    pub document: Document,
}

#[derive(Debug, Clone, PartialEq)]
pub enum IoError {
    /// Error de lectura/escritura en disco.
    Io(String),
    /// El texto no es JSON válido.
    InvalidJson(String),
    /// Falta `schema_version` (o es `null`).
    MissingVersion,
    /// `schema_version` existe pero no es un entero no negativo (contiene el valor leído).
    InvalidVersion(String),
    /// El archivo es de una versión más nueva que la soportada.
    UnsupportedVersion { found: u64, supported: u32 },
    /// JSON válido pero con estructura o valores incorrectos.
    InvalidDocument(String),
}

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IoError::Io(m) => write!(f, "error de entrada/salida: {m}"),
            IoError::InvalidJson(m) => write!(f, "el archivo no es JSON válido: {m}"),
            IoError::MissingVersion => {
                write!(
                    f,
                    "el archivo no indica \"schema_version\" (¿es un documento de Trazo?)"
                )
            }
            IoError::InvalidVersion(v) => {
                write!(f, "\"schema_version\" no es un entero válido (se leyó {v})")
            }
            IoError::UnsupportedVersion { found, supported } => write!(
                f,
                "el archivo usa schema_version {found}, pero esta versión de Trazo solo admite hasta {supported}; actualiza la aplicación"
            ),
            IoError::InvalidDocument(m) => write!(f, "documento inválido: {m}"),
        }
    }
}

impl std::error::Error for IoError {}

/// Serializa el documento como JSON legible.
pub fn to_json(doc: &Document) -> String {
    let file = FileFormat {
        schema_version: SCHEMA_VERSION,
        app: APP_NAME.to_string(),
        document: doc.clone(),
    };
    // La serialización de estos tipos no puede fallar (sin mapas con claves no
    // texto); los f32 no finitos se escribirían como null y se rechazan al cargar.
    serde_json::to_string_pretty(&file).expect("serialización de Document")
}

/// Parsea, comprueba la versión, valida y repara `next_id`.
pub fn from_json(s: &str) -> Result<Document, IoError> {
    let value: serde_json::Value =
        serde_json::from_str(s).map_err(|e| IoError::InvalidJson(e.to_string()))?;
    let version = match value.get("schema_version") {
        None | Some(serde_json::Value::Null) => return Err(IoError::MissingVersion),
        Some(v) => v
            .as_u64()
            .ok_or_else(|| IoError::InvalidVersion(v.to_string()))?,
    };
    if version > SCHEMA_VERSION as u64 {
        return Err(IoError::UnsupportedVersion {
            found: version,
            supported: SCHEMA_VERSION,
        });
    }
    if version == 0 {
        return Err(IoError::InvalidDocument(
            "schema_version 0 no existe".into(),
        ));
    }
    let file: FileFormat =
        serde_json::from_value(value).map_err(|e| IoError::InvalidDocument(e.to_string()))?;
    let mut doc = migrate(file.document, version as u32);
    validate_and_repair(&mut doc)?;
    Ok(doc)
}

/// Lleva un documento de la versión `from` del esquema a la actual. Cada paso
/// convierte de `n` a `n + 1`.
fn migrate(mut doc: Document, from: u32) -> Document {
    // 1 -> 2: se añadieron los grupos (`Shape.group`). Un archivo v1 no los tiene:
    // se descarta cualquier `group` que traiga por error.
    if from < 2 {
        for s in &mut doc.shapes {
            s.group = None;
        }
    }
    // 2 -> 3: se añadieron las guías (`Document.guides`). Un archivo v2 no las
    // tiene: `#[serde(default)]` las deja vacías y se descarta cualquiera que traiga.
    if from < 3 {
        doc.guides.clear();
    }
    // 3 -> 4: se añadieron `cap`, `join` y `dash` al estilo. Un archivo v3 no los
    // tiene: `#[serde(default)]` los deja en extremo plano, inglete y continuo, que
    // es como se dibujaba; no hay nada que convertir.
    doc
}

/// Comprueba invariantes del documento y repara `next_id` para que sea mayor que
/// todos los ids (de formas y de grupos); normaliza rectángulos invertidos y
/// disuelve los grupos de una sola forma. Errores: ids duplicados o 0, id de grupo
/// 0 o mayor que `MAX_ID` (las guías no finitas se descartan),
/// grosor de trazo o patrón de discontinuo no finitos o negativos, coordenadas no finitas, tamaño de mesa
/// no positivo. Un patrón de discontinuo con valores minúsculos se acota
/// (`model::normalize_dash`).
pub fn validate_and_repair(doc: &mut Document) -> Result<(), IoError> {
    let bad = |m: String| Err(IoError::InvalidDocument(m));
    if !(doc.width.is_finite() && doc.width > 0.0 && doc.height.is_finite() && doc.height > 0.0) {
        return bad(format!(
            "tamaño de la mesa de trabajo inválido: {} x {}",
            doc.width, doc.height
        ));
    }
    let mut seen = HashSet::new();
    let mut max_id = 0u64;
    for s in &doc.shapes {
        if s.id == 0 {
            return bad(format!("la forma {:?} tiene id 0 (reservado)", s.name));
        }
        if s.id > MAX_ID {
            return bad(format!(
                "id de forma demasiado grande: {} (máximo {MAX_ID})",
                s.id
            ));
        }
        if !seen.insert(s.id) {
            return bad(format!("id de forma duplicado: {}", s.id));
        }
        max_id = max_id.max(s.id);
        if let Some(g) = s.group {
            if g == 0 || g > MAX_ID {
                return bad(format!(
                    "id de grupo inválido ({g}) en la forma {} (debe estar entre 1 y {MAX_ID})",
                    s.id
                ));
            }
            max_id = max_id.max(g);
        }
        let w = s.style.stroke_width;
        if !w.is_finite() || w < 0.0 {
            return bad(format!(
                "grosor de trazo inválido ({w}) en la forma {}",
                s.id
            ));
        }
        if s.style.dash.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return bad(format!(
                "patrón de discontinuo inválido ({:?}) en la forma {}",
                s.style.dash, s.id
            ));
        }
        if !s.kind.all_points().iter().all(|p| p.is_finite()) {
            return bad(format!("coordenadas no finitas en la forma {}", s.id));
        }
    }
    // Repara rectángulos invertidos (p. ej. escritos a mano).
    for s in &mut doc.shapes {
        // Acota el patrón de discontinuo (valores minúsculos) para que PNG y SVG
        // coincidan y no haya millones de rayas.
        s.style.dash = crate::model::normalize_dash(s.style.dash);
        if let ShapeKind::Rect { rect } | ShapeKind::Ellipse { rect } = &mut s.kind {
            *rect = rect.normalized();
        }
    }
    // Las guías no finitas se descartan sin error (no son datos de dibujo).
    doc.guides.retain(|g| g.pos.is_finite());
    crate::ops::normalize_groups(doc);
    if doc.next_id > MAX_ID + 1 {
        return bad(format!(
            "next_id demasiado grande: {} (máximo {})",
            doc.next_id,
            MAX_ID + 1
        ));
    }
    if doc.next_id <= max_id {
        doc.next_id = max_id.saturating_add(1);
    }
    doc.next_id = doc.next_id.max(1);
    Ok(())
}

pub fn save(path: impl AsRef<Path>, doc: &Document) -> Result<(), IoError> {
    std::fs::write(path.as_ref(), to_json(doc)).map_err(|e| {
        IoError::Io(format!(
            "no se pudo escribir {}: {e}",
            path.as_ref().display()
        ))
    })
}

pub fn load(path: impl AsRef<Path>) -> Result<Document, IoError> {
    let text = std::fs::read_to_string(path.as_ref())
        .map_err(|e| IoError::Io(format!("no se pudo leer {}: {e}", path.as_ref().display())))?;
    from_json(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{Rect, Vec2};
    use crate::model::{Color, PathNode, Style};

    fn sample() -> Document {
        let mut d = Document::new();
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(1.0, 2.0, 3.0, 4.0),
            },
            Style::default(),
        );
        d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(10.0, 10.0, 30.0, 20.0),
            },
            Style {
                fill: Some(Color::rgba(255, 0, 0, 128)),
                stroke: None,
                stroke_width: 0.0,
                ..Style::default()
            },
        );
        d.add(
            ShapeKind::Line {
                a: Vec2::new(0.0, 0.0),
                b: Vec2::new(5.5, 6.25),
            },
            Style::default(),
        );
        let id = d.add(
            ShapeKind::Path {
                nodes: vec![
                    PathNode {
                        p: Vec2::new(0.0, 0.0),
                        c_in: None,
                        c_out: Some(Vec2::new(1.0, 2.0)),
                    },
                    PathNode {
                        p: Vec2::new(3.0, 0.0),
                        c_in: Some(Vec2::new(2.0, 2.0)),
                        c_out: None,
                    },
                ],
                closed: true,
            },
            Style::default(),
        );
        d.get_mut(id).unwrap().locked = true;
        d.get_mut(1).unwrap().visible = false;
        d.get_mut(1).unwrap().name = "Con \"comillas\" y ñ".into();
        d
    }

    #[test]
    fn roundtrip() {
        let d = sample();
        let json = to_json(&d);
        assert!(json.contains("\"schema_version\": 4"));
        assert!(json.contains("\"app\": \"trazo\""));
        assert_eq!(from_json(&json).unwrap(), d);
    }

    #[test]
    fn save_load_file() {
        let dir = std::env::temp_dir().join(format!("trazo-io-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("doc.trazo.json");
        let d = sample();
        save(&path, &d).unwrap();
        assert_eq!(load(&path).unwrap(), d);
        assert!(matches!(
            load(dir.join("no-existe.json")),
            Err(IoError::Io(_))
        ));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rejects_invalid_json() {
        let e = from_json("{ esto no es json").unwrap_err();
        assert!(matches!(e, IoError::InvalidJson(_)));
        assert!(e.to_string().contains("JSON"));
    }

    #[test]
    fn rejects_missing_or_newer_version() {
        let json = to_json(&sample());
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v.as_object_mut().unwrap().remove("schema_version");
        assert_eq!(from_json(&v.to_string()), Err(IoError::MissingVersion));

        v["schema_version"] = serde_json::json!("1");
        let e = from_json(&v.to_string()).unwrap_err();
        assert!(matches!(e, IoError::InvalidVersion(_)));
        assert!(e.to_string().contains("no es un entero válido"));

        v["schema_version"] = serde_json::json!(SCHEMA_VERSION + 1);
        let e = from_json(&v.to_string()).unwrap_err();
        assert_eq!(
            e,
            IoError::UnsupportedVersion {
                found: 5,
                supported: 4
            }
        );
        assert!(e.to_string().contains("schema_version 5"));
    }

    #[test]
    fn validation_and_next_id_repair() {
        let mut d = sample();
        d.next_id = 1; // corrupto
        let doc = from_json(&to_json(&d)).unwrap();
        assert_eq!(doc.next_id, 5);

        let mut huge = sample();
        huge.shapes[0].id = u64::MAX;
        assert!(matches!(
            from_json(&to_json(&huge)),
            Err(IoError::InvalidDocument(_))
        ));
        let mut huge_next = sample();
        huge_next.next_id = u64::MAX;
        assert!(matches!(
            from_json(&to_json(&huge_next)),
            Err(IoError::InvalidDocument(_))
        ));

        let mut dup = sample();
        dup.shapes[1].id = dup.shapes[0].id;
        assert!(
            matches!(from_json(&to_json(&dup)), Err(IoError::InvalidDocument(m)) if m.contains("duplicado"))
        );

        let mut neg = sample();
        neg.shapes[0].style.stroke_width = -1.0;
        assert!(matches!(
            from_json(&to_json(&neg)),
            Err(IoError::InvalidDocument(_))
        ));

        // NaN se serializa como null y no se puede leer como f32.
        let mut nan = sample();
        nan.shapes[0].style.stroke_width = f32::NAN;
        assert!(matches!(
            from_json(&to_json(&nan)),
            Err(IoError::InvalidDocument(_))
        ));

        // Números enormes desbordan f32 a infinito: se rechazan.
        let json =
            to_json(&sample()).replacen("\"stroke_width\": 2.0", "\"stroke_width\": 1e300", 1);
        assert!(matches!(from_json(&json), Err(IoError::InvalidDocument(_))));
    }

    #[test]
    fn unknown_shape_type_rejected() {
        let json = to_json(&sample()).replacen("\"type\": \"Line\"", "\"type\": \"Estrella\"", 1);
        assert!(matches!(from_json(&json), Err(IoError::InvalidDocument(_))));
    }
}
