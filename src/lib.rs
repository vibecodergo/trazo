//! Trazo: editor vectorial. Toda la lógica testeable vive en esta biblioteca;
//! la interfaz (egui) se apoya en ella.

pub mod geom;
pub mod hit;
pub mod model;
pub mod ops;
pub mod view;

pub use geom::{Rect, Vec2};
pub use model::{Color, Document, PathNode, Shape, ShapeKind, Style};
pub use view::Camera;
pub use hit::Handle;
