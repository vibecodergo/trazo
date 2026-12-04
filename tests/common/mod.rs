//! Utilidades compartidas por las pruebas de integración (sin crates externos).
#![allow(dead_code)]

use trazo::{Color, Document, PathNode, Rect, ShapeKind, Style, Vec2};

/// Generador pseudoaleatorio xorshift64* determinista.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniforme en [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }
    pub fn vec(&mut self, lo: f32, hi: f32) -> Vec2 {
        Vec2::new(self.range(lo, hi), self.range(lo, hi))
    }
    pub fn bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}

pub fn approx(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

pub fn close(a: Vec2, b: Vec2, eps: f32) -> bool {
    (a - b).length() <= eps
}

pub fn rect_close(a: Rect, b: Rect, eps: f32) -> bool {
    close(a.min, b.min, eps) && close(a.max, b.max, eps)
}

pub fn fill_only(c: Color) -> Style {
    Style {
        fill: Some(c),
        stroke: None,
        stroke_width: 0.0, ..Style::default()
    }
}

pub fn stroke_only(c: Color, w: f32) -> Style {
    Style {
        fill: None,
        stroke: Some(c),
        stroke_width: w, ..Style::default()
    }
}

pub fn corners(pts: &[(f32, f32)]) -> Vec<PathNode> {
    pts.iter()
        .map(|&(x, y)| PathNode::corner(Vec2::new(x, y)))
        .collect()
}

pub fn ids(doc: &Document) -> Vec<u64> {
    doc.shapes.iter().map(|s| s.id).collect()
}

/// Documento con los cuatro tipos de forma, colores con alfa, oculta y bloqueada.
pub fn sample_doc() -> Document {
    let mut d = Document::new();
    d.width = 320.0;
    d.height = 240.0;
    d.background = Color::rgba(250, 250, 240, 200);
    d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(10.0, 20.0, 30.5, 40.25),
        },
        Style {
            fill: Some(Color::rgba(255, 0, 0, 128)),
            stroke: Some(Color::rgba(0, 0, 0, 1)),
            stroke_width: 1.5, ..Style::default()
        },
    );
    d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(100.0, 100.0, 60.0, 30.0),
        },
        fill_only(Color::rgba(0, 128, 255, 0)),
    );
    d.add(
        ShapeKind::Line {
            a: Vec2::new(-5.0, 0.125),
            b: Vec2::new(300.0, 200.0),
        },
        stroke_only(Color::rgb(1, 2, 3), 3.0),
    );
    let p = d.add(
        ShapeKind::Path {
            nodes: vec![
                PathNode {
                    p: Vec2::new(0.0, 0.0),
                    c_in: Some(Vec2::new(-10.0, 5.0)),
                    c_out: Some(Vec2::new(10.0, -5.0)),
                },
                PathNode::corner(Vec2::new(50.0, 0.0)),
                PathNode {
                    p: Vec2::new(25.0, 40.0),
                    c_in: None,
                    c_out: Some(Vec2::new(0.1, 0.2)),
                },
            ],
            closed: true,
        },
        Style::default(),
    );
    d.get_mut(p).unwrap().locked = true;
    d.get_mut(2).unwrap().visible = false;
    d.get_mut(1).unwrap().name = "Nombre <raro> & \"comillas\" 'ñ' \u{1F600}".into();
    d
}

/// Comprobación simple de XML bien formado: etiquetas balanceadas, comillas de
/// atributos cerradas, sin '<' ni '&' sueltos dentro de atributos o texto.
pub fn check_well_formed(xml: &str) -> Result<(), String> {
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

