//! Lienzo: render del documento como textura, navegación y herramientas.

use super::{Tool, TrazoApp, theme};
use crate::geom::SnapTargets;
use crate::geom::{Rect, Vec2};
use crate::hit::{self, Handle};
use crate::model::{Guide, GuideAxis, PathNode, ShapeKind};
use crate::view::Camera;
use crate::{ops, render};
use eframe::egui;
use egui::epaint::CubicBezierShape;
use egui::{
    Color32, CursorIcon, PointerButton, Pos2, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions,
};

/// Tolerancia de selección en píxeles de pantalla.
const HIT_TOL_PX: f32 = 4.0;
const HANDLE_PX: f32 = 7.0;
const MIN_DRAG_PX: f32 = 2.0;
const CLOSE_PATH_PX: f32 = 7.0;
/// Tolerancia del ajuste a la rejilla en píxeles de pantalla.
const SNAP_TOL_PX: f32 = 6.0;
/// Por debajo de esta separación en pantalla la rejilla no se dibuja.
const GRID_MIN_PX: f32 = 6.0;
/// Grosor de las reglas (arriba y a la izquierda), superpuestas al lienzo.
const RULER_PX: f32 = 18.0;
/// Distancia en píxeles a la que se agarra una guía.
const GUIDE_HIT_PX: f32 = 4.0;
const GUIDE_COLOR: Color32 = Color32::from_rgb(0x4d, 0xb6, 0xac);

#[derive(Debug, Clone, PartialEq)]
pub(super) struct RenderKey {
    pub(super) generation: u64,
    pub(super) offset: (f32, f32),
    pub(super) zoom: f32,
    pub(super) size: (u32, u32),
}

#[derive(Debug, Clone, Default)]
enum Gesture {
    #[default]
    None,
    Pan,
    Create {
        start: Vec2,
        current: Vec2,
    },
    /// Mover: siempre desde la copia inicial (así el ajuste a la rejilla no acumula
    /// error). `applied` es el desplazamiento total ya aplicado.
    Move {
        start: Vec2,
        orig: Vec<(u64, ShapeKind)>,
        orig_bounds: Option<Rect>,
        applied: Vec2,
    },
    Resize {
        handle: Handle,
        orig_bounds: Rect,
        orig: Vec<(u64, ShapeKind)>,
    },
    Marquee {
        start: Pos2,
        current: Pos2,
        base: Vec<u64>,
    },
    /// Crear (`index: None`) o mover (`Some`) una guía, partiendo de las guías
    /// originales en cada frame; soltarla sobre la regla (o fuera del lienzo) la borra.
    Guide {
        axis: GuideAxis,
        index: Option<usize>,
        orig: Vec<Guide>,
    },
    /// Giro con el tirador circular: siempre se gira desde la copia inicial.
    Rotate {
        center: Vec2,
        start: Vec2,
        orig: Vec<(u64, ShapeKind)>,
        /// Ángulo actual (radianes), solo para mostrarlo.
        angle: f32,
    },
}

/// Ruta en construcción con la herramienta Ruta.
#[derive(Debug, Clone, Default)]
pub struct PenState {
    pub nodes: Vec<PathNode>,
    dragging: bool,
    press_screen: Pos2,
}

#[derive(Default)]
pub struct CanvasState {
    texture: Option<TextureHandle>,
    pub(super) key: Option<RenderKey>,
    gesture: Gesture,
    pub pen: Option<PenState>,
    /// Número de veces que se ha rasterizado el documento (diagnóstico).
    pub render_count: u64,
    /// Esquina superior izquierda del lienzo en pantalla (último frame).
    pub origin: Pos2,
    /// Instante (tiempo de egui) del último zoom con rueda.
    last_wheel: f64,
    /// Contador de gestos de mover/escalar (invalida la caché de capas).
    gesture_serial: u64,
    pub(super) layer_cache: Option<LayerCache>,
}

/// Formas por debajo y por encima de la selección ya rasterizadas, válidas
/// durante un gesto de mover/escalar con la cámara quieta.
pub(super) struct LayerCache {
    serial: u64,
    offset: (f32, f32),
    zoom: f32,
    size: (u32, u32),
    pub(super) split: usize,
    /// Índice siguiente a la forma seleccionada más alta.
    top: usize,
    /// Formas por debajo de la selección más baja, con fondo.
    pixmap: tiny_skia::Pixmap,
    /// Formas por encima de la selección más alta (transparente), se componen
    /// encima con source-over.
    above: Option<tiny_skia::Pixmap>,
}

/// Tiempo sin rueda tras el que se re-rasteriza a la nueva escala.
const WHEEL_SETTLE_S: f64 = 0.12;

impl CanvasState {
    pub fn cancel_gesture(&mut self) {
        self.gesture = Gesture::None;
    }
}

fn to_v(p: Pos2) -> Vec2 {
    Vec2::new(p.x, p.y)
}

fn to_p(v: Vec2) -> Pos2 {
    Pos2::new(v.x, v.y)
}

/// Conversión mundo <-> pantalla para un lienzo con origen `origin`.
#[derive(Clone, Copy)]
struct View {
    origin: Pos2,
    cam: Camera,
}

impl View {
    fn to_screen(self, w: Vec2) -> Pos2 {
        let s = self.cam.world_to_screen(w);
        Pos2::new(self.origin.x + s.x, self.origin.y + s.y)
    }
    fn to_world(self, p: Pos2) -> Vec2 {
        self.cam
            .screen_to_world(Vec2::new(p.x - self.origin.x, p.y - self.origin.y))
    }
    fn rect_to_screen(self, r: &Rect) -> egui::Rect {
        egui::Rect::from_two_pos(self.to_screen(r.min), self.to_screen(r.max))
    }
}

fn sign(v: f32) -> f32 {
    if v < 0.0 { -1.0 } else { 1.0 }
}

/// Aplica Mayús: cuadrado/círculo para rect/elipse, múltiplos de 45° para línea.
fn constrain(tool: Tool, start: Vec2, end: Vec2, shift: bool) -> Vec2 {
    if !shift {
        return end;
    }
    let d = end - start;
    match tool {
        Tool::Rect | Tool::Ellipse => {
            let s = d.x.abs().max(d.y.abs());
            start + Vec2::new(sign(d.x) * s, sign(d.y) * s)
        }
        Tool::Line => {
            let len = d.length();
            let step = std::f32::consts::FRAC_PI_4;
            let ang = (d.y.atan2(d.x) / step).round() * step;
            start + Vec2::new(ang.cos(), ang.sin()) * len
        }
        _ => end,
    }
}

fn kind_for(tool: Tool, a: Vec2, b: Vec2) -> Option<ShapeKind> {
    match tool {
        Tool::Rect => Some(ShapeKind::Rect {
            rect: Rect::from_points(a, b),
        }),
        Tool::Ellipse => Some(ShapeKind::Ellipse {
            rect: Rect::from_points(a, b),
        }),
        Tool::Line => Some(ShapeKind::Line { a, b }),
        _ => None,
    }
}

fn handle_cursor(h: Handle) -> CursorIcon {
    match h {
        Handle::TopLeft | Handle::BottomRight => CursorIcon::ResizeNwSe,
        Handle::TopRight | Handle::BottomLeft => CursorIcon::ResizeNeSw,
        Handle::Top | Handle::Bottom => CursorIcon::ResizeVertical,
        Handle::Left | Handle::Right => CursorIcon::ResizeHorizontal,
    }
}

/// Ids de la parte editable de la selección (visible y no bloqueada): lo único
/// que mueven y escalan los gestos del lienzo.
fn editable_ids(app: &TrazoApp) -> Vec<u64> {
    app.selection
        .iter()
        .copied()
        .filter(|id| app.doc.get(*id).is_some_and(|s| s.visible && !s.locked))
        .collect()
}

/// Bbox de la parte editable de la selección.
fn editable_bounds(app: &TrazoApp) -> Option<Rect> {
    ops::selection_bounds(&app.doc, &editable_ids(app))
}

/// La forma y, si pertenece a un grupo, sus compañeros editables (visibles y no
/// bloqueados), en orden del documento.
fn with_group(doc: &crate::model::Document, ids: &[u64]) -> Vec<u64> {
    ops::expand_to_groups(doc, ids)
        .into_iter()
        .filter(|id| doc.get(*id).is_some_and(|s| s.visible && !s.locked))
        .collect()
}

/// Distancia en píxeles entre el borde superior de la selección y el tirador de giro.
const ROTATE_OFFSET_PX: f32 = 24.0;
const ROTATE_RADIUS_PX: f32 = 5.0;

/// Posición en pantalla del tirador de giro: centrado encima del borde superior.
fn rotate_handle_pos(view: &View, bounds: &Rect) -> Pos2 {
    let sb = view.rect_to_screen(bounds);
    Pos2::new(sb.center().x, sb.min.y - ROTATE_OFFSET_PX)
}

fn rotate_handle_hit(view: &View, bounds: &Rect, p: Pos2) -> bool {
    rotate_handle_pos(view, bounds).distance(p) <= ROTATE_RADIUS_PX + 3.0
}

fn screen_handle_hit(view: &View, bounds: &Rect, p: Pos2) -> Option<Handle> {
    let sb = view.rect_to_screen(bounds);
    let r = Rect::from_points(to_v(sb.min), to_v(sb.max));
    hit::hit_handle(&r, to_v(p), HANDLE_PX * 0.5 + 2.0)
}

pub fn show(app: &mut TrazoApp, ui: &mut egui::Ui) {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return;
    }
    if !app.camera_ready {
        app.camera.fit(
            &app.doc.artboard(),
            Vec2::new(rect.width(), rect.height()),
            48.0,
        );
        app.camera_ready = true;
    }

    let ctx = ui.ctx().clone();
    let typing = ctx.egui_wants_keyboard_input();
    let (space, shift, alt, hover, scroll, zoom_delta) = ui.input(|i| {
        (
            !typing && i.key_down(egui::Key::Space),
            i.modifiers.shift,
            i.modifiers.alt,
            i.pointer.hover_pos(),
            i.smooth_scroll_delta().y,
            i.zoom_delta(),
        )
    });

    // --- Navegación: zoom con la rueda centrado en el cursor; paneo.
    if let Some(h) = hover.filter(|h| rect.contains(*h))
        && app.dialog.is_none()
    {
        let factor = (scroll * 0.0025).exp() * zoom_delta;
        if (factor - 1.0).abs() > 1e-4 {
            app.camera
                .zoom_at(Vec2::new(h.x - rect.min.x, h.y - rect.min.y), factor);
            app.canvas.last_wheel = ui.input(|i| i.time);
        }
    }
    if resp.dragged_by(PointerButton::Middle) {
        let d = resp.drag_delta();
        app.camera.pan(Vec2::new(d.x, d.y));
    }

    app.canvas.origin = rect.min;
    let mut view = View {
        origin: rect.min,
        cam: app.camera,
    };
    app.cursor_world = hover
        .filter(|h| rect.contains(*h))
        .map(|h| view.to_world(h));

    // Ajuste a la rejilla y a las guías; Alt lo suspende durante el gesto.
    let snap = snap_config(app, alt, view.cam.zoom);

    // --- Herramientas.
    if resp.drag_started_by(PointerButton::Primary) && space {
        app.canvas.gesture = Gesture::Pan;
    }
    // Guías: arrastrar desde una regla crea una guía (con cualquier herramienta);
    // arrastrar una guía existente la mueve (solo con la herramienta Seleccionar, y
    // sin quitarle el turno a los tiradores de la selección).
    if resp.drag_started_by(PointerButton::Primary)
        && !space
        && matches!(app.canvas.gesture, Gesture::None)
        && let Some(o) = press_origin(&resp)
    {
        let start = ruler_axis(app, rect, o).or_else(|| {
            let on_handle = editable_bounds(app).is_some_and(|b| {
                rotate_handle_hit(&view, &b, o) || screen_handle_hit(&view, &b, o).is_some()
            });
            (app.tool == Tool::Select && !on_handle && !ruler_zone(app, rect, o))
                .then(|| hit_guide(app, &view, o))
                .flatten()
                .map(|i| (app.doc.guides[i].axis, Some(i)))
        });
        if let Some((axis, index)) = start {
            app.canvas.gesture = Gesture::Guide {
                axis,
                index,
                orig: app.doc.guides.clone(),
            };
        }
    }
    let in_ruler = matches!(app.canvas.gesture, Gesture::None)
        && resp
            .interact_pointer_pos()
            .or(hover)
            .is_some_and(|p| ruler_zone(app, rect, p));
    if matches!(app.canvas.gesture, Gesture::Pan) {
        if resp.dragged_by(PointerButton::Primary) {
            let d = resp.drag_delta();
            app.camera.pan(Vec2::new(d.x, d.y));
        }
    } else if matches!(app.canvas.gesture, Gesture::Guide { .. }) {
        update_guide(app, &resp, &view, rect, app.grid.snap_grid && !alt);
    } else if !space && !in_ruler {
        match app.tool {
            Tool::Select => select_tool(app, &resp, &view, shift, &snap),
            Tool::Rect | Tool::Ellipse | Tool::Line => create_tool(app, &resp, &view, shift, &snap),
            Tool::Pen => pen_tool(app, ui, &resp, &view, &snap),
        }
    }
    let any_down = ui.input(|i| i.pointer.any_down());
    if resp.drag_stopped() || (!any_down && !matches!(app.canvas.gesture, Gesture::None)) {
        finish_gesture(app, &view);
    }
    view.cam = app.camera;

    // --- Render del documento (solo si cambió algo).
    let ppp = ctx.pixels_per_point();
    let w_px = (rect.width() * ppp).round().max(1.0) as u32;
    let h_px = (rect.height() * ppp).round().max(1.0) as u32;
    let key = RenderKey {
        generation: app.raster_gen(),
        offset: (app.camera.offset.x, app.camera.offset.y),
        zoom: app.camera.zoom,
        size: (w_px, h_px),
    };
    let now = ui.input(|i| i.time);
    let wheel_age = now - app.canvas.last_wheel;
    let navigating = matches!(app.canvas.gesture, Gesture::Pan)
        || resp.dragged_by(PointerButton::Middle)
        || wheel_age < WHEEL_SETTLE_S;
    // Durante el paneo y el zoom con rueda solo cambia la cámara: se reutiliza la
    // textura anterior transformada y se re-rasteriza al terminar.
    let only_camera_changed = app
        .canvas
        .key
        .as_ref()
        .is_some_and(|k| k.generation == key.generation && k.size == key.size && *k != key);
    let defer = navigating && only_camera_changed && app.canvas.texture.is_some();
    if defer {
        if wheel_age < WHEEL_SETTLE_S {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                WHEEL_SETTLE_S - wheel_age + 0.01,
            ));
        }
    } else if app.canvas.key.as_ref() != Some(&key) || app.canvas.texture.is_none() {
        let cam_px = Camera {
            offset: app.camera.offset * ppp,
            zoom: app.camera.zoom * ppp,
        };
        let pm = rasterize(app, &cam_px, &key);
        let image = egui::ColorImage::from_rgba_premultiplied(
            [pm.width() as usize, pm.height() as usize],
            pm.data(),
        );
        match &mut app.canvas.texture {
            Some(t) => t.set(image, TextureOptions::NEAREST),
            None => {
                app.canvas.texture =
                    Some(ctx.load_texture("trazo-lienzo", image, TextureOptions::NEAREST))
            }
        }
        app.canvas.key = Some(key);
        app.canvas.render_count += 1;
    }

    // --- Pintado.
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0, theme::CANVAS_BG);
    let board = view.rect_to_screen(&app.doc.artboard());
    if let (Some(tex), Some(k)) = (&app.canvas.texture, &app.canvas.key) {
        // Transformación de la cámara con la que se rasterizó a la actual (identidad
        // salvo durante el paneo o el zoom diferidos).
        let s = app.camera.zoom / k.zoom;
        let o0 = egui::vec2(k.offset.0, k.offset.1);
        let o1 = egui::vec2(app.camera.offset.x, app.camera.offset.y);
        let size = tex.resolution_vec2() / ppp * s;
        let img_rect = egui::Rect::from_min_size(rect.min + o1 - o0 * s, size);
        painter.image(
            tex.id(),
            img_rect,
            egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    painter.rect_stroke(
        board,
        0,
        Stroke::new(1.0, Color32::from_rgb(0x3c, 0x42, 0x3e)),
        StrokeKind::Outside,
    );
    painter.text(
        board.left_top() + egui::vec2(0.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        format!("Mesa  {} × {}", app.doc.width, app.doc.height),
        egui::FontId::proportional(11.0),
        theme::TEXT_DIM,
    );
    if app.grid.visible {
        paint_grid(&painter, &view, &app.doc.artboard(), app.grid.size);
    }
    paint_guides(&painter, &view, &app.doc.guides, rect);
    paint_overlays(app, &painter, &view, hover);
    if app.grid.rulers {
        paint_rulers(&painter, &view, rect);
    }

    // --- Cursor.
    if resp.hovered() || resp.dragged() {
        let icon = if matches!(app.canvas.gesture, Gesture::Pan)
            || resp.dragged_by(PointerButton::Middle)
        {
            CursorIcon::Grabbing
        } else if space {
            CursorIcon::Grab
        } else {
            match app.tool {
                Tool::Select => hover_cursor(app, &view, hover),
                _ => CursorIcon::Crosshair,
            }
        };
        ctx.set_cursor_icon(icon);
    }
}

/// Rasteriza el documento. Durante mover/escalar reutiliza dos pixmaps (formas por
/// debajo y por encima del rango seleccionado) y solo rasteriza ese rango.
fn rasterize(app: &mut TrazoApp, cam_px: &Camera, key: &RenderKey) -> tiny_skia::Pixmap {
    let (w, h) = key.size;
    let in_edit_gesture = matches!(
        app.canvas.gesture,
        Gesture::Move { .. } | Gesture::Resize { .. } | Gesture::Rotate { .. }
    );
    if !in_edit_gesture {
        app.canvas.layer_cache = None;
        return render::render_document(&app.doc, cam_px, w, h, true);
    }
    let idx: Vec<usize> = app
        .selection
        .iter()
        .filter_map(|id| app.doc.index_of(*id))
        .collect();
    let n = app.doc.shapes.len();
    let split = idx.iter().copied().min().unwrap_or(n);
    let top = idx.iter().map(|i| i + 1).max().unwrap_or(n);
    let valid = app.canvas.layer_cache.as_ref().is_some_and(|c| {
        c.serial == app.canvas.gesture_serial
            && c.offset == key.offset
            && c.zoom == key.zoom
            && c.size == key.size
            && c.split == split
            && c.top == top
    });
    if !valid {
        let below = render::render_layers(&app.doc, cam_px, w, h, true, 0..split);
        let above = (top < n).then(|| render::render_layers(&app.doc, cam_px, w, h, false, top..n));
        app.canvas.layer_cache = Some(LayerCache {
            serial: app.canvas.gesture_serial,
            offset: key.offset,
            zoom: key.zoom,
            size: key.size,
            split,
            top,
            pixmap: below,
            above,
        });
    }
    let cache = app.canvas.layer_cache.as_ref().expect("caché");
    let mut pm = cache.pixmap.clone();
    render::draw_layers(&mut pm, &app.doc, cam_px, split..top);
    if let Some(above) = &cache.above {
        pm.draw_pixmap(
            0,
            0,
            above.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    pm
}

#[cfg(test)]
pub(super) fn cursor_for_test(app: &TrazoApp, p: Pos2) -> CursorIcon {
    let view = View {
        origin: app.canvas.origin,
        cam: app.camera,
    };
    hover_cursor(app, &view, Some(p))
}

#[cfg(test)]
pub(super) fn rasterize_for_test(
    app: &mut TrazoApp,
    cam_px: &Camera,
    key: &RenderKey,
) -> tiny_skia::Pixmap {
    rasterize(app, cam_px, key)
}

fn hover_cursor(app: &TrazoApp, view: &View, hover: Option<Pos2>) -> CursorIcon {
    if let Gesture::Resize { handle, .. } = app.canvas.gesture {
        return handle_cursor(handle);
    }
    if matches!(app.canvas.gesture, Gesture::Move { .. }) {
        return CursorIcon::Move;
    }
    if matches!(app.canvas.gesture, Gesture::Rotate { .. }) {
        return CursorIcon::Grabbing;
    }
    let Some(h) = hover else {
        return CursorIcon::Default;
    };
    if let Some(b) = editable_bounds(app)
        && rotate_handle_hit(view, &b, h)
    {
        return CursorIcon::Grab;
    }
    if let Some(b) = editable_bounds(app)
        && let Some(handle) = screen_handle_hit(view, &b, h)
    {
        return handle_cursor(handle);
    }
    // Misma prioridad que al pulsar: tiradores primero y, bajo una regla visible,
    // nunca una guía.
    let in_ruler =
        app.grid.rulers && (h.y < view.origin.y + RULER_PX || h.x < view.origin.x + RULER_PX);
    if app.tool == Tool::Select
        && !in_ruler
        && let Some(i) = hit_guide(app, view, h)
    {
        return match app.doc.guides[i].axis {
            GuideAxis::Horizontal => CursorIcon::ResizeVertical,
            GuideAxis::Vertical => CursorIcon::ResizeHorizontal,
        };
    }
    let tol = HIT_TOL_PX / view.cam.zoom;
    match hit::hit_test(&app.doc, view.to_world(h), tol) {
        Some(id) if app.selection.contains(&id) => CursorIcon::Move,
        Some(_) => CursorIcon::PointingHand,
        None => CursorIcon::Default,
    }
}

fn press_origin(ui_resp: &egui::Response) -> Option<Pos2> {
    ui_resp
        .ctx
        .input(|i| i.pointer.press_origin())
        .or(ui_resp.interact_pointer_pos())
}

/// Ajuste activo: destinos (rejilla y/o guías) y tolerancia en unidades de mundo.
type Snap = Option<(SnapTargets, f32)>;

fn snap_config(app: &TrazoApp, alt: bool, zoom: f32) -> Snap {
    if alt || !(app.grid.snap_grid || app.grid.snap_guides) {
        return None;
    }
    let mut t = SnapTargets {
        step: app.grid.snap_grid.then_some(app.grid.size),
        ..Default::default()
    };
    if app.grid.snap_guides {
        for g in &app.doc.guides {
            match g.axis {
                GuideAxis::Vertical => t.vlines.push(g.pos),
                GuideAxis::Horizontal => t.hlines.push(g.pos),
            }
        }
    }
    Some((t, SNAP_TOL_PX / zoom))
}

fn snap_pt(snap: &Snap, p: Vec2) -> Vec2 {
    match snap {
        Some((t, tol)) => crate::geom::snap_point_to(p, t, *tol),
        None => p,
    }
}

fn select_tool(app: &mut TrazoApp, resp: &egui::Response, view: &View, shift: bool, snap: &Snap) {
    let tol = HIT_TOL_PX / view.cam.zoom;
    if resp.clicked_by(PointerButton::Primary)
        && let Some(p) = resp.interact_pointer_pos()
    {
        match hit::hit_test(&app.doc, view.to_world(p), tol) {
            Some(id) if shift => {
                let members = with_group(&app.doc, &[id]);
                if app.selection.contains(&id) {
                    app.selection.retain(|s| !members.contains(s));
                } else {
                    for m in members {
                        if !app.selection.contains(&m) {
                            app.selection.push(m);
                        }
                    }
                }
            }
            Some(id) => app.selection = with_group(&app.doc, &[id]),
            None if !shift => app.selection.clear(),
            None => {}
        }
    }
    if resp.drag_started_by(PointerButton::Primary)
        && let Some(o) = press_origin(resp)
    {
        let wo = view.to_world(o);
        if let Some(b) = editable_bounds(app)
            && rotate_handle_hit(view, &b, o)
        {
            let orig = editable_ids(app)
                .into_iter()
                .filter_map(|id| app.doc.get(id).map(|s| (id, s.kind.clone())))
                .collect();
            app.canvas.gesture_serial += 1;
            app.canvas.gesture = Gesture::Rotate {
                center: b.center(),
                start: wo,
                orig,
                angle: 0.0,
            };
            return;
        }
        if let Some(b) = editable_bounds(app)
            && let Some(handle) = screen_handle_hit(view, &b, o)
        {
            let orig = editable_ids(app)
                .into_iter()
                .filter_map(|id| app.doc.get(id).map(|s| (id, s.kind.clone())))
                .collect();
            app.canvas.gesture_serial += 1;
            app.canvas.gesture = Gesture::Resize {
                handle,
                orig_bounds: b,
                orig,
            };
            return;
        }
        match hit::hit_test(&app.doc, wo, tol) {
            Some(id) => {
                if !app.selection.contains(&id) {
                    let members = with_group(&app.doc, &[id]);
                    if shift {
                        for m in members {
                            if !app.selection.contains(&m) {
                                app.selection.push(m);
                            }
                        }
                    } else {
                        app.selection = members;
                    }
                }
                let orig = editable_ids(app)
                    .into_iter()
                    .filter_map(|id| app.doc.get(id).map(|s| (id, s.kind.clone())))
                    .collect();
                app.canvas.gesture = Gesture::Move {
                    start: wo,
                    orig,
                    orig_bounds: editable_bounds(app),
                    applied: Vec2::ZERO,
                };
                app.canvas.gesture_serial += 1;
            }
            None => {
                let base = if shift {
                    app.selection.clone()
                } else {
                    Vec::new()
                };
                app.canvas.gesture = Gesture::Marquee {
                    start: o,
                    current: o,
                    base,
                };
            }
        }
    }
    if !resp.dragged_by(PointerButton::Primary) {
        return;
    }
    let Some(p) = resp.interact_pointer_pos() else {
        return;
    };
    let wp = view.to_world(p);
    let gesture = std::mem::take(&mut app.canvas.gesture);
    app.canvas.gesture = match gesture {
        Gesture::Move {
            start,
            orig,
            orig_bounds,
            applied,
        } => {
            let mut total = wp - start;
            if let (Some((t, tol)), Some(b)) = (snap, orig_bounds) {
                total += crate::geom::snap_rect_to(&b.translate(total), t, *tol);
            }
            if total != applied {
                let ids: Vec<u64> = orig.iter().map(|(id, _)| *id).collect();
                let doc = app.edit();
                for (id, kind) in &orig {
                    if let Some(s) = doc.get_mut(*id) {
                        s.kind = kind.clone();
                    }
                }
                ops::translate(doc, &ids, total);
            }
            Gesture::Move {
                start,
                orig,
                orig_bounds,
                applied: total,
            }
        }
        Gesture::Resize {
            handle,
            orig_bounds,
            orig,
        } => {
            let wp = snap_pt(snap, wp);
            let new_bounds = ops::resize_with_handle(orig_bounds, handle, wp, shift);
            let ids: Vec<u64> = orig.iter().map(|(id, _)| *id).collect();
            let doc = app.edit();
            for (id, kind) in &orig {
                if let Some(s) = doc.get_mut(*id) {
                    s.kind = kind.clone();
                }
            }
            ops::scale_to_bounds(doc, &ids, orig_bounds, new_bounds);
            Gesture::Resize {
                handle,
                orig_bounds,
                orig,
            }
        }
        Gesture::Rotate {
            center,
            start,
            orig,
            ..
        } => {
            let angle = ops::rotation_angle(center, start, wp, shift);
            let ids: Vec<u64> = orig.iter().map(|(id, _)| *id).collect();
            let doc = app.edit();
            for (id, kind) in &orig {
                if let Some(s) = doc.get_mut(*id) {
                    s.kind = kind.clone();
                }
            }
            ops::rotate(doc, &ids, center, angle);
            Gesture::Rotate {
                center,
                start,
                orig,
                angle,
            }
        }
        Gesture::Marquee { start, base, .. } => {
            let r = Rect::from_points(view.to_world(start), wp);
            let mut sel = base.clone();
            let hits = hit::marquee_select(&app.doc, r);
            for id in with_group(&app.doc, &hits) {
                if !sel.contains(&id) {
                    sel.push(id);
                }
            }
            app.selection = sel;
            Gesture::Marquee {
                start,
                current: p,
                base,
            }
        }
        other => other,
    };
}

fn create_tool(app: &mut TrazoApp, resp: &egui::Response, view: &View, shift: bool, snap: &Snap) {
    if resp.drag_started_by(PointerButton::Primary)
        && let Some(o) = press_origin(resp)
    {
        let w = snap_pt(snap, view.to_world(o));
        app.canvas.gesture = Gesture::Create {
            start: w,
            current: w,
        };
    }
    if resp.dragged_by(PointerButton::Primary)
        && let Some(p) = resp.interact_pointer_pos()
        && let Gesture::Create { start, .. } = app.canvas.gesture
    {
        let end = constrain(app.tool, start, snap_pt(snap, view.to_world(p)), shift);
        app.canvas.gesture = Gesture::Create {
            start,
            current: end,
        };
    }
}

fn finish_gesture(app: &mut TrazoApp, view: &View) {
    let gesture = std::mem::take(&mut app.canvas.gesture);
    if matches!(
        gesture,
        Gesture::Move { .. } | Gesture::Resize { .. } | Gesture::Rotate { .. }
    ) {
        // La textura compuesta con la caché difiere del render completo: se invalida
        // para rasterizar de nuevo y se libera la caché de capas.
        app.canvas.key = None;
        app.canvas.layer_cache = None;
    }
    if let Gesture::Create { start, current } = gesture {
        let a = view.to_screen(start);
        let b = view.to_screen(current);
        if a.distance(b) >= MIN_DRAG_PX
            && let Some(kind) = kind_for(app.tool, start, current)
        {
            let mut style = app.new_style;
            if matches!(kind, ShapeKind::Line { .. }) {
                style.fill = None;
            }
            let id = app.edit().add(kind, style);
            app.commit_pending();
            app.select_only(id);
            app.tool = Tool::Select;
        }
    }
}

// ------------------------------------------------------------------ Ruta

/// ¿Está `p` sobre una regla visible (incluida la esquina)?
fn ruler_zone(app: &TrazoApp, rect: egui::Rect, p: Pos2) -> bool {
    app.grid.rulers
        && rect.contains(p)
        && (p.y < rect.min.y + RULER_PX || p.x < rect.min.x + RULER_PX)
}

/// Eje de la guía que se crea al arrastrar desde la regla en `p` (la de arriba da
/// una guía horizontal; la de la izquierda, una vertical; la esquina, ninguna).
fn ruler_axis(app: &TrazoApp, rect: egui::Rect, p: Pos2) -> Option<(GuideAxis, Option<usize>)> {
    if !ruler_zone(app, rect, p) {
        return None;
    }
    let (top, left) = (p.y < rect.min.y + RULER_PX, p.x < rect.min.x + RULER_PX);
    match (top, left) {
        (true, false) => Some((GuideAxis::Horizontal, None)),
        (false, true) => Some((GuideAxis::Vertical, None)),
        _ => None,
    }
}

/// Posición en pantalla (y para horizontales, x para verticales) de una guía.
fn guide_screen(view: &View, g: &Guide) -> f32 {
    match g.axis {
        GuideAxis::Horizontal => view.to_screen(Vec2::new(0.0, g.pos)).y,
        GuideAxis::Vertical => view.to_screen(Vec2::new(g.pos, 0.0)).x,
    }
}

/// Índice de la guía más cercana a `p` (a `GUIDE_HIT_PX` o menos).
fn hit_guide(app: &TrazoApp, view: &View, p: Pos2) -> Option<usize> {
    app.doc
        .guides
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let c = match g.axis {
                GuideAxis::Horizontal => p.y,
                GuideAxis::Vertical => p.x,
            };
            (i, (guide_screen(view, g) - c).abs())
        })
        .filter(|(_, d)| *d <= GUIDE_HIT_PX)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Un frame del gesto de guía: parte de las guías originales y aplica la posición
/// actual; soltar sobre la regla correspondiente (o fuera del lienzo) la borra. Va
/// por `edit_guides`, así que no re-rasteriza.
fn update_guide(
    app: &mut TrazoApp,
    resp: &egui::Response,
    view: &View,
    rect: egui::Rect,
    snap_grid: bool,
) {
    if !resp.dragged_by(PointerButton::Primary) {
        return;
    }
    let Some(p) = resp.interact_pointer_pos() else {
        return;
    };
    let Gesture::Guide { axis, index, orig } = app.canvas.gesture.clone() else {
        return;
    };
    let delete = !rect.contains(p)
        || match axis {
            GuideAxis::Horizontal => p.y < rect.min.y + RULER_PX,
            GuideAxis::Vertical => p.x < rect.min.x + RULER_PX,
        };
    let w = view.to_world(p);
    let mut pos = match axis {
        GuideAxis::Horizontal => w.y,
        GuideAxis::Vertical => w.x,
    };
    if snap_grid {
        pos = crate::geom::snap_value(pos, app.grid.size);
    }
    let mut guides = orig;
    match (index, delete) {
        (Some(i), true) => {
            guides.remove(i);
        }
        (Some(i), false) => guides[i].pos = pos,
        (None, false) => guides.push(Guide { axis, pos }),
        (None, true) => {}
    }
    if guides != app.doc.guides {
        *app.edit_guides() = guides;
    }
}

fn pen_tool(app: &mut TrazoApp, ui: &egui::Ui, resp: &egui::Response, view: &View, snap: &Snap) {
    let (pressed, down, released, pos) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.interact_pos(),
        )
    });
    if pressed
        && resp.is_pointer_button_down_on()
        && let Some(p) = pos
    {
        let pen = app.canvas.pen.get_or_insert_with(PenState::default);
        let near_first =
            pen.nodes.len() >= 2 && view.to_screen(pen.nodes[0].p).distance(p) <= CLOSE_PATH_PX;
        if near_first {
            finish_pen(app, true);
            return;
        }
        pen.nodes
            .push(PathNode::corner(snap_pt(snap, view.to_world(p))));
        pen.dragging = true;
        pen.press_screen = p;
    }
    if let Some(pen) = &mut app.canvas.pen {
        if pen.dragging
            && down
            && let Some(p) = pos
            && p.distance(pen.press_screen) > MIN_DRAG_PX
            && let Some(last) = pen.nodes.last_mut()
        {
            let c_out = view.to_world(p);
            last.c_out = Some(c_out);
            last.c_in = Some(last.p * 2.0 - c_out);
        }
        if released || !down {
            pen.dragging = false;
        }
    }
    if resp.double_clicked() && app.canvas.pen.is_some() {
        finish_pen(app, false);
    }
}

/// Termina la ruta en curso; si tiene al menos 2 nodos se añade al documento.
pub fn finish_pen(app: &mut TrazoApp, closed: bool) {
    let Some(pen) = app.canvas.pen.take() else {
        return;
    };
    // Quita nodos repetidos (p. ej. el segundo clic de un doble clic).
    let eps = 3.0 / app.camera.zoom;
    let mut nodes: Vec<PathNode> = Vec::with_capacity(pen.nodes.len());
    for n in pen.nodes {
        match nodes.last() {
            Some(prev) if prev.p.distance(n.p) <= eps => {}
            _ => nodes.push(n),
        }
    }
    if nodes.len() < 2 {
        return;
    }
    let mut style = app.new_style;
    if !closed {
        style.fill = None;
    }
    let id = app.edit().add(ShapeKind::Path { nodes, closed }, style);
    app.commit_pending();
    app.select_only(id);
    app.tool = Tool::Select;
}

/// Esc con la herramienta Ruta: cancela si hay menos de 2 nodos; si no, termina
/// la ruta abierta.
pub fn pen_escape(app: &mut TrazoApp) {
    let n = app.canvas.pen.as_ref().map_or(0, |p| p.nodes.len());
    if n < 2 {
        app.canvas.pen = None;
    } else {
        finish_pen(app, false);
    }
}

// --------------------------------------------------------------- overlays

/// Rejilla sobre la mesa de trabajo, dibujada con el `Painter` (nunca en el
/// rasterizador: ni el PNG ni el SVG la llevan). No se dibuja si las líneas quedarían
/// a menos de `GRID_MIN_PX` en pantalla.
fn paint_grid(painter: &egui::Painter, view: &View, board: &Rect, step: f32) {
    if !(step > 0.0 && step.is_finite()) || step * view.cam.zoom < GRID_MIN_PX {
        return;
    }
    let area = view.rect_to_screen(board).intersect(painter.clip_rect());
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return;
    }
    let stroke = Stroke::new(1.0, Color32::from_white_alpha(30));
    let (w_min, w_max) = (view.to_world(area.min), view.to_world(area.max));
    let mut shapes = Vec::new();
    let first = |v: f32| (v / step).ceil() as i64;
    let last = |v: f32| (v / step).floor() as i64;
    for i in first(w_min.x)..=last(w_max.x) {
        let x = view.to_screen(Vec2::new(i as f32 * step, 0.0)).x.round() + 0.5;
        shapes.push(egui::Shape::line_segment(
            [Pos2::new(x, area.min.y), Pos2::new(x, area.max.y)],
            stroke,
        ));
    }
    for j in first(w_min.y)..=last(w_max.y) {
        let y = view.to_screen(Vec2::new(0.0, j as f32 * step)).y.round() + 0.5;
        shapes.push(egui::Shape::line_segment(
            [Pos2::new(area.min.x, y), Pos2::new(area.max.x, y)],
            stroke,
        ));
    }
    painter.extend(shapes);
}

fn paint_guides(painter: &egui::Painter, view: &View, guides: &[Guide], rect: egui::Rect) {
    let stroke = Stroke::new(1.0, GUIDE_COLOR);
    for g in guides {
        let c = guide_screen(view, g).round() + 0.5;
        let seg = match g.axis {
            GuideAxis::Horizontal => [Pos2::new(rect.min.x, c), Pos2::new(rect.max.x, c)],
            GuideAxis::Vertical => [Pos2::new(c, rect.min.y), Pos2::new(c, rect.max.y)],
        };
        painter.line_segment(seg, stroke);
    }
}

/// Paso «redondo» (1, 2 o 5 por una potencia de 10) de al menos `min_px` en pantalla.
pub(super) fn ruler_step(zoom: f32, min_px: f32) -> f32 {
    let want = min_px / zoom;
    let mut p = 10f32.powf(want.log10().floor());
    loop {
        for m in [1.0, 2.0, 5.0] {
            if m * p >= want {
                return m * p;
            }
        }
        p *= 10.0;
    }
}

/// Reglas superpuestas al lienzo (arriba y a la izquierda), con marcas en unidades
/// de mundo cuyo paso se adapta al zoom. Solo `Painter`.
fn paint_rulers(painter: &egui::Painter, view: &View, rect: egui::Rect) {
    let bg = theme::PANEL_BG;
    let dim = theme::TEXT_DIM;
    let top = egui::Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + RULER_PX));
    let left = egui::Rect::from_min_max(rect.min, Pos2::new(rect.min.x + RULER_PX, rect.max.y));
    painter.rect_filled(top, 0, bg);
    painter.rect_filled(left, 0, bg);
    let edge = Stroke::new(1.0, theme::WIDGET_BG);
    painter.line_segment([top.left_bottom(), top.right_bottom()], edge);
    painter.line_segment([left.right_top(), left.right_bottom()], edge);
    let zoom = view.cam.zoom;
    let major = ruler_step(zoom, 60.0);
    let minor = major / 5.0;
    let font = egui::FontId::proportional(9.0);
    let tick = Stroke::new(1.0, dim);
    let (w_min, w_max) = (
        view.to_world(Pos2::new(rect.min.x + RULER_PX, rect.min.y + RULER_PX)),
        view.to_world(rect.max),
    );
    let label = |v: f32| format!("{}", v.round() as i64);
    for i in (w_min.x / minor).ceil() as i64..=(w_max.x / minor).floor() as i64 {
        let v = i as f32 * minor;
        let x = view.to_screen(Vec2::new(v, 0.0)).x.round() + 0.5;
        let is_major = i % 5 == 0;
        let h = if is_major { 10.0 } else { 4.0 };
        painter.line_segment([Pos2::new(x, top.max.y - h), Pos2::new(x, top.max.y)], tick);
        if is_major {
            painter.text(
                Pos2::new(x + 2.0, top.min.y),
                egui::Align2::LEFT_TOP,
                label(v),
                font.clone(),
                dim,
            );
        }
    }
    for j in (w_min.y / minor).ceil() as i64..=(w_max.y / minor).floor() as i64 {
        let v = j as f32 * minor;
        let y = view.to_screen(Vec2::new(0.0, v)).y.round() + 0.5;
        let is_major = j % 5 == 0;
        let h = if is_major { 10.0 } else { 4.0 };
        painter.line_segment(
            [Pos2::new(left.max.x - h, y), Pos2::new(left.max.x, y)],
            tick,
        );
        if is_major {
            let galley = painter.layout_no_wrap(label(v), font.clone(), dim);
            let pos = Pos2::new(left.min.x + 1.0, y + 2.0 + galley.size().x);
            painter.add(
                egui::epaint::TextShape::new(pos, galley, dim)
                    .with_angle(-std::f32::consts::FRAC_PI_2),
            );
        }
    }
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(RULER_PX, RULER_PX)),
        0,
        bg,
    );
}

fn handle_square(painter: &egui::Painter, c: Pos2, fill: Color32) {
    let r = egui::Rect::from_center_size(c, egui::vec2(HANDLE_PX, HANDLE_PX));
    painter.rect_filled(r, 1, fill);
    painter.rect_stroke(r, 1, Stroke::new(1.0, theme::PANEL_BG), StrokeKind::Outside);
}

fn paint_overlays(app: &TrazoApp, painter: &egui::Painter, view: &View, hover: Option<Pos2>) {
    let accent = Stroke::new(1.0, theme::ACCENT);
    let faint = Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.55));

    // Resaltado al pasar por encima (herramienta Seleccionar, sin gesto).
    if app.tool == Tool::Select
        && matches!(app.canvas.gesture, Gesture::None)
        && let Some(h) = hover
        && painter.clip_rect().contains(h)
        && let Some(id) = hit::hit_test(&app.doc, view.to_world(h), HIT_TOL_PX / view.cam.zoom)
        && !app.selection.contains(&id)
    {
        for m in with_group(&app.doc, &[id]) {
            if let Some(m) = app.doc.get(m) {
                painter.rect_stroke(
                    view.rect_to_screen(&m.bounds()),
                    0,
                    faint,
                    StrokeKind::Middle,
                );
            }
        }
    }

    // Selección.
    let visible_sel: Vec<&crate::model::Shape> = app
        .selection
        .iter()
        .filter_map(|id| app.doc.get(*id))
        .filter(|s| s.visible)
        .collect();
    if visible_sel.len() > 1 {
        for s in &visible_sel {
            painter.rect_stroke(
                view.rect_to_screen(&s.bounds()),
                0,
                faint,
                StrokeKind::Middle,
            );
        }
    }
    for s in &visible_sel {
        if s.locked {
            painter.rect_stroke(
                view.rect_to_screen(&s.bounds()),
                0,
                Stroke::new(1.0, theme::TEXT_DIM),
                StrokeKind::Middle,
            );
        }
    }
    if let Some(b) = editable_bounds(app) {
        let sb = view.rect_to_screen(&b);
        painter.rect_stroke(sb, 0, accent, StrokeKind::Middle);
        if !matches!(app.canvas.gesture, Gesture::Move { .. }) {
            let r = Rect::from_points(to_v(sb.min), to_v(sb.max));
            for (_, p) in hit::handle_positions(&r) {
                handle_square(painter, to_p(p), theme::ACCENT);
            }
        }
        // Tirador de giro: círculo unido por una línea al borde superior. Solo son
        // trazos del `Painter`; no fuerza ningún re-rasterizado.
        if matches!(
            app.canvas.gesture,
            Gesture::None | Gesture::Rotate { .. } | Gesture::Marquee { .. }
        ) {
            let c = rotate_handle_pos(view, &b);
            painter.line_segment([egui::pos2(sb.center().x, sb.min.y), c], faint);
            painter.circle_filled(c, ROTATE_RADIUS_PX, theme::ACCENT);
            painter.circle_stroke(c, ROTATE_RADIUS_PX, Stroke::new(1.0, theme::PANEL_BG));
        }
    }

    match &app.canvas.gesture {
        Gesture::Marquee { start, current, .. } => {
            let r = egui::Rect::from_two_pos(*start, *current);
            painter.rect_filled(r, 0, theme::ACCENT_FAINT);
            painter.rect_stroke(r, 0, accent, StrokeKind::Middle);
        }
        Gesture::Create { start, current } => {
            let a = view.to_screen(*start);
            let b = view.to_screen(*current);
            let st = Stroke::new(1.5, theme::ACCENT);
            match app.tool {
                Tool::Rect => {
                    painter.rect_stroke(egui::Rect::from_two_pos(a, b), 0, st, StrokeKind::Middle);
                }
                Tool::Ellipse => {
                    let r = egui::Rect::from_two_pos(a, b);
                    painter.add(egui::Shape::ellipse_stroke(r.center(), r.size() * 0.5, st));
                }
                Tool::Line => {
                    painter.line_segment([a, b], st);
                }
                _ => {}
            }
            let w = (current.x - start.x).abs();
            let h = (current.y - start.y).abs();
            painter.text(
                b + egui::vec2(10.0, 10.0),
                egui::Align2::LEFT_TOP,
                format!("{w:.0} × {h:.0}"),
                egui::FontId::proportional(11.0),
                theme::TEXT,
            );
        }
        Gesture::Guide { index, .. } => {
            let g = match index {
                Some(i) => app.doc.guides.get(*i),
                None => app.doc.guides.last(),
            };
            if let (Some(g), Some(h)) = (g, hover) {
                painter.text(
                    h + egui::vec2(12.0, 12.0),
                    egui::Align2::LEFT_TOP,
                    format!("{:.0}", g.pos),
                    egui::FontId::proportional(11.0),
                    theme::TEXT,
                );
            }
        }
        Gesture::Rotate { angle, .. } => {
            let deg = angle.to_degrees();
            if let Some(b) = editable_bounds(app) {
                painter.text(
                    rotate_handle_pos(view, &b) + egui::vec2(12.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{deg:.0}°"),
                    egui::FontId::proportional(11.0),
                    theme::TEXT,
                );
            }
        }
        _ => {}
    }

    if let Some(pen) = &app.canvas.pen {
        paint_pen(pen, painter, view, hover);
    }
}

fn paint_pen(pen: &PenState, painter: &egui::Painter, view: &View, hover: Option<Pos2>) {
    let st = Stroke::new(1.5, theme::ACCENT);
    for s in crate::model::path_segments(&pen.nodes, false) {
        let pts = [
            view.to_screen(s[0]),
            view.to_screen(s[1]),
            view.to_screen(s[2]),
            view.to_screen(s[3]),
        ];
        painter.add(CubicBezierShape::from_points_stroke(
            pts,
            false,
            Color32::TRANSPARENT,
            st,
        ));
    }
    if let (Some(last), Some(h)) = (pen.nodes.last(), hover)
        && !pen.dragging
        && painter.clip_rect().contains(h)
    {
        let a = view.to_screen(last.p);
        let c = view.to_screen(last.c_out.unwrap_or(last.p));
        let preview = CubicBezierShape::from_points_stroke(
            [a, c, h, h],
            false,
            Color32::TRANSPARENT,
            Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.6)),
        );
        painter.add(preview);
    }
    let handle_st = Stroke::new(1.0, theme::TEXT_DIM);
    for (i, n) in pen.nodes.iter().enumerate() {
        let p = view.to_screen(n.p);
        for c in [n.c_in, n.c_out].into_iter().flatten() {
            let cp = view.to_screen(c);
            painter.line_segment([p, cp], handle_st);
            painter.circle_filled(cp, 2.5, theme::TEXT);
        }
        let near =
            i == 0 && pen.nodes.len() >= 2 && hover.is_some_and(|h| h.distance(p) <= CLOSE_PATH_PX);
        let size = if near { 10.0 } else { 6.0 };
        let r = egui::Rect::from_center_size(p, egui::vec2(size, size));
        let fill = if i == 0 {
            theme::ACCENT
        } else {
            theme::PANEL_BG
        };
        painter.rect_filled(r, 1, fill);
        painter.rect_stroke(r, 1, Stroke::new(1.0, theme::ACCENT), StrokeKind::Middle);
    }
}
