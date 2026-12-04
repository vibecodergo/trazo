//! Cámara del lienzo: transformación mundo <-> pantalla, paneo y zoom anclado.
//!
//! `pantalla = offset + mundo * zoom`.

use crate::geom::{Rect, Vec2};

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Posición en pantalla del origen del mundo.
    pub offset: Vec2,
    /// Píxeles de pantalla por unidad de mundo.
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Camera {
            offset: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Camera {
    pub fn new(offset: Vec2, zoom: f32) -> Self {
        Camera {
            offset,
            zoom: clamp_zoom(zoom),
        }
    }

    pub fn world_to_screen(&self, w: Vec2) -> Vec2 {
        self.offset + w * self.zoom
    }

    pub fn screen_to_world(&self, s: Vec2) -> Vec2 {
        (s - self.offset) * (1.0 / self.zoom)
    }

    pub fn world_rect_to_screen(&self, r: &Rect) -> Rect {
        Rect::from_points(self.world_to_screen(r.min), self.world_to_screen(r.max))
    }

    pub fn screen_rect_to_world(&self, r: &Rect) -> Rect {
        Rect::from_points(self.screen_to_world(r.min), self.screen_to_world(r.max))
    }

    /// Convierte una distancia en píxeles de pantalla a unidades de mundo.
    pub fn screen_len_to_world(&self, len: f32) -> f32 {
        len / self.zoom
    }

    /// Desplaza la vista `delta` píxeles de pantalla.
    pub fn pan(&mut self, delta_screen: Vec2) {
        self.offset += delta_screen;
    }

    /// Multiplica el zoom por `factor` manteniendo fijo el punto del mundo que hay
    /// bajo `screen_point`. El zoom resultante se acota a [MIN_ZOOM, MAX_ZOOM].
    pub fn zoom_at(&mut self, screen_point: Vec2, factor: f32) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let anchor = self.screen_to_world(screen_point);
        self.zoom = clamp_zoom(self.zoom * factor);
        self.offset = screen_point - anchor * self.zoom;
    }

    /// Ajusta la cámara para que `world` quepa centrado en una vista de
    /// `view_size` píxeles con `margin` píxeles de margen.
    pub fn fit(&mut self, world: &Rect, view_size: Vec2, margin: f32) {
        let avail = Vec2::new(
            (view_size.x - 2.0 * margin).max(1.0),
            (view_size.y - 2.0 * margin).max(1.0),
        );
        let w = world.width().max(1e-3);
        let h = world.height().max(1e-3);
        self.zoom = clamp_zoom((avail.x / w).min(avail.y / h));
        self.offset = view_size * 0.5 - world.center() * self.zoom;
    }
}

fn clamp_zoom(z: f32) -> f32 {
    if z.is_finite() {
        z.clamp(MIN_ZOOM, MAX_ZOOM)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn roundtrip() {
        let c = Camera::new(Vec2::new(100.0, 50.0), 2.0);
        let w = Vec2::new(10.0, -3.0);
        let s = c.world_to_screen(w);
        assert_eq!(s, Vec2::new(120.0, 44.0));
        assert!(close(c.screen_to_world(s), w));
    }

    #[test]
    fn pan_moves_offset() {
        let mut c = Camera::default();
        c.pan(Vec2::new(5.0, -7.0));
        assert_eq!(c.world_to_screen(Vec2::ZERO), Vec2::new(5.0, -7.0));
    }

    #[test]
    fn zoom_anchored_at_cursor() {
        let mut c = Camera::new(Vec2::new(30.0, 40.0), 1.5);
        let cursor = Vec2::new(300.0, 200.0);
        let before = c.screen_to_world(cursor);
        c.zoom_at(cursor, 1.7);
        assert!((c.zoom - 2.55).abs() < 1e-5);
        assert!(close(c.screen_to_world(cursor), before));
        c.zoom_at(cursor, 0.3);
        assert!(close(c.screen_to_world(cursor), before));
    }

    #[test]
    fn zoom_clamped_and_anchor_kept() {
        let mut c = Camera::default();
        let cursor = Vec2::new(123.0, 45.0);
        let before = c.screen_to_world(cursor);
        c.zoom_at(cursor, 1000.0);
        assert_eq!(c.zoom, MAX_ZOOM);
        assert!(close(c.screen_to_world(cursor), before));
        c.zoom_at(cursor, 1e-6);
        assert_eq!(c.zoom, MIN_ZOOM);
        assert!(close(c.screen_to_world(cursor), before));
        // factores inválidos se ignoran
        c.zoom_at(cursor, f32::NAN);
        c.zoom_at(cursor, -2.0);
        assert_eq!(c.zoom, MIN_ZOOM);
    }

    #[test]
    fn fit_centers() {
        let mut c = Camera::default();
        let world = Rect::from_xywh(0.0, 0.0, 800.0, 600.0);
        c.fit(&world, Vec2::new(1000.0, 1000.0), 100.0);
        assert!((c.zoom - 1.0).abs() < 1e-6);
        assert!(close(
            c.world_to_screen(world.center()),
            Vec2::new(500.0, 500.0)
        ));
    }
}
