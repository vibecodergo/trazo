//! Trazo: editor vectorial. Toda la lógica testeable vive en esta biblioteca;
//! la interfaz (egui) se apoya en ella.

pub mod export_png;
pub mod export_svg;
pub mod geom;
pub mod history;
pub mod hit;
pub mod io;
pub mod model;
pub mod ops;
pub mod render;
pub mod view;

pub mod app;

pub use geom::{Rect, Vec2};
pub use history::History;
pub use hit::Handle;
pub use model::{Cap, Color, Document, Guide, GuideAxis, Join, PathNode, Shape, ShapeKind, Style};
pub use view::Camera;
