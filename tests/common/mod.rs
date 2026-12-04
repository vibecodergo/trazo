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
        stroke_width: 0.0,
    }
}

pub fn stroke_only(c: Color, w: f32) -> Style {
    Style {
        fill: None,
        stroke: Some(c),
        stroke_width: w,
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
            stroke_width: 1.5,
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
