//! Exportación PNG: `render::render_artboard` + codificación PNG de tiny-skia.

use crate::model::Document;
use crate::render::{MAX_DIM, artboard_size_px, render_artboard};
use std::path::Path;

/// Comprueba que la escala es válida y que la imagen no excede `MAX_DIM` por lado.
fn check(doc: &Document, scale: f32) -> Result<(), String> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(format!("escala de exportación inválida: {scale}"));
    }
    let (w, h) = (doc.width * scale, doc.height * scale);
    if !(w.is_finite() && h.is_finite()) || w.ceil() > MAX_DIM as f32 || h.ceil() > MAX_DIM as f32 {
        return Err(format!(
            "imagen demasiado grande ({} x {} px); el máximo es {MAX_DIM} px por lado",
            w.ceil(),
            h.ceil()
        ));
    }
    Ok(())
}

/// PNG (RGBA, no premultiplicado) de la mesa de trabajo a `scale` px por unidad.
pub fn png_bytes(doc: &Document, scale: f32) -> Result<Vec<u8>, String> {
    check(doc, scale)?;
    let pm = render_artboard(doc, scale);
    debug_assert_eq!((pm.width(), pm.height()), artboard_size_px(doc, scale));
    pm.encode_png()
        .map_err(|e| format!("no se pudo codificar el PNG: {e}"))
}

pub fn export_png(doc: &Document, path: impl AsRef<Path>, scale: f32) -> Result<(), String> {
    let bytes = png_bytes(doc, scale)?;
    std::fs::write(path.as_ref(), bytes)
        .map_err(|e| format!("no se pudo escribir {}: {e}", path.as_ref().display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::model::{Color, ShapeKind, Style};
    use tiny_skia::Pixmap;

    fn doc() -> Document {
        let mut d = Document::new();
        d.width = 40.0;
        d.height = 30.0;
        d.background = Color::rgb(0, 255, 0);
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 20.0, 30.0),
            },
            Style {
                fill: Some(Color::rgb(255, 0, 0)),
                stroke: None,
                stroke_width: 0.0,
                ..Style::default()
            },
        );
        d
    }

    fn px(pm: &Pixmap, x: u32, y: u32) -> (u8, u8, u8, u8) {
        let c = pm.pixel(x, y).unwrap().demultiply();
        (c.red(), c.green(), c.blue(), c.alpha())
    }

    #[test]
    fn png_decodes_with_expected_pixels() {
        let bytes = png_bytes(&doc(), 2.0).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let pm = Pixmap::decode_png(&bytes).unwrap();
        assert_eq!((pm.width(), pm.height()), (80, 60));
        assert_eq!(px(&pm, 10, 10), (255, 0, 0, 255));
        assert_eq!(px(&pm, 70, 50), (0, 255, 0, 255));
    }

    #[test]
    fn export_to_file() {
        let path = std::env::temp_dir().join(format!("trazo-png-test-{}.png", std::process::id()));
        export_png(&doc(), &path, 1.0).unwrap();
        let pm = Pixmap::load_png(&path).unwrap();
        assert_eq!((pm.width(), pm.height()), (40, 30));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn invalid_scale_or_size() {
        assert!(png_bytes(&doc(), 0.0).is_err());
        assert!(png_bytes(&doc(), f32::NAN).is_err());
        assert!(
            png_bytes(&doc(), 10_000.0)
                .unwrap_err()
                .contains("demasiado grande")
        );
    }
}
