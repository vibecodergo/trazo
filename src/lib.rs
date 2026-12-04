//! Trazo: editor vectorial. Toda la lógica testeable vive en esta biblioteca;
//! la interfaz (egui) se apoya en ella.

pub mod geom;
pub mod model;
pub mod view;

pub use geom::{Rect, Vec2};
pub use model::{Color, Document, PathNode, Shape, ShapeKind, Style};
pub use view::Camera;
