//! Modelo del documento: colores, estilos, formas y el documento en sí.

use crate::geom::{Rect, Vec2, cubic_bbox, ellipse_cubics};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Color RGBA de 8 bits por canal (no premultiplicado).
/// Se serializa en JSON como cadena hexadecimal `"#rrggbb"` o `"#rrggbbaa"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    /// `"#rrggbb"` si es opaco, `"#rrggbbaa"` en otro caso (minúsculas).
    pub fn to_hex(&self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Acepta `"#rrggbb"` o `"#rrggbbaa"` (también sin `#`, mayúsculas o minúsculas).
    pub fn from_hex(s: &str) -> Option<Color> {
        let s = s.trim();
        let h = s.strip_prefix('#').unwrap_or(s);
        if !(h.len() == 6 || h.len() == 8) || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        let a = if h.len() == 8 { byte(6)? } else { 255 };
        Some(Color::rgba(byte(0)?, byte(2)?, byte(4)?, a))
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Color::from_hex(&s).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "color inválido: {s:?} (se espera \"#rrggbb\" o \"#rrggbbaa\")"
            ))
        })
    }
}

/// Extremo del trazo (en líneas y rutas abiertas; también en cada raya de un
/// discontinuo).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cap {
    /// Sin extensión.
    #[default]
    Butt,
    Round,
    Square,
}

/// Unión de los segmentos del trazo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Join {
    /// Punta de inglete hasta el límite 4; después, bisel.
    #[default]
    Miter,
    Round,
    Bevel,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Estilo de una forma. `stroke_width` y `dash` están en unidades de mundo.
/// Los campos de trazo añadidos en el esquema 4 (`cap`, `join`, `dash`) valen por
/// defecto lo que Trazo hacía antes (extremo plano, unión de inglete, continuo).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub fill: Option<Color>,
    pub stroke: Option<Color>,
    pub stroke_width: f32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub cap: Cap,
    #[serde(default, skip_serializing_if = "is_default")]
    pub join: Join,
    /// Discontinuo: `[raya, hueco]` en unidades de mundo. `[0, 0]` (o cualquier par
    /// sin longitud total positiva) es trazo continuo.
    #[serde(default, skip_serializing_if = "is_default")]
    pub dash: [f32; 2],
}

/// Valor mínimo (unidades de mundo) de un segmento no nulo del patrón de
/// discontinuo. Es lo que el SVG puede escribir con 3 decimales (`fmt_num`), de modo
/// que PNG y SVG ven el mismo patrón.
pub const DASH_MIN: f32 = 0.01;

/// Número máximo de rayas por forma. Por encima el trazo se dibuja continuo (en PNG y
/// en SVG): un patrón microscópico sobre una forma larga generaba cientos de miles de
/// rayas y bloqueaba la aplicación (D24, medición).
pub const MAX_DASHES: f32 = 10_000.0;

/// Acota un patrón `[raya, hueco]` finito y no negativo: un hueco menor que
/// `DASH_MIN` no se ve, así que el trazo es continuo (`[0, 0]`); una raya positiva
/// menor que `DASH_MIN` sube a `DASH_MIN`; una raya 0 se conserva (puntos con extremo
/// redondo).
pub fn normalize_dash(dash: [f32; 2]) -> [f32; 2] {
    let [on, off] = dash;
    if off < DASH_MIN {
        [0.0, 0.0]
    } else if on > 0.0 && on < DASH_MIN {
        [DASH_MIN, off]
    } else {
        dash
    }
}

impl Style {
    /// Patrón de discontinuo efectivo (ya acotado, ver `normalize_dash`): `None` si el
    /// trazo es continuo o el patrón no es válido (negativo o no finito).
    pub fn dash_pattern(&self) -> Option<[f32; 2]> {
        let [on, off] = self.dash;
        if !(on.is_finite() && off.is_finite() && on >= 0.0 && off >= 0.0) {
            return None;
        }
        let [on, off] = normalize_dash([on, off]);
        (on + off > 0.0).then_some([on, off])
    }
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fill: Some(Color::rgb(0x4a, 0x90, 0xd9)),
            stroke: Some(Color::rgb(0x1f, 0x2d, 0x3d)),
            stroke_width: 2.0,
            cap: Cap::Butt,
            join: Join::Miter,
            dash: [0.0, 0.0],
        }
    }
}

/// Nodo de una ruta Bézier. El segmento i→i+1 es una cúbica con controles
/// `c_out` del nodo i y `c_in` del nodo i+1; si falta un control se usa el propio
/// punto (si faltan ambos, el segmento es recto).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PathNode {
    pub p: Vec2,
    #[serde(default)]
    pub c_in: Option<Vec2>,
    #[serde(default)]
    pub c_out: Option<Vec2>,
}

impl PathNode {
    pub fn corner(p: Vec2) -> Self {
        PathNode {
            p,
            c_in: None,
            c_out: None,
        }
    }

    /// Aplica `f` al punto y a los controles presentes.
    pub fn map(&mut self, f: &impl Fn(Vec2) -> Vec2) {
        self.p = f(self.p);
        self.c_in = self.c_in.map(f);
        self.c_out = self.c_out.map(f);
    }
}

/// Segmentos cúbicos `[p0, c1, c2, p3]` de una ruta (incluye el de cierre si
/// `closed` y hay al menos 2 nodos).
pub fn path_segments(nodes: &[PathNode], closed: bool) -> Vec<[Vec2; 4]> {
    let n = nodes.len();
    if n < 2 {
        return Vec::new();
    }
    let count = if closed { n } else { n - 1 };
    (0..count)
        .map(|i| {
            let a = &nodes[i];
            let b = &nodes[(i + 1) % n];
            [a.p, a.c_out.unwrap_or(a.p), b.c_in.unwrap_or(b.p), b.p]
        })
        .collect()
}

/// Geometría de una forma, en coordenadas de mundo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ShapeKind {
    Rect { rect: Rect },
    Ellipse { rect: Rect },
    Line { a: Vec2, b: Vec2 },
    Path { nodes: Vec<PathNode>, closed: bool },
}

impl ShapeKind {
    /// Nombre base en español usado para nombrar formas nuevas.
    pub fn base_name(&self) -> &'static str {
        match self {
            ShapeKind::Rect { .. } => "Rectángulo",
            ShapeKind::Ellipse { .. } => "Elipse",
            ShapeKind::Line { .. } => "Línea",
            ShapeKind::Path { .. } => "Ruta",
        }
    }

    /// Aplica una transformación de puntos a toda la geometría. Los rectángulos
    /// (de `Rect` y `Ellipse`) se normalizan después para que `min <= max`.
    pub fn map_points(&mut self, f: impl Fn(Vec2) -> Vec2) {
        match self {
            ShapeKind::Rect { rect } | ShapeKind::Ellipse { rect } => {
                *rect = Rect::from_points(f(rect.min), f(rect.max));
            }
            ShapeKind::Line { a, b } => {
                *a = f(*a);
                *b = f(*b);
            }
            ShapeKind::Path { nodes, .. } => {
                for n in nodes.iter_mut() {
                    n.map(&f);
                }
            }
        }
    }

    /// Visita todas las coordenadas almacenadas (puntos y controles).
    pub fn all_points(&self) -> Vec<Vec2> {
        match self {
            ShapeKind::Rect { rect } | ShapeKind::Ellipse { rect } => vec![rect.min, rect.max],
            ShapeKind::Line { a, b } => vec![*a, *b],
            ShapeKind::Path { nodes, .. } => nodes
                .iter()
                .flat_map(|n| std::iter::once(n.p).chain(n.c_in).chain(n.c_out))
                .collect(),
        }
    }

    /// Bbox geométrico (sin grosor de trazo). Para rutas es exacto sobre las
    /// cúbicas; una ruta vacía devuelve un rectángulo degenerado en el origen.
    pub fn bounds(&self) -> Rect {
        match self {
            ShapeKind::Rect { rect } | ShapeKind::Ellipse { rect } => rect.normalized(),
            ShapeKind::Line { a, b } => Rect::from_points(*a, *b),
            ShapeKind::Path { nodes, closed } => {
                let Some(first) = nodes.first() else {
                    return Rect::default();
                };
                let mut r = Rect::from_point(first.p);
                for s in path_segments(nodes, *closed) {
                    r = r.union(&cubic_bbox(s[0], s[1], s[2], s[3]));
                }
                r
            }
        }
    }

    /// Segmentos cúbicos del contorno de la forma (para rect/elipse/línea se
    /// generan; útil para render, hit-testing y exportación).
    pub fn outline_cubics(&self) -> (Vec<[Vec2; 4]>, bool) {
        match self {
            ShapeKind::Rect { rect } => {
                let c = rect.normalized().corners();
                let segs = (0..4)
                    .map(|i| {
                        let a = c[i];
                        let b = c[(i + 1) % 4];
                        [a, a, b, b]
                    })
                    .collect();
                (segs, true)
            }
            ShapeKind::Ellipse { rect } => (ellipse_cubics(&rect.normalized()).to_vec(), true),
            ShapeKind::Line { a, b } => (vec![[*a, *a, *b, *b]], false),
            ShapeKind::Path { nodes, closed } => (path_segments(nodes, *closed), *closed),
        }
    }
}

fn default_true() -> bool {
    true
}

/// Una forma del documento.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    pub kind: ShapeKind,
    pub style: Style,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    /// Grupo al que pertenece (modelo plano, un nivel): las formas con el mismo
    /// valor forman un grupo. El id sale de `Document::alloc_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u64>,
}

impl Shape {
    /// Patrón de discontinuo con el que se dibuja y exporta la forma: el del estilo
    /// (acotado) salvo que produjera más de `MAX_DASHES` rayas, caso en que el trazo es
    /// continuo. La longitud se estima por exceso con el polígono de control.
    pub fn dash_pattern(&self) -> Option<[f32; 2]> {
        let [on, off] = self.style.dash_pattern()?;
        let (segs, _) = self.kind.outline_cubics();
        let len: f32 = segs
            .iter()
            .map(|c| c[0].distance(c[1]) + c[1].distance(c[2]) + c[2].distance(c[3]))
            .sum();
        (len / (on + off) <= MAX_DASHES).then_some([on, off])
    }

    /// Bbox geométrico, sin tener en cuenta el grosor del trazo.
    pub fn bounds(&self) -> Rect {
        self.kind.bounds()
    }

    /// Bbox ampliado con la mitad del grosor del trazo (si hay trazo). No tiene en
    /// cuenta las puntas de inglete, que pueden sobresalir algo más.
    pub fn bounds_with_stroke(&self) -> Rect {
        let b = self.bounds();
        match self.style.stroke {
            Some(_) if self.style.stroke_width > 0.0 => b.expand(self.style.stroke_width * 0.5),
            _ => b,
        }
    }
}

/// Eje de una guía: `Horizontal` es una línea horizontal (y = `pos`, se crea desde
/// la regla de arriba) y `Vertical` una línea vertical (x = `pos`, desde la regla de
/// la izquierda).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GuideAxis {
    Horizontal,
    Vertical,
}

/// Guía de alineación: línea infinita, solo se ve en pantalla (no se exporta).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub axis: GuideAxis,
    /// Coordenada de mundo: y si es horizontal, x si es vertical.
    pub pos: f32,
}

/// Documento: lista de formas ordenada de fondo (índice 0) a frente (último).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub shapes: Vec<Shape>,
    pub next_id: u64,
    /// Tamaño de la mesa de trabajo (área exportada), en unidades de mundo.
    pub width: f32,
    pub height: f32,
    pub background: Color,
    /// Guías de alineación (esquema 3); no se exportan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<Guide>,
}

impl Default for Document {
    fn default() -> Self {
        Document {
            shapes: Vec::new(),
            next_id: 1,
            width: 800.0,
            height: 600.0,
            background: Color::WHITE,
            guides: Vec::new(),
        }
    }
}

impl Document {
    pub fn new() -> Self {
        Self::default()
    }

    /// Añade una forma encima de todas y devuelve su id. Nombre automático
    /// "<Tipo> <id>", p. ej. "Rectángulo 1", "Elipse 2".
    pub fn add(&mut self, kind: ShapeKind, style: Style) -> u64 {
        let id = self.alloc_id();
        let name = format!("{} {}", kind.base_name(), id);
        self.shapes.push(Shape {
            id,
            name,
            kind,
            style,
            visible: true,
            locked: false,
            group: None,
        });
        id
    }

    /// Reserva un id nuevo. No desborda: si `next_id` llegara a `u64::MAX` se
    /// satura (los documentos cargados se limitan a `io::MAX_ID`).
    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id.saturating_add(1);
        id
    }

    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.shapes.iter().position(|s| s.id == id)
    }

    pub fn get(&self, id: u64) -> Option<&Shape> {
        self.shapes.iter().find(|s| s.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Shape> {
        self.shapes.iter_mut().find(|s| s.id == id)
    }

    /// Rectángulo de la mesa de trabajo: (0,0)–(width,height).
    pub fn artboard(&self) -> Rect {
        Rect::from_xywh(0.0, 0.0, self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_hex_roundtrip() {
        let c = Color::rgb(0x12, 0xab, 0xff);
        assert_eq!(c.to_hex(), "#12abff");
        assert_eq!(Color::from_hex("#12ABFF"), Some(c));
        let t = Color::rgba(1, 2, 3, 4);
        assert_eq!(t.to_hex(), "#01020304");
        assert_eq!(Color::from_hex(&t.to_hex()), Some(t));
        assert_eq!(Color::from_hex("#12345"), None);
        assert_eq!(Color::from_hex("#zz0000"), None);
        assert_eq!(Color::from_hex("#ññ00"), None);
    }

    #[test]
    fn color_serde_as_string() {
        let json = serde_json::to_string(&Color::rgba(255, 0, 0, 128)).unwrap();
        assert_eq!(json, "\"#ff000080\"");
        let c: Color = serde_json::from_str("\"#00ff00\"").unwrap();
        assert_eq!(c, Color::rgb(0, 255, 0));
        assert!(serde_json::from_str::<Color>("\"rojo\"").is_err());
    }

    #[test]
    fn add_names_and_ids() {
        let mut d = Document::new();
        let s = Style::default();
        let a = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
            },
            s,
        );
        let b = d.add(
            ShapeKind::Ellipse {
                rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
            },
            s,
        );
        let c = d.add(
            ShapeKind::Line {
                a: Vec2::ZERO,
                b: Vec2::new(1.0, 1.0),
            },
            s,
        );
        let e = d.add(
            ShapeKind::Path {
                nodes: vec![],
                closed: false,
            },
            s,
        );
        assert_eq!((a, b, c, e), (1, 2, 3, 4));
        assert_eq!(d.get(a).unwrap().name, "Rectángulo 1");
        assert_eq!(d.get(b).unwrap().name, "Elipse 2");
        assert_eq!(d.get(c).unwrap().name, "Línea 3");
        assert_eq!(d.get(e).unwrap().name, "Ruta 4");
        assert_eq!(d.index_of(c), Some(2));
        assert_eq!(d.next_id, 5);
        assert!(d.get(99).is_none());
        assert_eq!((d.width, d.height), (800.0, 600.0));
    }

    #[test]
    fn bounds_per_kind() {
        let st = Style {
            fill: None,
            stroke: Some(Color::BLACK),
            stroke_width: 4.0,
            ..Style::default()
        };
        let mut d = Document::new();
        let l = d.add(
            ShapeKind::Line {
                a: Vec2::new(10.0, 50.0),
                b: Vec2::new(0.0, 0.0),
            },
            st,
        );
        let sh = d.get(l).unwrap();
        assert_eq!(sh.bounds(), Rect::from_xywh(0.0, 0.0, 10.0, 50.0));
        assert_eq!(
            sh.bounds_with_stroke(),
            Rect::from_xywh(-2.0, -2.0, 14.0, 54.0)
        );

        // Ruta curva: bbox exacto, no el polígono de control.
        let nodes = vec![
            PathNode {
                p: Vec2::new(0.0, 0.0),
                c_in: None,
                c_out: Some(Vec2::new(0.0, 100.0)),
            },
            PathNode {
                p: Vec2::new(100.0, 0.0),
                c_in: Some(Vec2::new(100.0, 100.0)),
                c_out: None,
            },
        ];
        let p = d.add(
            ShapeKind::Path {
                nodes,
                closed: false,
            },
            st,
        );
        let b = d.get(p).unwrap().bounds();
        assert!((b.max.y - 75.0).abs() < 1e-3);
        assert_eq!(b.min, Vec2::ZERO);

        // Sin trazo, bounds_with_stroke == bounds.
        let r = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(1.0, 2.0, 3.0, 4.0),
            },
            Style {
                fill: Some(Color::BLACK),
                stroke: None,
                stroke_width: 10.0,
                ..Style::default()
            },
        );
        let sh = d.get(r).unwrap();
        assert_eq!(sh.bounds(), sh.bounds_with_stroke());
    }

    #[test]
    fn path_segments_closed() {
        let nodes: Vec<PathNode> = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)]
            .iter()
            .map(|&(x, y)| PathNode::corner(Vec2::new(x, y)))
            .collect();
        assert_eq!(path_segments(&nodes, false).len(), 2);
        let segs = path_segments(&nodes, true);
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[2][3], Vec2::ZERO);
        // Segmento recto: controles == extremos.
        assert_eq!(segs[0][1], segs[0][0]);
        assert_eq!(segs[0][2], segs[0][3]);
    }

    #[test]
    fn map_points_normalizes_rect() {
        let mut k = ShapeKind::Rect {
            rect: Rect::from_xywh(0.0, 0.0, 10.0, 5.0),
        };
        k.map_points(|p| Vec2::new(-p.x, p.y));
        assert_eq!(k.bounds(), Rect::from_xywh(-10.0, 0.0, 10.0, 5.0));
        if let ShapeKind::Rect { rect } = k {
            assert!(rect.min.x <= rect.max.x);
        }
    }
}
