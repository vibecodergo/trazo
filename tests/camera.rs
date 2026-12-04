//! Integración: cámara (mundo <-> pantalla, paneo, zoom anclado, ajuste).
mod common;

use common::{Rng, close};
use trazo::view::{MAX_ZOOM, MIN_ZOOM};
use trazo::{Camera, Rect, Vec2};

#[test]
fn roundtrip_world_screen_many() {
    let mut rng = Rng::new(10);
    for _ in 0..1000 {
        let cam = Camera::new(rng.vec(-2000.0, 2000.0), rng.range(MIN_ZOOM, MAX_ZOOM));
        let w = rng.vec(-5000.0, 5000.0);
        let back = cam.screen_to_world(cam.world_to_screen(w));
        assert!(
            close(back, w, 1e-3 * (1.0 + w.length() * 1e-3)),
            "{w:?} -> {back:?}"
        );
        let s = rng.vec(0.0, 2000.0);
        let back = cam.world_to_screen(cam.screen_to_world(s));
        assert!(close(back, s, 1e-2), "{s:?} -> {back:?}");
    }
    let cam = Camera::new(Vec2::new(10.0, 20.0), 4.0);
    assert_eq!(cam.screen_len_to_world(8.0), 2.0);
    let r = cam.world_rect_to_screen(&Rect::from_xywh(0.0, 0.0, 5.0, 5.0));
    assert_eq!(r, Rect::from_xywh(10.0, 20.0, 20.0, 20.0));
    assert_eq!(
        cam.screen_rect_to_world(&r),
        Rect::from_xywh(0.0, 0.0, 5.0, 5.0)
    );
}

#[test]
fn zoom_at_keeps_world_point_under_cursor_property() {
    let mut rng = Rng::new(11);
    for _ in 0..2000 {
        let mut cam = Camera::new(rng.vec(-1000.0, 1000.0), rng.range(0.1, 20.0));
        let cursor = rng.vec(0.0, 1920.0);
        let factor = match rng.below(4) {
            0 => rng.range(0.5, 2.0),
            1 => rng.range(0.001, 0.5),
            2 => rng.range(2.0, 1000.0),
            _ => 1.1f32.powi(rng.below(10) as i32 - 5),
        };
        let before = cam.screen_to_world(cursor);
        let z0 = cam.zoom;
        cam.zoom_at(cursor, factor);
        let after = cam.screen_to_world(cursor);
        let tol = 1e-2 / cam.zoom.min(1.0) * (1.0 + before.length() * 1e-4);
        assert!(
            close(before, after, tol),
            "factor {factor}: {before:?} -> {after:?}"
        );
        assert!((MIN_ZOOM..=MAX_ZOOM).contains(&cam.zoom));
        let expected = (z0 * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        assert!((cam.zoom - expected).abs() <= expected * 1e-5);
    }
}

#[test]
fn zoom_limits_and_invalid_factors() {
    let mut cam = Camera::default();
    for _ in 0..100 {
        cam.zoom_at(Vec2::new(5.0, 5.0), 3.0);
    }
    assert_eq!(cam.zoom, MAX_ZOOM);
    for _ in 0..100 {
        cam.zoom_at(Vec2::new(5.0, 5.0), 0.2);
    }
    assert_eq!(cam.zoom, MIN_ZOOM);
    let snapshot = cam;
    for f in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        cam.zoom_at(Vec2::new(1.0, 1.0), f);
        assert_eq!(cam, snapshot, "factor {f} debe ignorarse");
    }
    assert_eq!(Camera::new(Vec2::ZERO, 1e9).zoom, MAX_ZOOM);
    assert_eq!(Camera::new(Vec2::ZERO, 0.0).zoom, MIN_ZOOM);
    assert_eq!(Camera::new(Vec2::ZERO, f32::NAN).zoom, 1.0);
}

#[test]
fn pan_translates_screen_only() {
    let mut cam = Camera::new(Vec2::new(3.0, 4.0), 2.5);
    let w = Vec2::new(10.0, -10.0);
    let s0 = cam.world_to_screen(w);
    cam.pan(Vec2::new(-7.0, 11.0));
    assert_eq!(cam.world_to_screen(w), s0 + Vec2::new(-7.0, 11.0));
    assert_eq!(cam.zoom, 2.5);
    cam.pan(Vec2::new(7.0, -11.0));
    assert_eq!(cam.world_to_screen(w), s0);
}

#[test]
fn fit_centers_and_fits() {
    let mut rng = Rng::new(12);
    for _ in 0..500 {
        let world = Rect::from_xywh(
            rng.range(-1000.0, 1000.0),
            rng.range(-1000.0, 1000.0),
            rng.range(1.0, 3000.0),
            rng.range(1.0, 3000.0),
        );
        let view = Vec2::new(rng.range(200.0, 2000.0), rng.range(200.0, 2000.0));
        let margin = rng.range(0.0, 50.0);
        let mut cam = Camera::default();
        cam.fit(&world, view, margin);
        assert!(close(cam.world_to_screen(world.center()), view * 0.5, 1e-2));
        let s = cam.world_rect_to_screen(&world);
        let unclamped =
            ((view.x - 2.0 * margin) / world.width()).min((view.y - 2.0 * margin) / world.height());
        if unclamped > MIN_ZOOM && unclamped < MAX_ZOOM {
            assert!(
                s.min.x >= margin - 0.05 && s.max.x <= view.x - margin + 0.05,
                "{s:?}"
            );
            assert!(
                s.min.y >= margin - 0.05 && s.max.y <= view.y - margin + 0.05,
                "{s:?}"
            );
            // Toca el margen en al menos un eje.
            let touches_x = (s.min.x - margin).abs() < 0.05;
            let touches_y = (s.min.y - margin).abs() < 0.05;
            assert!(touches_x || touches_y);
        }
    }
    // Mundo degenerado y vista más pequeña que el margen: sin NaN.
    let mut cam = Camera::default();
    cam.fit(
        &Rect::from_xywh(5.0, 5.0, 0.0, 0.0),
        Vec2::new(10.0, 10.0),
        100.0,
    );
    assert!(cam.zoom.is_finite() && cam.offset.is_finite());
    assert!((MIN_ZOOM..=MAX_ZOOM).contains(&cam.zoom));
}
