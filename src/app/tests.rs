//! Pruebas de la interfaz sin ventana: se ejecuta `TrazoApp::show_ui` con un
//! `egui::Context` y entrada sintética (ratón y teclado).

use super::*;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

struct Harness {
    ctx: egui::Context,
    app: TrazoApp,
    time: f64,
    mods: Modifiers,
    pos: Pos2,
    /// Simula en el próximo frame que el sistema pide cerrar la ventana.
    close_request: bool,
    /// Órdenes de ventana emitidas en el último frame.
    commands: Vec<egui::ViewportCommand>,
    /// Última imagen completa subida a la textura del lienzo.
    canvas_image: Option<std::sync::Arc<egui::ColorImage>>,
    /// Textos enviados con `copy_text` (portapapeles del sistema) en todos los frames.
    copied: Vec<String>,
    /// Número de formas de egui pintadas en el último frame.
    shape_count: usize,
    /// Teselar cada frame (solo para mediciones de rendimiento).
    tessellate: bool,
}

impl Harness {
    fn new(doc: Document) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut h = Harness {
            ctx,
            app: TrazoApp::new(doc, None),
            time: 0.0,
            mods: Modifiers::NONE,
            pos: Pos2::ZERO,
            close_request: false,
            commands: Vec::new(),
            canvas_image: None,
            copied: Vec::new(),
            shape_count: 0,
            tessellate: false,
        };
        h.frames(2);
        h
    }

    fn frame(&mut self, mut events: Vec<Event>) {
        events.insert(0, Event::ModifiersChanged(self.mods));
        let mut raw = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        if std::mem::take(&mut self.close_request) {
            let mut info = egui::ViewportInfo::default();
            info.events.push(egui::ViewportEvent::Close);
            raw.viewports.insert(egui::ViewportId::ROOT, info);
        }
        self.time += 1.0 / 60.0;
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.show_ui(ui));
        for deltas in out.textures_delta.set.values() {
            for delta in deltas {
                if delta.pos.is_none() {
                    let egui::epaint::ImageData::Color(img) = &delta.image;
                    self.canvas_image = Some(img.clone());
                }
            }
        }
        for c in &out.platform_output.commands {
            if let egui::OutputCommand::CopyText(t) = c {
                self.copied.push(t.clone());
            }
        }
        self.shape_count = out.shapes.len();
        if self.tessellate {
            let ppp = out.pixels_per_point;
            std::hint::black_box(self.ctx.tessellate(out.shapes.clone(), ppp));
        }
        out.textures_delta.clear();
        self.commands = out
            .viewport_output
            .remove(&egui::ViewportId::ROOT)
            .map(|v| v.commands)
            .unwrap_or_default();
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }

    fn screen(&self, w: Vec2) -> Pos2 {
        let s = self.app.camera.world_to_screen(w);
        self.app.canvas.origin + egui::vec2(s.x, s.y)
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.pos = pos;
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: self.mods,
            },
        ]);
    }

    fn move_to(&mut self, pos: Pos2) {
        self.pos = pos;
        self.frame(vec![Event::PointerMoved(pos)]);
    }

    /// Arrastre en mundo de `a` a `b` en varios pasos.
    fn drag_world(&mut self, a: Vec2, b: Vec2) {
        let (pa, pb) = (self.screen(a), self.screen(b));
        self.move_to(pa);
        self.button(pa, true);
        for i in 1..=6 {
            self.move_to(pa + (pb - pa) * (i as f32 / 6.0));
        }
        self.button(pb, false);
        self.frames(1);
    }

    fn click_world(&mut self, w: Vec2) {
        let p = self.screen(w);
        self.move_to(p);
        self.button(p, true);
        self.button(p, false);
        self.frames(1);
        // Separa clics para que no cuenten como doble clic.
        self.time += 1.0;
    }

    fn key(&mut self, key: egui::Key, mods: Modifiers) {
        let ev = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: mods,
        };
        let old = self.mods;
        self.mods = mods;
        self.frame(vec![ev(true)]);
        self.frame(vec![ev(false)]);
        self.mods = old;
        self.frames(1);
    }
}

fn one_rect() -> (Document, u64) {
    let mut d = Document::new();
    let id = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(100.0, 100.0, 200.0, 100.0),
        },
        Style::default(),
    );
    (d, id)
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn create_rect_by_drag_and_undo() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Rect);
    h.drag_world(Vec2::new(100.0, 100.0), Vec2::new(300.0, 200.0));
    assert_eq!(h.app.doc.shapes.len(), 1);
    let s = &h.app.doc.shapes[0];
    let b = s.bounds();
    let tol = 1.5 / h.app.camera.zoom;
    assert!(
        close(b.min.x, 100.0, tol) && close(b.max.x, 300.0, tol) && close(b.max.y, 200.0, tol),
        "{b:?}"
    );
    assert_eq!(h.app.tool, Tool::Select);
    assert_eq!(h.app.selection, vec![s.id]);
    assert_eq!(h.app.history.undo.len(), 1);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(h.app.doc.shapes.is_empty());
    assert!(h.app.selection.is_empty());
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.shapes.len(), 1);
}

#[test]
fn click_without_drag_creates_nothing() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Ellipse);
    h.click_world(Vec2::new(50.0, 50.0));
    assert!(h.app.doc.shapes.is_empty());
    assert!(!h.app.history.can_undo());
}

#[test]
fn shift_constrains_square_and_45_degrees() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Ellipse);
    h.mods = Modifiers::SHIFT;
    h.drag_world(Vec2::new(100.0, 100.0), Vec2::new(300.0, 160.0));
    let b = h.app.doc.shapes[0].bounds();
    assert!(close(b.width(), b.height(), 0.01), "{b:?}");
    h.app.set_tool(Tool::Line);
    h.drag_world(Vec2::new(100.0, 400.0), Vec2::new(300.0, 420.0));
    let ShapeKind::Line { a, b } = h.app.doc.shapes[1].kind else {
        panic!()
    };
    assert!(close(a.y, b.y, 0.01), "línea horizontal: {a:?} {b:?}");
}

#[test]
fn select_shift_click_and_clear() {
    let (mut d, a) = one_rect();
    let b = d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(400.0, 100.0, 100.0, 100.0),
        },
        Style::default(),
    );
    let mut h = Harness::new(d);
    h.click_world(Vec2::new(150.0, 150.0));
    assert_eq!(h.app.selection, vec![a]);
    h.mods = Modifiers::SHIFT;
    h.click_world(Vec2::new(450.0, 150.0));
    assert_eq!(h.app.selection, vec![a, b]);
    h.click_world(Vec2::new(150.0, 150.0));
    assert_eq!(h.app.selection, vec![b]);
    h.mods = Modifiers::NONE;
    h.click_world(Vec2::new(700.0, 500.0));
    assert!(h.app.selection.is_empty());
}

#[test]
fn move_drag_is_one_history_entry() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.drag_world(Vec2::new(150.0, 150.0), Vec2::new(200.0, 180.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    let tol = 1.5 / h.app.camera.zoom;
    assert!(
        close(b.min.x, 150.0, tol) && close(b.min.y, 130.0, tol),
        "{b:?}"
    );
    assert_eq!(h.app.history.undo.len(), 1);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(
        h.app.doc.get(id).unwrap().bounds(),
        Rect::from_xywh(100.0, 100.0, 200.0, 100.0)
    );
}

#[test]
fn resize_with_bottom_right_handle() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.click_world(Vec2::new(150.0, 150.0));
    h.drag_world(Vec2::new(300.0, 200.0), Vec2::new(400.0, 250.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    let tol = 1.5 / h.app.camera.zoom;
    assert!(
        close(b.min.x, 100.0, 0.01) && close(b.max.x, 400.0, tol) && close(b.max.y, 250.0, tol),
        "{b:?}"
    );
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn marquee_selects() {
    let (mut d, a) = one_rect();
    let b = d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(400.0, 100.0, 100.0, 100.0),
        },
        Style::default(),
    );
    let mut h = Harness::new(d);
    h.drag_world(Vec2::new(50.0, 50.0), Vec2::new(450.0, 120.0));
    assert_eq!(h.app.selection, vec![a, b]);
    assert!(
        !h.app.history.can_undo(),
        "una marquesina no modifica el documento"
    );
}

#[test]
fn pen_builds_closed_path() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Pen);
    h.click_world(Vec2::new(100.0, 100.0));
    h.click_world(Vec2::new(300.0, 100.0));
    h.drag_world(Vec2::new(200.0, 300.0), Vec2::new(260.0, 300.0)); // nodo suave
    h.click_world(Vec2::new(100.0, 100.0)); // cierra
    assert_eq!(h.app.doc.shapes.len(), 1);
    let ShapeKind::Path { nodes, closed } = &h.app.doc.shapes[0].kind else {
        panic!()
    };
    assert!(*closed);
    assert_eq!(nodes.len(), 3);
    assert!(nodes[2].c_out.is_some() && nodes[2].c_in.is_some());
    let (c_in, c_out, p) = (nodes[2].c_in.unwrap(), nodes[2].c_out.unwrap(), nodes[2].p);
    assert!(
        (c_in + c_out - p * 2.0).length() < 0.01,
        "c_in es el reflejo de c_out"
    );
    assert_eq!(h.app.tool, Tool::Select);
}

#[test]
fn pen_enter_finishes_and_escape_cancels() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Pen);
    h.click_world(Vec2::new(100.0, 100.0));
    h.key(egui::Key::Escape, Modifiers::NONE);
    assert!(h.app.canvas.pen.is_none() && h.app.doc.shapes.is_empty());
    h.click_world(Vec2::new(100.0, 100.0));
    h.click_world(Vec2::new(200.0, 150.0));
    h.key(egui::Key::Enter, Modifiers::NONE);
    let ShapeKind::Path { nodes, closed } = &h.app.doc.shapes[0].kind else {
        panic!()
    };
    assert!(!*closed && nodes.len() == 2);
}

#[test]
fn keyboard_edit_shortcuts() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.click_world(Vec2::new(150.0, 150.0));
    h.key(egui::Key::ArrowRight, Modifiers::NONE);
    h.key(egui::Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(
        h.app.doc.get(id).unwrap().bounds().min,
        Vec2::new(101.0, 110.0)
    );
    h.key(egui::Key::D, Modifiers::COMMAND);
    assert_eq!(h.app.doc.shapes.len(), 2);
    h.key(egui::Key::Delete, Modifiers::NONE);
    assert_eq!(h.app.doc.shapes.len(), 1);
    h.key(egui::Key::A, Modifiers::COMMAND);
    assert_eq!(h.app.selection, vec![id]);
    h.key(egui::Key::Escape, Modifiers::NONE);
    assert!(h.app.selection.is_empty());
    h.key(egui::Key::R, Modifiers::NONE);
    assert_eq!(h.app.tool, Tool::Rect);
    // 4 ediciones: flecha, flecha, duplicar, borrar.
    assert_eq!(h.app.history.undo.len(), 4);
}

#[test]
fn renders_only_when_needed() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    h.frames(2);
    let n = h.app.canvas.render_count;
    h.frames(5);
    assert_eq!(
        h.app.canvas.render_count, n,
        "sin cambios no se re-rasteriza"
    );
    h.key(egui::Key::A, Modifiers::COMMAND);
    h.key(egui::Key::ArrowLeft, Modifiers::NONE);
    assert!(h.app.canvas.render_count > n);
}

#[test]
fn modified_flag_and_save() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    assert!(!h.app.is_modified());
    h.key(egui::Key::A, Modifiers::COMMAND);
    h.key(egui::Key::ArrowLeft, Modifiers::NONE);
    assert!(h.app.is_modified());
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(
        !h.app.is_modified(),
        "deshacer hasta el estado guardado lo deja limpio"
    );
    let path =
        std::env::temp_dir().join(format!("trazo-ui-test-{}.trazo.json", std::process::id()));
    h.key(egui::Key::ArrowLeft, Modifiers::NONE);
    h.app.save_to(&path).unwrap();
    assert!(!h.app.is_modified());
    assert_eq!(crate::io::load(&path).unwrap(), h.app.doc);
    std::fs::remove_file(&path).ok();
}

#[test]
fn pen_double_click_finishes_open_path() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Pen);
    h.click_world(Vec2::new(100.0, 100.0));
    h.click_world(Vec2::new(200.0, 100.0));
    let p = h.screen(Vec2::new(300.0, 200.0));
    h.move_to(p);
    h.button(p, true);
    h.button(p, false);
    h.button(p, true);
    h.button(p, false);
    h.frames(1);
    assert_eq!(h.app.doc.shapes.len(), 1);
    let ShapeKind::Path { nodes, closed } = &h.app.doc.shapes[0].kind else {
        panic!()
    };
    assert!(!*closed);
    assert_eq!(
        nodes.len(),
        3,
        "el segundo clic del doble clic no añade nodo"
    );
}

#[test]
fn wheel_zoom_keeps_point_and_space_pans() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    let anchor = Vec2::new(200.0, 150.0);
    let p = h.screen(anchor);
    h.move_to(p);
    let z0 = h.app.camera.zoom;
    h.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 120.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    }]);
    h.frames(30);
    assert!(h.app.camera.zoom > z0);
    let back = h.screen(anchor);
    assert!(back.distance(p) < 0.5, "{back:?} vs {p:?}");

    // Espacio + arrastre desplaza la vista sin tocar el documento.
    let before = h.app.camera.offset;
    let space = |pressed| Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    h.frame(vec![space(true)]);
    let a = h.screen(Vec2::new(150.0, 150.0));
    h.button(a, true);
    for i in 1..=5 {
        h.move_to(a + egui::vec2(10.0 * i as f32, 0.0));
    }
    h.button(a + egui::vec2(50.0, 0.0), false);
    h.frame(vec![space(false)]);
    assert!(
        (h.app.camera.offset.x - before.x - 50.0).abs() < 1.0,
        "{:?}",
        h.app.camera.offset
    );
    assert!(!h.app.history.can_undo());
}

#[test]
fn export_dialog_flow_and_errors() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    h.key(egui::Key::E, Modifiers::COMMAND);
    assert_eq!(
        h.app.dialog.as_ref().map(|d| d.kind),
        Some(dialogs::DialogKind::ExportSvg)
    );
    // Ruta en un directorio inexistente: error visible y el diálogo sigue abierto.
    h.app.dialog.as_mut().unwrap().path = "/no/existe/trazo/x".into();
    h.frames(1);
    h.key(egui::Key::Enter, Modifiers::NONE);
    let dlg = h.app.dialog.as_ref().expect("sigue abierto");
    assert!(
        dlg.error
            .as_ref()
            .is_some_and(|e| e.contains("no se pudo escribir")),
        "{:?}",
        dlg.error
    );

    let base = std::env::temp_dir().join(format!("trazo-ui-export-{}", std::process::id()));
    h.app.dialog.as_mut().unwrap().path = base.display().to_string();
    h.frames(1);
    h.key(egui::Key::Enter, Modifiers::NONE);
    assert!(h.app.dialog.is_none());
    let svg = base.with_extension("svg");
    assert!(std::fs::read_to_string(&svg).unwrap().contains("<svg"));
    assert!(h.app.status.text.starts_with("Exportado a"));
    std::fs::remove_file(svg).ok();
}

#[test]
fn new_with_changes_asks_confirmation() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    h.key(egui::Key::A, Modifiers::COMMAND);
    h.key(egui::Key::Delete, Modifiers::NONE);
    h.key(egui::Key::N, Modifiers::COMMAND);
    assert!(matches!(
        h.app.dialog.as_ref().map(|d| d.kind),
        Some(dialogs::DialogKind::ConfirmDiscard(_))
    ));
    // Con el diálogo abierto los atajos no actúan.
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(h.app.doc.shapes.is_empty());
    h.key(egui::Key::Enter, Modifiers::NONE);
    assert!(h.app.dialog.is_none());
    assert!(!h.app.history.can_undo() && !h.app.is_modified());
}

// ------------------------------------------------------------ paneles

impl Harness {
    fn rect(&self, key: &str) -> egui::Rect {
        self.app
            .layers
            .rect_of(key)
            .unwrap_or_else(|| panic!("sin rect para {key}"))
    }

    fn click_at(&mut self, p: Pos2) {
        self.move_to(p);
        self.button(p, true);
        self.button(p, false);
        self.frames(1);
        self.time += 1.0;
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_string())]);
    }
}

fn three_shapes() -> (Document, [u64; 3]) {
    let mut d = Document::new();
    let a = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(10.0, 10.0, 50.0, 50.0),
        },
        Style::default(),
    );
    let b = d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(100.0, 10.0, 50.0, 50.0),
        },
        Style::default(),
    );
    let c = d.add(
        ShapeKind::Line {
            a: Vec2::new(0.0, 200.0),
            b: Vec2::new(100.0, 200.0),
        },
        Style::default(),
    );
    (d, [a, b, c])
}

#[test]
fn layers_rows_top_to_bottom_and_select() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    // La última forma del documento aparece arriba.
    assert!(h.rect(&format!("row:{c}")).min.y < h.rect(&format!("row:{b}")).min.y);
    assert!(h.rect(&format!("row:{b}")).min.y < h.rect(&format!("row:{a}")).min.y);
    let p = h.rect(&format!("row:{b}")).right_center() - egui::vec2(20.0, 0.0);
    h.click_at(p);
    assert_eq!(h.app.selection, vec![b]);
    h.mods = Modifiers::SHIFT;
    let p = h.rect(&format!("row:{a}")).right_center() - egui::vec2(20.0, 0.0);
    h.click_at(p);
    assert_eq!(h.app.selection, vec![b, a]);
}

#[test]
fn layers_toggle_visibility_and_lock_with_undo() {
    let (d, [a, _, _]) = three_shapes();
    let mut h = Harness::new(d);
    let eye = h.rect(&format!("eye:{a}")).center();
    h.click_at(eye);
    assert!(!h.app.doc.get(a).unwrap().visible);
    let lock = h.rect(&format!("lock:{a}")).center();
    h.click_at(lock);
    assert!(h.app.doc.get(a).unwrap().locked);
    assert_eq!(h.app.history.undo.len(), 2);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(!h.app.doc.get(a).unwrap().locked);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(h.app.doc.get(a).unwrap().visible);
}

#[test]
fn layers_rename_inline() {
    let (d, [a, _, _]) = three_shapes();
    let mut h = Harness::new(d);
    let p = h.rect(&format!("row:{a}")).right_center() - egui::vec2(30.0, 0.0);
    h.move_to(p);
    h.button(p, true);
    h.button(p, false);
    h.button(p, true);
    h.button(p, false);
    h.frames(2);
    // Selecciona todo el texto y lo sustituye.
    h.key(egui::Key::A, Modifiers::COMMAND);
    h.type_text("Fondo");
    h.key(egui::Key::Enter, Modifiers::NONE);
    assert_eq!(h.app.doc.get(a).unwrap().name, "Fondo");
    assert_eq!(h.app.history.undo.len(), 1);

    // Esc cancela.
    h.time += 1.0;
    h.move_to(p);
    h.button(p, true);
    h.button(p, false);
    h.button(p, true);
    h.button(p, false);
    h.frames(2);
    h.type_text("XYZ");
    h.key(egui::Key::Escape, Modifiers::NONE);
    assert_eq!(h.app.doc.get(a).unwrap().name, "Fondo");
}

#[test]
fn layers_z_order_buttons() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.select_only(a);
    h.frames(1);
    let front = h.rect("btn:front").center();
    h.click_at(front);
    assert_eq!(
        h.app.doc.shapes.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![b, c, a]
    );
    let down = h.rect("btn:down").center();
    h.click_at(down);
    assert_eq!(
        h.app.doc.shapes.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![b, a, c]
    );
}

#[test]
fn properties_drag_is_one_history_entry() {
    let (d, [a, _, _]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.select_only(a);
    h.frames(1);
    let x = h.rect("X").center();
    h.move_to(x);
    h.button(x, true);
    for i in 1..=8 {
        h.move_to(x + egui::vec2(5.0 * i as f32, 0.0));
    }
    h.button(x + egui::vec2(40.0, 0.0), false);
    h.frames(1);
    let bx = h.app.doc.get(a).unwrap().bounds().min.x;
    assert!(bx > 10.0, "X debía aumentar: {bx}");
    assert_eq!(h.app.history.undo.len(), 1, "un arrastre = una entrada");
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc.get(a).unwrap().bounds().min.x, 10.0);
}

#[test]
fn tab_between_fields_is_one_entry_per_field() {
    let (d, [a, _, _]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.select_only(a);
    h.frames(1);
    let x = h.rect("X").center();
    h.click_at(x);
    h.key(egui::Key::A, Modifiers::COMMAND);
    h.type_text("200");
    h.key(egui::Key::Tab, Modifiers::NONE);
    h.key(egui::Key::A, Modifiers::COMMAND);
    h.type_text("300");
    h.key(egui::Key::Enter, Modifiers::NONE);
    h.frames(2);
    let b = h.app.doc.get(a).unwrap().bounds();
    assert_eq!((b.min.x, b.min.y), (200.0, 300.0));
    assert_eq!(h.app.history.undo.len(), 2, "X e Y: dos entradas");
    h.app.undo();
    let b = h.app.doc.get(a).unwrap().bounds();
    assert_eq!(b.min.x, 200.0, "deshacer solo revierte Y");
}

// ------------------------------------------------------------ rendimiento

#[test]
fn pan_and_wheel_defer_rasterization() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    h.frames(2);
    let n0 = h.app.canvas.render_count;
    // Paneo con el botón central: ningún re-rasterizado hasta soltar.
    let a = Pos2::new(500.0, 400.0);
    let mid = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Middle,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.move_to(a);
    h.frame(vec![mid(a, true)]);
    for i in 1..=6 {
        h.move_to(a + egui::vec2(10.0 * i as f32, 5.0 * i as f32));
    }
    assert_eq!(
        h.app.canvas.render_count, n0,
        "sin rasterizar durante el paneo"
    );
    h.frame(vec![mid(a + egui::vec2(60.0, 30.0), false)]);
    h.frames(2);
    assert_eq!(
        h.app.canvas.render_count,
        n0 + 1,
        "se rasteriza una vez al soltar"
    );

    // Zoom con rueda: diferido hasta que pasan ~120 ms sin rueda.
    let n1 = h.app.canvas.render_count;
    for _ in 0..3 {
        h.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        }]);
    }
    assert_eq!(
        h.app.canvas.render_count, n1,
        "sin rasterizar mientras gira la rueda"
    );
    h.frames(20);
    assert_eq!(h.app.canvas.render_count, n1 + 1);
}

#[test]
fn move_uses_layer_cache_and_matches_full_render() {
    let mut d = Document::new();
    for i in 0..5 {
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(50.0 + i as f32 * 40.0, 100.0, 60.0, 60.0),
            },
            Style::default(),
        );
    }
    let target = d.shapes[2].id;
    let mut h = Harness::new(d);
    h.click_world(Vec2::new(135.0, 150.0)); // rect índice 2 (encima del 1)
    assert_eq!(h.app.selection, vec![target]);
    let (pa, pb) = (
        h.screen(Vec2::new(135.0, 150.0)),
        h.screen(Vec2::new(135.0, 300.0)),
    );
    h.button(pa, true);
    for i in 1..=4 {
        h.move_to(pa + (pb - pa) * (i as f32 / 4.0));
    }
    let cache = h
        .app
        .canvas
        .layer_cache
        .as_ref()
        .expect("caché de capas durante el gesto");
    assert_eq!(cache.split, 2);
    // El pixmap compuesto es idéntico al render completo.
    let key = h.app.canvas.key.clone().unwrap();
    let cam = Camera {
        offset: Vec2::new(key.offset.0, key.offset.1),
        zoom: key.zoom,
    };
    let full = crate::render::render_document(&h.app.doc, &cam, key.size.0, key.size.1, true);
    let composed = canvas::rasterize_for_test(&mut h.app, &cam, &key);
    // Componer la capa superior (source-over) solo difiere por redondeo de 8 bits.
    let max_diff = composed
        .data()
        .iter()
        .zip(full.data())
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(max_diff <= 2, "diferencia máxima {max_diff}");
    h.button(pb, false);
    h.frames(1);
    assert_eq!(h.app.history.undo.len(), 1);
    // Tras soltar y un frame más, la textura es idéntica al render completo y la
    // caché de capas se ha liberado.
    assert!(h.app.canvas.layer_cache.is_none());
    let key = h.app.canvas.key.clone().expect("clave tras re-rasterizar");
    let cam = Camera {
        offset: Vec2::new(key.offset.0, key.offset.1),
        zoom: key.zoom,
    };
    let full = crate::render::render_document(&h.app.doc, &cam, key.size.0, key.size.1, true);
    let img = h.canvas_image.as_ref().expect("textura subida");
    let uploaded: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
    assert_eq!(uploaded.as_slice(), full.data());
}

#[test]
fn resize_ignores_hidden_selected_shapes() {
    let (mut d, a) = one_rect();
    let hidden = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(500.0, 400.0, 50.0, 50.0),
        },
        Style::default(),
    );
    d.get_mut(hidden).unwrap().visible = false;
    let mut h = Harness::new(d);
    h.app.selection = vec![a, hidden];
    h.frames(1);
    h.drag_world(Vec2::new(300.0, 200.0), Vec2::new(400.0, 250.0));
    assert_eq!(
        h.app.doc.get(hidden).unwrap().bounds(),
        Rect::from_xywh(500.0, 400.0, 50.0, 50.0)
    );
    assert!(h.app.doc.get(a).unwrap().bounds().max.x > 390.0);
    h.drag_world(Vec2::new(150.0, 150.0), Vec2::new(170.0, 150.0));
    assert_eq!(
        h.app.doc.get(hidden).unwrap().bounds(),
        Rect::from_xywh(500.0, 400.0, 50.0, 50.0),
        "mover tampoco la toca"
    );
}

#[test]
fn close_with_changes_asks_confirmation() {
    use egui::ViewportCommand as Cmd;
    let has = |h: &Harness, c: &Cmd| h.commands.iter().any(|x| x == c);
    // Sin cambios: el cierre no se cancela.
    let (d, a) = one_rect();
    let mut h = Harness::new(d);
    h.close_request = true;
    h.frames(1);
    assert!(!has(&h, &Cmd::CancelClose));
    assert!(h.app.dialog.is_none());
    // Con cambios: se cancela y aparece la confirmación; Cancelar mantiene abierto.
    h.app.select_only(a);
    h.key(egui::Key::Delete, Modifiers::NONE);
    h.close_request = true;
    h.frames(1);
    assert!(has(&h, &Cmd::CancelClose));
    assert!(matches!(
        h.app.dialog.as_ref().map(|d| d.kind),
        Some(dialogs::DialogKind::ConfirmDiscard(
            dialogs::AfterDiscard::Close
        ))
    ));
    h.key(egui::Key::Escape, Modifiers::NONE);
    assert!(h.app.dialog.is_none());
    // Otra vez, y ahora se acepta: se envía Close y ya no se cancela.
    h.close_request = true;
    h.frames(1);
    assert!(h.app.dialog.is_some());
    h.frame(vec![Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(has(&h, &Cmd::Close), "{:?}", h.commands);
    h.close_request = true;
    h.frames(1);
    assert!(!has(&h, &Cmd::CancelClose));
}

fn group_of(h: &Harness, id: u64) -> Option<u64> {
    h.app.doc.get(id).unwrap().group
}

#[test]
fn ctrl_g_groups_and_undo_redo_is_one_entry() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    h.key(egui::Key::G, Modifiers::COMMAND);
    let g = group_of(&h, a).expect("Ctrl+G agrupa");
    assert_eq!(group_of(&h, b), Some(g));
    assert_eq!(group_of(&h, c), None);
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.status.text, "Agrupadas 2 formas");
    // Ya agrupadas del todo: Ctrl+G no vuelve a hacer nada.
    h.key(egui::Key::G, Modifiers::COMMAND);
    assert_eq!(h.app.history.undo.len(), 1);
    // Una sola entrada para deshacer y rehacer.
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!((group_of(&h, a), group_of(&h, b)), (None, None));
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(group_of(&h, a), Some(g));
    // Ctrl+Shift+G desagrupa, también en una sola entrada.
    h.key(egui::Key::G, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!((group_of(&h, a), group_of(&h, b)), (None, None));
    assert_eq!(h.app.history.undo.len(), 2);
    assert_eq!(h.app.status.text, "Grupo deshecho");
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(group_of(&h, a), Some(g));
}

#[test]
fn group_needs_two_shapes_in_ui() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    assert!(!h.app.can_group() && !h.app.can_ungroup());
    h.key(egui::Key::G, Modifiers::COMMAND);
    assert_eq!(group_of(&h, a), None);
    assert!(h.app.history.undo.is_empty());
}

#[test]
fn click_on_member_selects_whole_group_and_drag_moves_it() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    h.key(egui::Key::G, Modifiers::COMMAND);
    h.key(egui::Key::Escape, Modifiers::NONE);
    assert!(h.app.selection.is_empty());
    // Clic en el rectángulo `a`: se selecciona el grupo entero.
    h.click_world(Vec2::new(35.0, 35.0));
    let mut sel = h.app.selection.clone();
    sel.sort();
    assert_eq!(sel, vec![a, b]);
    // Clic en una forma suelta: solo ella.
    h.click_world(Vec2::new(50.0, 200.0));
    assert_eq!(h.app.selection, vec![c]);
    // Arrastre de un miembro sin selección previa: mueve el grupo en una entrada.
    h.key(egui::Key::Escape, Modifiers::NONE);
    let before = h.app.history.undo.len();
    h.drag_world(Vec2::new(35.0, 35.0), Vec2::new(65.0, 55.0));
    assert_eq!(h.app.history.undo.len(), before + 1);
    let tol = 1.5 / h.app.camera.zoom;
    let (ba, bb) = (
        h.app.doc.get(a).unwrap().bounds(),
        h.app.doc.get(b).unwrap().bounds(),
    );
    assert!(
        close(ba.min.x, 40.0, tol) && close(ba.min.y, 30.0, tol),
        "{ba:?}"
    );
    assert!(
        close(bb.min.x, 130.0, tol) && close(bb.min.y, 30.0, tol),
        "{bb:?}"
    );
    assert_eq!(
        h.app.doc.get(c).unwrap().bounds().min,
        Vec2::new(0.0, 200.0),
        "la forma suelta no se mueve"
    );
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(
        h.app.doc.get(b).unwrap().bounds().min,
        Vec2::new(100.0, 10.0)
    );
}

#[test]
fn marquee_selects_whole_group_and_layers_pick_single_member() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    h.key(egui::Key::G, Modifiers::COMMAND);
    h.key(egui::Key::Escape, Modifiers::NONE);
    // Marquesina que solo toca a `a`: entra el grupo completo, no `c`.
    h.drag_world(Vec2::new(-5.0, 0.0), Vec2::new(30.0, 30.0));
    let mut sel = h.app.selection.clone();
    sel.sort();
    assert_eq!(sel, vec![a, b]);
    assert!(!h.app.selection.contains(&c));
    // Desde Capas se puede elegir un miembro suelto.
    let row = h.app.layers.rect_of(&format!("row:{b}")).unwrap();
    h.button(row.center(), true);
    h.button(row.center(), false);
    h.frames(1);
    assert_eq!(h.app.selection, vec![b]);
    assert_eq!(group_of(&h, b), group_of(&h, a));
}

#[test]
fn edit_menu_group_entries_follow_selection() {
    let (d, [a, b, _]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    assert!(h.app.can_group() && !h.app.can_ungroup());
    h.app.run_action(Action::Group);
    assert!(!h.app.can_group() && h.app.can_ungroup());
    h.app.run_action(Action::Ungroup);
    assert!(h.app.can_group() && !h.app.can_ungroup());
}

#[test]
fn can_group_ignores_duplicate_ids_in_selection() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, a];
    assert!(!h.app.can_group());
}

fn ev_frame(h: &mut Harness, ev: Event) {
    h.frame(vec![ev]);
    h.frames(1);
}

#[test]
fn copy_paste_creates_shifted_copies_with_one_entry_each() {
    let (d, [a, b, _]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    ev_frame(&mut h, Event::Copy);
    assert_eq!(h.app.doc.shapes.len(), 3);
    assert!(h.app.history.undo.is_empty(), "copiar no toca el historial");
    assert_eq!(h.app.status.text, "Copiadas 2 formas");
    // Copiar siempre escribe el SVG con copy_text (para que Ctrl+V llegue).
    assert_eq!(h.copied.len(), 1);
    assert!(h.copied[0].contains("<svg"));
    ev_frame(&mut h, Event::Paste("x".into()));
    assert_eq!(h.app.doc.shapes.len(), 5);
    let new = h.app.selection.clone();
    assert_eq!(new.len(), 2);
    assert!(!new.contains(&a) && !new.contains(&b));
    assert_eq!(
        h.app.doc.get(new[0]).unwrap().bounds().min,
        Vec2::new(20.0, 20.0)
    );
    assert_eq!(h.app.history.undo.len(), 1);
    // Segundo pegado: desplazado otra vez.
    ev_frame(&mut h, Event::Paste("x".into()));
    let second = h.app.selection.clone();
    assert_eq!(
        h.app.doc.get(second[0]).unwrap().bounds().min,
        Vec2::new(30.0, 30.0)
    );
    assert_eq!(h.app.history.undo.len(), 2);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc.shapes.len(), 3);
}

#[test]
fn paste_in_place_twice_gives_identical_copies_one_entry_each() {
    let (d, [a, b, _]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    let orig: Vec<_> = [a, b]
        .iter()
        .map(|id| h.app.doc.get(*id).unwrap().kind.clone())
        .collect();
    ev_frame(&mut h, Event::Copy);
    // Ctrl+Mayús+V llega como Event::Key (no como Event::Paste).
    h.key(egui::Key::V, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.shapes.len(), 5);
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.status.text, "Pegadas 2 formas en su sitio");
    h.key(egui::Key::V, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.shapes.len(), 7);
    assert_eq!(h.app.history.undo.len(), 2);
    for copy in 0..2 {
        for (k, kind) in orig.iter().enumerate() {
            assert_eq!(&h.app.doc.shapes[3 + copy * 2 + k].kind, kind);
        }
    }
    assert_eq!(h.app.selection.len(), 2);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc.shapes.len(), 5);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc.shapes.len(), 3);
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.shapes.len(), 5);
}

#[test]
fn paste_in_place_empty_clipboard_and_menu_state() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.key(egui::Key::V, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.shapes.len(), 3);
    assert!(h.app.history.undo.is_empty());
    assert_eq!(h.app.status.text, "El portapapeles de Trazo está vacío");
    h.app.selection = vec![a];
    h.app.run_action(Action::Copy);
    h.app.run_action(Action::PasteInPlace);
    assert_eq!(h.app.doc.shapes.len(), 4);
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn paste_in_place_shortcut_ignored_with_text_field_focus() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    ev_frame(&mut h, Event::Copy);
    h.app.layers.renaming = Some((a, "x".to_string()));
    h.app.layers.focus_pending = true;
    h.frames(4);
    assert!(h.ctx.egui_wants_keyboard_input());
    h.key(egui::Key::V, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.shapes.len(), 3);
    assert!(h.app.history.undo.is_empty());
}

#[test]
fn cut_is_one_entry_and_undo_restores() {
    let (d, [a, b, _]) = three_shapes();
    let mut h = Harness::new(d);
    let before = h.app.doc.clone();
    h.app.selection = vec![a, b];
    ev_frame(&mut h, Event::Cut);
    assert_eq!(h.app.doc.shapes.len(), 1);
    assert_eq!(h.app.history.undo.len(), 1);
    assert!(h.copied.last().is_some_and(|t| t.contains("<svg")));
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc, before);
    // Cortar y pegar: el sitio está libre, misma posición.
    h.app.selection = vec![a];
    ev_frame(&mut h, Event::Cut);
    ev_frame(&mut h, Event::Paste("x".into()));
    let n = h.app.selection[0];
    assert_eq!(
        h.app.doc.get(n).unwrap().bounds(),
        before.get(a).unwrap().bounds()
    );
}

#[test]
fn paste_with_empty_clipboard_does_nothing() {
    let (d, _) = three_shapes();
    let mut h = Harness::new(d);
    ev_frame(&mut h, Event::Paste("x".into()));
    assert_eq!(h.app.doc.shapes.len(), 3);
    assert!(h.app.history.undo.is_empty());
    assert_eq!(h.app.status.text, "El portapapeles de Trazo está vacío");
}

#[test]
fn clipboard_events_ignored_with_text_field_focus() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    ev_frame(&mut h, Event::Copy);
    // Foco en un campo de texto (renombrar una capa): Pegar no crea formas.
    h.app.layers.renaming = Some((a, "x".to_string()));
    h.app.layers.focus_pending = true;
    h.frames(4);
    assert!(h.ctx.egui_wants_keyboard_input());
    ev_frame(&mut h, Event::Paste("hola".into()));
    ev_frame(&mut h, Event::Cut);
    assert_eq!(
        h.app.doc.shapes.len(),
        3,
        "el campo de texto se queda los eventos"
    );
    assert_eq!(h.app.clipboard.len(), 1);
}

#[test]
fn edit_menu_clipboard_entries_follow_state() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.run_action(Action::Paste);
    assert!(h.app.doc.shapes.len() == 3);
    h.app.selection = vec![a];
    h.app.run_action(Action::Copy);
    h.app.run_action(Action::Paste);
    assert_eq!(h.app.doc.shapes.len(), 4);
    assert!(h.app.history.undo.len() == 1);
}

#[test]
fn copy_of_only_hidden_shapes_sends_no_empty_svg() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    ev_frame(&mut h, Event::Copy);
    assert_eq!(h.copied.len(), 1);
    h.app.doc.get_mut(a).unwrap().visible = false;
    h.app.selection = vec![a];
    ev_frame(&mut h, Event::Copy);
    assert_eq!(h.copied.len(), 1, "no se envía un SVG vacío");
    // El portapapeles interno sí guarda la forma: el menú Pegar sigue funcionando.
    assert_eq!(h.app.clipboard.len(), 1);
    h.app.run_action(Action::Paste);
    assert_eq!(h.app.doc.shapes.len(), 4);
}

fn row_of_rects(n: usize) -> (Document, Vec<u64>) {
    let mut d = Document::new();
    let ids = (0..n)
        .map(|i| {
            d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(i as f32 * 40.0, (i * i) as f32 * 7.0, 20.0, 20.0),
                },
                Style::default(),
            )
        })
        .collect();
    (d, ids)
}

#[test]
fn align_is_one_history_entry_and_undoes() {
    let (d, ids) = row_of_rects(3);
    let mut h = Harness::new(d);
    h.app.selection = ids.clone();
    let before = h.app.doc.clone();
    h.app.run_action(Action::Align(ops::Align::Top));
    h.frames(2);
    assert!(h.app.doc.shapes.iter().all(|s| s.bounds().min.y == 0.0));
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.status.text, "Alineado arriba");
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc, before);
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(h.app.doc.shapes.iter().all(|s| s.bounds().min.y == 0.0));
    // Repetir sin cambios no añade entradas.
    h.app.run_action(Action::Align(ops::Align::Top));
    assert_eq!(h.app.history.undo.len(), 1);
    assert!(h.app.status.text.starts_with("Ya estaban alineadas"));
}

#[test]
fn distribute_one_entry_and_disabled_with_two_units() {
    let (mut d, ids) = row_of_rects(3);
    d.get_mut(ids[1]).unwrap().kind = ShapeKind::Rect {
        rect: Rect::from_xywh(30.0, 0.0, 20.0, 20.0),
    };
    let mut h = Harness::new(d);
    h.app.selection = vec![ids[0], ids[1]];
    assert!(h.app.can_align() && !h.app.can_distribute());
    h.app.run_action(Action::Distribute(ops::Axis::Horizontal));
    assert!(
        h.app.history.undo.is_empty(),
        "deshabilitada con 2 unidades"
    );
    h.app.selection = ids.clone();
    assert!(h.app.can_distribute());
    h.app.run_action(Action::Distribute(ops::Axis::Horizontal));
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.doc.get(ids[1]).unwrap().bounds().min.x, 40.0);
    assert_eq!(h.app.status.text, "Distribuido horizontalmente");
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc.get(ids[1]).unwrap().bounds().min.x, 30.0);
    // Un grupo seleccionado entero cuenta como una unidad.
    h.app.selection = ids.clone();
    h.app.run_action(Action::Group);
    assert!(!h.app.can_align());
}

#[test]
fn flip_shortcuts_are_one_entry_each_and_undo() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b];
    let before = h.app.doc.clone();
    let b0 = ops::selection_bounds(&h.app.doc, &[a, b]).unwrap();
    h.key(egui::Key::H, Modifiers::SHIFT);
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.status.text, "Volteado en horizontal");
    // Rectángulo (10..60) y elipse (100..150): intercambian lados (suma 160).
    assert_eq!(h.app.doc.get(a).unwrap().bounds().min.x, 100.0);
    assert_eq!(h.app.doc.get(b).unwrap().bounds().min.x, 10.0);
    assert_eq!(ops::selection_bounds(&h.app.doc, &[a, b]).unwrap(), b0);
    // Rectángulo y elipse comparten y; con la línea (y 200) sí cambia algo.
    h.app.selection = vec![a, c];
    h.key(egui::Key::V, Modifiers::SHIFT);
    assert_eq!(h.app.history.undo.len(), 2);
    assert_eq!(h.app.status.text, "Volteado en vertical");
    assert_eq!(h.app.tool, Tool::Select);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc, before);
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.get(a).unwrap().bounds().min.x, 100.0);
}

#[test]
fn flip_menu_action_twice_returns_original() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a, b, c];
    let before = h.app.doc.clone();
    h.app.run_action(Action::Flip(ops::Axis::Vertical));
    h.app.run_action(Action::Flip(ops::Axis::Vertical));
    assert_eq!(h.app.doc, before);
    assert_eq!(h.app.history.undo.len(), 2);
}

#[test]
fn flip_leaves_locked_shapes_untouched_and_needs_an_unlocked_one() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.doc.get_mut(b).unwrap().locked = true;
    h.app.selection = vec![b];
    assert!(!h.app.can_flip());
    h.app.run_action(Action::Flip(ops::Axis::Horizontal));
    assert!(h.app.history.undo.is_empty());
    h.app.selection = vec![a, b, c];
    assert!(h.app.can_flip());
    let locked_before = h.app.doc.get(b).unwrap().clone();
    h.key(egui::Key::H, Modifiers::SHIFT);
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(*h.app.doc.get(b).unwrap(), locked_before);
    assert_eq!(h.app.doc.get(a).unwrap().bounds().min.x, 40.0);
    h.app.selection.clear();
    assert!(!h.app.can_flip());
    h.key(egui::Key::H, Modifiers::SHIFT);
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn flip_shortcuts_ignored_with_text_field_focus_and_dont_switch_tools() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    h.app.layers.renaming = Some((a, "x".to_string()));
    h.app.layers.focus_pending = true;
    h.frames(4);
    assert!(h.ctx.egui_wants_keyboard_input());
    let before = h.app.doc.clone();
    h.key(egui::Key::H, Modifiers::SHIFT);
    h.key(egui::Key::V, Modifiers::SHIFT);
    assert_eq!(h.app.doc, before);
    assert!(h.app.history.undo.is_empty());
}

fn has_row(h: &Harness, id: u64) -> bool {
    h.app.layers.rect_of(&format!("row:{id}")).is_some()
}

fn focus_search(h: &mut Harness) {
    let p = h.rect("search").center();
    h.click_at(p);
    h.frames(2);
    assert!(h.ctx.egui_wants_keyboard_input());
}

#[test]
fn layer_search_filters_rows_case_insensitively_without_touching_document() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    let before = h.app.doc.clone();
    assert!(h.app.layers.rect_of("search:clear").is_none());
    focus_search(&mut h);
    h.type_text("ELIP");
    h.frames(2);
    assert_eq!(h.app.layers.filter, "ELIP");
    assert!(has_row(&h, b) && !has_row(&h, a) && !has_row(&h, c));
    assert!(h.app.layers.rect_of("search:clear").is_some());
    // Subcadena con tilde y minúsculas.
    h.app.layers.filter = "ángulo".into();
    h.frames(2);
    assert!(has_row(&h, a) && !has_row(&h, b) && !has_row(&h, c));
    // Sin coincidencias: ninguna fila y el mensaje; la selección no cambia.
    h.app.layers.filter = "zzz".into();
    h.frames(2);
    assert!(!has_row(&h, a) && !has_row(&h, b) && !has_row(&h, c));
    assert_eq!(h.app.selection, vec![a]);
    assert_eq!(h.app.doc, before);
    assert!(h.app.history.undo.is_empty());
}

#[test]
fn layer_search_clear_button_restores_the_list() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.layers.filter = "elip".into();
    h.frames(2);
    assert!(!has_row(&h, a));
    let p = h.rect("search:clear").center();
    h.click_at(p);
    h.frames(2);
    assert!(h.app.layers.filter.is_empty());
    assert!(has_row(&h, a) && has_row(&h, b) && has_row(&h, c));
    assert!(h.app.layers.rect_of("search:clear").is_none());
}

#[test]
fn layer_search_filtered_rows_still_select_and_keep_order() {
    let mut d = Document::new();
    let ids: Vec<u64> = (0..4)
        .map(|i| {
            let id = d.add(
                ShapeKind::Rect {
                    rect: Rect::from_xywh(i as f32 * 10.0, 0.0, 5.0, 5.0),
                },
                Style::default(),
            );
            d.get_mut(id).unwrap().name = if i % 2 == 0 { "Luna" } else { "Sol" }.into();
            id
        })
        .collect();
    let mut h = Harness::new(d);
    h.app.layers.filter = "luna".into();
    h.frames(2);
    // De arriba abajo: la forma 2 antes que la 0.
    assert!(h.rect(&format!("row:{}", ids[2])).min.y < h.rect(&format!("row:{}", ids[0])).min.y);
    let p = h.rect(&format!("row:{}", ids[0])).right_center() - egui::vec2(20.0, 0.0);
    h.click_at(p);
    assert_eq!(h.app.selection, vec![ids[0]]);
}

#[test]
fn layer_search_is_virtualized_with_many_shapes() {
    let mut d = Document::new();
    for i in 0..600 {
        let id = d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(i as f32, 0.0, 5.0, 5.0),
            },
            Style::default(),
        );
        d.get_mut(id).unwrap().name = format!("Capa {i}");
    }
    let mut h = Harness::new(d);
    h.app.layers.filter = "capa 5".into();
    h.frames(2);
    let rows = h
        .app
        .layers
        .rects
        .iter()
        .filter(|(k, _)| k.starts_with("row:"))
        .count();
    // «Capa 5», «Capa 50»–«Capa 59» y «Capa 500»–«Capa 599» = 111 coincidencias,
    // pero solo se maquetan las filas visibles.
    assert!(rows > 0 && rows < 40, "{rows}");
}

#[test]
fn shortcuts_ignored_while_search_field_has_focus() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.selection = vec![a];
    focus_search(&mut h);
    let before = h.app.doc.clone();
    h.type_text("h");
    h.key(egui::Key::H, Modifiers::SHIFT);
    h.key(egui::Key::Delete, Modifiers::NONE);
    h.key(egui::Key::V, Modifiers::COMMAND | Modifiers::SHIFT);
    h.key(egui::Key::R, Modifiers::NONE);
    assert_eq!(h.app.doc, before);
    assert!(h.app.history.undo.is_empty());
    assert_eq!(h.app.tool, Tool::Select);
    assert!(h.app.selection.contains(&a));
}

// ------------------------------------------------------------------ rotación

/// Posición en pantalla del tirador de giro de la selección `ids`.
fn rotate_handle(h: &Harness, ids: &[u64]) -> Pos2 {
    let b = ops::movable_bounds(&h.app.doc, ids).unwrap();
    h.screen(Vec2::new(b.center().x, b.min.y)) - egui::vec2(0.0, 24.0)
}

/// Arrastra el tirador hasta `to` en 6 pasos y suelta.
fn drag_rotate(h: &mut Harness, from: Pos2, to: Pos2) {
    h.move_to(from);
    h.button(from, true);
    for i in 1..=6 {
        h.move_to(from + (to - from) * (i as f32 / 6.0));
    }
    h.button(to, false);
    h.frames(1);
}

#[test]
fn rotate_handle_drag_90_swaps_size_one_entry_and_undoes() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.app.selection = vec![id];
    h.frames(2);
    let before = h.app.doc.clone();
    let from = rotate_handle(&h, &[id]);
    // Centro (200, 150) del rectángulo; a su derecha = 90° a derechas.
    let to = h.screen(Vec2::new(300.0, 150.0));
    h.move_to(from);
    h.button(from, true);
    for i in 1..=6 {
        h.move_to(from + (to - from) * (i as f32 / 6.0));
    }
    // Durante el giro se usa la caché de capas, como mover y escalar.
    assert!(h.app.canvas.layer_cache.is_some());
    h.button(to, false);
    h.frames(2);
    assert!(h.app.canvas.layer_cache.is_none());
    let s = h.app.doc.get(id).unwrap();
    assert!(matches!(s.kind, ShapeKind::Rect { .. }));
    let b = s.bounds();
    assert!(
        close(b.width(), 100.0, 0.01) && close(b.height(), 200.0, 0.01),
        "{b:?}"
    );
    assert!(close(b.center().x, 200.0, 0.01) && close(b.center().y, 150.0, 0.01));
    assert_eq!(h.app.history.undo.len(), 1);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc, before);
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(close(
        h.app.doc.get(id).unwrap().bounds().width(),
        100.0,
        0.01
    ));
}

#[test]
fn rotate_handle_free_drag_converts_to_path_and_returns_to_rect_on_undo() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.app.selection = vec![id];
    h.frames(2);
    let from = rotate_handle(&h, &[id]);
    let c = h.screen(Vec2::new(200.0, 150.0));
    let r = from.distance(c);
    let a = 40f32.to_radians();
    let to = c + egui::vec2(r * a.sin(), -r * a.cos());
    drag_rotate(&mut h, from, to);
    assert!(matches!(
        h.app.doc.get(id).unwrap().kind,
        ShapeKind::Path { closed: true, .. }
    ));
    assert_eq!(h.app.history.undo.len(), 1);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(matches!(
        h.app.doc.get(id).unwrap().kind,
        ShapeKind::Rect { .. }
    ));
}

#[test]
fn rotate_handle_shift_snaps_to_15_degrees() {
    let (d, id) = one_rect();
    let original = d.clone();
    let mut h = Harness::new(d);
    h.app.selection = vec![id];
    h.frames(2);
    let from = rotate_handle(&h, &[id]);
    let c = h.screen(Vec2::new(200.0, 150.0));
    let r = from.distance(c);
    let a = 20f32.to_radians();
    let to = c + egui::vec2(r * a.sin(), -r * a.cos());
    h.mods = Modifiers::SHIFT;
    drag_rotate(&mut h, from, to);
    h.mods = Modifiers::NONE;
    let mut expected = original;
    ops::rotate(
        &mut expected,
        &[id],
        Vec2::new(200.0, 150.0),
        15f32.to_radians(),
    );
    let (got, want) = (
        h.app.doc.get(id).unwrap().kind.all_points(),
        expected.get(id).unwrap().kind.all_points(),
    );
    for (p, q) in got.iter().zip(&want) {
        assert!(p.distance(*q) < 0.05, "{p:?} {q:?}");
    }
}

#[test]
fn rotate_handle_leaves_locked_shapes_untouched() {
    let (d, [a, b, _]) = three_shapes();
    let mut h = Harness::new(d);
    h.app.doc.get_mut(b).unwrap().locked = true;
    h.app.selection = vec![a, b];
    h.frames(2);
    let locked_before = h.app.doc.get(b).unwrap().clone();
    let from = rotate_handle(&h, &[a]);
    let c = h.screen(ops::movable_bounds(&h.app.doc, &[a]).unwrap().center());
    let (r, ang) = (from.distance(c), 30f32.to_radians());
    let to = c + egui::vec2(r * ang.sin(), -r * ang.cos());
    drag_rotate(&mut h, from, to);
    assert_eq!(*h.app.doc.get(b).unwrap(), locked_before);
    assert!(matches!(
        h.app.doc.get(a).unwrap().kind,
        ShapeKind::Path { .. }
    ));
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn rotate90_shortcuts_menu_actions_and_undo() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.app.selection = vec![id];
    let before = h.app.doc.clone();
    h.key(egui::Key::R, Modifiers::COMMAND);
    assert_eq!(h.app.status.text, "Girado 90° a la derecha");
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(close(b.width(), 100.0, 0.01) && close(b.height(), 200.0, 0.01));
    assert_eq!(h.app.history.undo.len(), 1);
    h.key(egui::Key::R, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.status.text, "Girado 90° a la izquierda");
    assert_eq!(h.app.history.undo.len(), 2);
    for (p, q) in h
        .app
        .doc
        .get(id)
        .unwrap()
        .kind
        .all_points()
        .iter()
        .zip(before.get(id).unwrap().kind.all_points())
    {
        assert!(p.distance(q) < 1e-3);
    }
    // Cuatro giros a la derecha = identidad (con tolerancia), cuatro entradas.
    for _ in 0..4 {
        h.app.run_action(Action::Rotate90(true));
    }
    assert_eq!(h.app.history.undo.len(), 6);
    for (p, q) in h
        .app
        .doc
        .get(id)
        .unwrap()
        .kind
        .all_points()
        .iter()
        .zip(before.get(id).unwrap().kind.all_points())
    {
        assert!(p.distance(q) < 1e-3);
    }
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.history.undo.len(), 5);
}

#[test]
fn rotate90_ignores_locked_and_empty_selection_and_text_focus() {
    let (d, [a, ..]) = three_shapes();
    let mut h = Harness::new(d);
    let before = h.app.doc.clone();
    h.app.run_action(Action::Rotate90(true));
    assert!(h.app.history.undo.is_empty());
    h.app.doc.get_mut(a).unwrap().locked = true;
    h.app.selection = vec![a];
    assert!(!h.app.can_rotate());
    h.app.run_action(Action::Rotate90(true));
    assert!(h.app.history.undo.is_empty());
    h.app.doc.get_mut(a).unwrap().locked = false;
    // Solo oculta: tampoco se gira (D12.4).
    h.app.doc.get_mut(a).unwrap().visible = false;
    assert!(!h.app.can_rotate());
    h.app.run_action(Action::Rotate90(false));
    assert!(h.app.history.undo.is_empty());
    h.app.doc.get_mut(a).unwrap().visible = true;
    assert!(h.app.can_rotate());
    h.app.selection = vec![a];
    h.app.layers.renaming = Some((a, "x".to_string()));
    h.app.layers.focus_pending = true;
    h.frames(4);
    h.key(egui::Key::R, Modifiers::COMMAND);
    h.key(egui::Key::R, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc, before);
    assert!(h.app.history.undo.is_empty());
}

#[test]
fn rotate_handle_does_not_rerasterize_with_1000_shapes() {
    let mut d = Document::new();
    for i in 0..1000 {
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh((i % 40) as f32 * 18.0, (i / 40) as f32 * 18.0, 14.0, 14.0),
            },
            Style::default(),
        );
    }
    let target = d.shapes[500].id;
    let mut h = Harness::new(d);
    h.app.selection = vec![target];
    h.frames(3);
    let n = h.app.canvas.render_count;
    // El tirador y el contorno son solo trazos del Painter: sin gesto, sin raster.
    h.frames(10);
    h.move_to(Pos2::new(600.0, 300.0));
    h.frames(5);
    assert_eq!(h.app.canvas.render_count, n);
    // Mover con la selección (y su tirador): una rasterización por frame con
    // movimiento y siempre con la caché de capas (solo se redibuja la selección).
    let b = h.app.doc.get(target).unwrap().bounds().center();
    let (pa, pb) = (h.screen(b), h.screen(b + Vec2::new(0.0, 60.0)));
    h.move_to(pa);
    h.button(pa, true);
    let n0 = h.app.canvas.render_count;
    for i in 1..=5 {
        h.move_to(pa + (pb - pa) * (i as f32 / 5.0));
        assert!(h.app.canvas.layer_cache.is_some());
    }
    assert!(h.app.canvas.render_count - n0 <= 5);
    h.button(pb, false);
    h.frames(2);
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn flip_ignores_hidden_shapes_and_needs_a_visible_one() {
    let (d, [a, b, c]) = three_shapes();
    let mut h = Harness::new(d);
    // La oculta sobresale por la izquierda del bbox de las visibles (0..150).
    h.app.doc.get_mut(a).unwrap().kind = ShapeKind::Rect {
        rect: Rect::from_xywh(-200.0, 10.0, 50.0, 50.0),
    };
    h.app.doc.get_mut(a).unwrap().visible = false;
    h.app.selection = vec![a];
    assert!(!h.app.can_flip());
    h.app.run_action(Action::Flip(ops::Axis::Horizontal));
    h.key(egui::Key::H, Modifiers::SHIFT);
    assert!(h.app.history.undo.is_empty());
    // Mezcla: la oculta no se mueve ni cuenta para el centro (b: x 100..150, c: 0..100).
    h.app.selection = vec![a, b, c];
    assert!(h.app.can_flip());
    let hidden_before = h.app.doc.get(a).unwrap().clone();
    h.app.run_action(Action::Flip(ops::Axis::Horizontal));
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(*h.app.doc.get(a).unwrap(), hidden_before);
    // Centro de 0..150 (sin contar la oculta): la elipse pasa a 0..50; si la oculta
    // contara (bbox -200..150) pasaría a -200..-150.
    assert_eq!(h.app.doc.get(b).unwrap().bounds().min.x, 0.0);
}

// ----------------------------------------------------------- rejilla y ajuste

fn snapped(v: f32) -> bool {
    (v - (v / 10.0).round() * 10.0).abs() < 0.05
}

#[test]
fn grid_defaults_and_toggle_actions_and_shortcuts() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    assert_eq!(
        h.app.grid,
        GridSettings {
            visible: false,
            size: 10.0,
            snap_grid: false,
            snap_guides: false,
            rulers: false
        }
    );
    h.key(egui::Key::J, Modifiers::COMMAND);
    assert!(h.app.grid.visible && !h.app.grid.snap_grid);
    assert_eq!(h.app.status.text, "Rejilla visible");
    h.key(egui::Key::J, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(h.app.grid.snap_grid);
    assert_eq!(h.app.status.text, "Ajuste a la rejilla activado");
    h.app.run_action(Action::ToggleGrid);
    h.app.run_action(Action::ToggleSnapGrid);
    assert!(!h.app.grid.visible && !h.app.grid.snap_grid);
    // Preferencias: ni historial ni documento modificado.
    assert!(h.app.history.undo.is_empty());
    assert!(!h.app.is_modified());
}

#[test]
fn grid_shortcuts_ignored_with_text_field_focus() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.app.layers.renaming = Some((id, "x".to_string()));
    h.app.layers.focus_pending = true;
    h.frames(4);
    h.key(egui::Key::J, Modifiers::COMMAND);
    h.key(egui::Key::J, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(!h.app.grid.visible && !h.app.grid.snap_grid);
}

#[test]
fn grid_toggle_and_hover_do_not_rerasterize_and_exports_ignore_it() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    h.frames(2);
    let n = h.app.canvas.render_count;
    let svg0 = crate::export_svg::to_svg(&h.app.doc);
    let png0 = crate::export_png::png_bytes(&h.app.doc, 1.0).unwrap();
    let shapes0 = h.shape_count;
    h.app.run_action(Action::ToggleGrid);
    h.frames(2);
    assert!(
        h.shape_count > shapes0 + 20,
        "la rejilla se pinta con el Painter"
    );
    h.move_to(Pos2::new(500.0, 300.0));
    h.move_to(Pos2::new(520.0, 320.0));
    h.app.run_action(Action::ToggleSnapGrid);
    h.frames(2);
    assert_eq!(h.app.canvas.render_count, n, "sin re-rasterizar");
    assert_eq!(crate::export_svg::to_svg(&h.app.doc), svg0);
    assert_eq!(crate::export_png::png_bytes(&h.app.doc, 1.0).unwrap(), png0);
    h.app.run_action(Action::ToggleGrid);
    h.frames(2);
    assert_eq!(h.shape_count, shapes0);
}

#[test]
fn grid_hidden_when_lines_would_be_closer_than_6_px() {
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    h.app.run_action(Action::ToggleGrid);
    h.frames(2);
    let with_grid = h.shape_count;
    h.app.camera.zoom = 0.3; // 10 unidades = 3 px
    h.frames(2);
    assert!(
        h.shape_count + 20 < with_grid,
        "{} {}",
        h.shape_count,
        with_grid
    );
}

#[test]
fn create_with_snap_lands_on_grid_multiples_and_alt_disables_it() {
    let mut h = Harness::new(Document::new());
    h.app.grid.snap_grid = true;
    h.app.set_tool(Tool::Rect);
    h.drag_world(Vec2::new(102.0, 98.0), Vec2::new(297.0, 203.0));
    let b = h.app.doc.shapes[0].bounds();
    assert!(
        snapped(b.min.x) && snapped(b.min.y) && snapped(b.max.x) && snapped(b.max.y),
        "{b:?}"
    );
    assert_eq!(h.app.history.undo.len(), 1);
    // Con Alt no se ajusta.
    h.app.set_tool(Tool::Rect);
    h.mods = Modifiers::ALT;
    h.drag_world(Vec2::new(302.0, 98.0), Vec2::new(397.0, 203.0));
    h.mods = Modifiers::NONE;
    let b = h.app.doc.shapes[1].bounds();
    assert!(!snapped(b.min.x) && !snapped(b.max.x), "{b:?}");
}

#[test]
fn move_with_snap_lands_on_grid_one_entry_and_alt_disables_it() {
    let (d, id) = one_rect(); // x 100..300, y 100..200
    let mut h = Harness::new(d);
    h.app.grid.snap_grid = true;
    h.click_world(Vec2::new(200.0, 150.0));
    h.drag_world(Vec2::new(200.0, 150.0), Vec2::new(213.0, 157.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(snapped(b.min.x) && snapped(b.min.y), "{b:?}");
    assert!(close(b.width(), 200.0, 0.01) && close(b.height(), 100.0, 0.01));
    assert_eq!(h.app.history.undo.len(), 1);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(
        h.app.doc.get(id).unwrap().bounds().min,
        Vec2::new(100.0, 100.0)
    );
    // Con Alt, el desplazamiento es el del ratón.
    h.mods = Modifiers::ALT;
    h.drag_world(Vec2::new(200.0, 150.0), Vec2::new(213.0, 157.0));
    h.mods = Modifiers::NONE;
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(
        close(b.min.x, 113.0, 0.5) && close(b.min.y, 107.0, 0.5),
        "{b:?}"
    );
}

#[test]
fn move_without_snap_is_unchanged_by_the_restore_from_original() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    h.click_world(Vec2::new(200.0, 150.0));
    h.drag_world(Vec2::new(200.0, 150.0), Vec2::new(213.0, 157.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(
        close(b.min.x, 113.0, 0.5) && close(b.min.y, 107.0, 0.5),
        "{b:?}"
    );
}

#[test]
fn resize_with_snap_snaps_the_dragged_edge() {
    let (d, id) = one_rect(); // x 100..300, y 100..200
    let mut h = Harness::new(d);
    h.app.grid.snap_grid = true;
    h.click_world(Vec2::new(200.0, 150.0));
    h.drag_world(Vec2::new(300.0, 200.0), Vec2::new(313.0, 207.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(close(b.min.x, 100.0, 0.01) && close(b.min.y, 100.0, 0.01));
    assert!(snapped(b.max.x) && snapped(b.max.y), "{b:?}");
    assert!(
        close(b.max.x, 310.0, 0.05) && close(b.max.y, 210.0, 0.05),
        "{b:?}"
    );
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn snap_off_by_default_keeps_creation_unsnapped() {
    let mut h = Harness::new(Document::new());
    h.app.set_tool(Tool::Rect);
    h.drag_world(Vec2::new(102.0, 98.0), Vec2::new(297.0, 203.0));
    let b = h.app.doc.shapes[0].bounds();
    assert!(!snapped(b.min.x) || !snapped(b.max.x), "{b:?}");
}

#[test]
#[ignore = "medición: cargo test --release -- --ignored --nocapture grid_frame_time"]
fn grid_frame_time_with_1000_shapes() {
    let mut d = Document::new();
    for i in 0..1000 {
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh((i % 40) as f32 * 18.0, (i / 40) as f32 * 18.0, 14.0, 14.0),
            },
            Style::default(),
        );
    }
    let mut h = Harness::new(d);
    h.tessellate = true;
    h.frames(3);
    let measure = |h: &mut Harness| {
        let t = std::time::Instant::now();
        for i in 0..200 {
            h.move_to(Pos2::new(500.0 + (i % 50) as f32, 300.0));
        }
        t.elapsed().as_secs_f64() * 1000.0 / 200.0
    };
    let sin = measure(&mut h);
    h.app.grid.visible = true;
    h.frames(2);
    let con = measure(&mut h);
    println!("frame sin rejilla {sin:.3} ms, con rejilla {con:.3} ms");
}

// ------------------------------------------------------------ reglas y guías

fn with_rulers(doc: Document) -> Harness {
    let mut h = Harness::new(doc);
    h.app.grid.rulers = true;
    h.frames(2);
    h
}

fn guide(axis: crate::model::GuideAxis, pos: f32) -> crate::model::Guide {
    crate::model::Guide { axis, pos }
}

#[test]
fn ruler_step_adapts_to_zoom() {
    assert_eq!(canvas::ruler_step(1.0, 60.0), 100.0);
    assert_eq!(canvas::ruler_step(10.0, 60.0), 10.0);
    assert_eq!(canvas::ruler_step(0.1, 60.0), 1000.0);
    assert_eq!(canvas::ruler_step(2.0, 60.0), 50.0);
    for z in [0.05f32, 0.3, 1.0, 7.7, 64.0] {
        assert!(canvas::ruler_step(z, 60.0) * z >= 60.0 - 1e-3);
    }
}

#[test]
fn rulers_toggle_by_action_and_shortcuts_and_ignored_when_typing() {
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    assert!(!h.app.grid.rulers);
    h.key(egui::Key::K, Modifiers::COMMAND);
    assert!(h.app.grid.rulers);
    assert_eq!(h.app.status.text, "Reglas visibles");
    h.key(egui::Key::K, Modifiers::COMMAND | Modifiers::SHIFT);
    assert!(h.app.grid.snap_guides);
    assert_eq!(h.app.status.text, "Ajuste a las guías activado");
    h.app.run_action(Action::ToggleRulers);
    h.app.run_action(Action::ToggleSnapGuides);
    assert!(!h.app.grid.rulers && !h.app.grid.snap_guides);
    assert!(h.app.history.undo.is_empty() && !h.app.is_modified());
    h.app.layers.renaming = Some((id, "x".to_string()));
    h.app.layers.focus_pending = true;
    h.frames(4);
    h.key(egui::Key::K, Modifiers::COMMAND);
    assert!(!h.app.grid.rulers);
}

#[test]
fn rulers_do_not_shift_world_coordinates() {
    let (d, id) = one_rect();
    let mut h = with_rulers(d);
    h.click_world(Vec2::new(200.0, 150.0));
    assert_eq!(h.app.selection, vec![id]);
    h.drag_world(Vec2::new(200.0, 150.0), Vec2::new(230.0, 170.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(
        close(b.min.x, 130.0, 0.5) && close(b.min.y, 120.0, 0.5),
        "{b:?}"
    );
}

#[test]
fn drag_from_top_ruler_creates_horizontal_guide_without_rerasterizing() {
    use crate::model::GuideAxis;
    let (d, _) = one_rect();
    let mut h = with_rulers(d);
    let n = h.app.canvas.render_count;
    let o = h.app.canvas.origin;
    let from = o + egui::vec2(400.0, 9.0);
    let to = h.screen(Vec2::new(0.0, 250.0)) + egui::vec2(400.0 - h.screen(Vec2::ZERO).x, 0.0);
    drag_rotate(&mut h, from, to);
    assert_eq!(h.app.doc.guides.len(), 1);
    assert_eq!(h.app.doc.guides[0].axis, GuideAxis::Horizontal);
    assert!(
        close(h.app.doc.guides[0].pos, 250.0, 0.5),
        "{:?}",
        h.app.doc.guides
    );
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.canvas.render_count, n, "las guías no re-rasterizan");
    assert!(h.app.is_modified());
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(h.app.doc.guides.is_empty());
    h.key(egui::Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(h.app.doc.guides.len(), 1);
    assert_eq!(h.app.doc.shapes.len(), 1, "no se crea ninguna forma");
}

#[test]
fn drag_from_left_ruler_creates_vertical_guide() {
    use crate::model::GuideAxis;
    let (d, _) = one_rect();
    let mut h = with_rulers(d);
    let o = h.app.canvas.origin;
    let from = o + egui::vec2(9.0, 400.0);
    let to = h.screen(Vec2::new(320.0, 0.0)) + egui::vec2(0.0, 400.0 - h.screen(Vec2::ZERO).y);
    drag_rotate(&mut h, from, to);
    assert_eq!(h.app.doc.guides.len(), 1);
    assert_eq!(h.app.doc.guides[0].axis, GuideAxis::Vertical);
    assert!(close(h.app.doc.guides[0].pos, 320.0, 0.5));
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn dropping_a_new_guide_back_on_the_ruler_creates_nothing() {
    let (d, _) = one_rect();
    let mut h = with_rulers(d);
    let o = h.app.canvas.origin;
    let from = o + egui::vec2(400.0, 9.0);
    drag_rotate(&mut h, from, from + egui::vec2(30.0, 5.0));
    assert!(h.app.doc.guides.is_empty());
    assert!(h.app.history.undo.is_empty());
}

#[test]
fn ruler_click_and_drag_do_not_use_the_tools() {
    let (d, id) = one_rect();
    let mut h = with_rulers(d);
    h.app.selection = vec![id];
    let o = h.app.canvas.origin;
    h.click_at(o + egui::vec2(300.0, 9.0));
    assert_eq!(
        h.app.selection,
        vec![id],
        "un clic en la regla no deselecciona"
    );
    h.app.set_tool(Tool::Rect);
    drag_rotate(
        &mut h,
        o + egui::vec2(300.0, 9.0),
        o + egui::vec2(380.0, 120.0),
    );
    assert_eq!(h.app.doc.shapes.len(), 1, "no se crea ninguna rectángulo");
    assert_eq!(
        h.app.doc.guides.len(),
        1,
        "se crea una guía con cualquier herramienta"
    );
}

#[test]
fn moving_a_guide_is_one_entry_and_dropping_on_the_ruler_deletes_it() {
    use crate::model::GuideAxis;
    let (mut d, _) = one_rect();
    d.guides = vec![
        guide(GuideAxis::Horizontal, 300.0),
        guide(GuideAxis::Vertical, 50.0),
    ];
    let mut h = with_rulers(d);
    let n = h.app.canvas.render_count;
    let x = 450.0;
    let from = h.screen(Vec2::new(x, 300.0));
    let to = h.screen(Vec2::new(x, 330.0));
    drag_rotate(&mut h, from, to);
    assert!(
        close(h.app.doc.guides[0].pos, 330.0, 0.5),
        "{:?}",
        h.app.doc.guides
    );
    assert_eq!(h.app.doc.guides[1].pos, 50.0);
    assert_eq!(h.app.history.undo.len(), 1);
    assert_eq!(h.app.canvas.render_count, n);
    // Soltarla sobre la regla de arriba la borra.
    let top = h.app.canvas.origin + egui::vec2(x_screen(&h, x), 5.0);
    let from = h.screen(Vec2::new(x, 330.0));
    drag_rotate(&mut h, from, top);
    assert_eq!(h.app.doc.guides.len(), 1);
    assert_eq!(h.app.doc.guides[0].axis, GuideAxis::Vertical);
    assert_eq!(h.app.history.undo.len(), 2);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.doc.guides.len(), 2);
    h.key(egui::Key::Z, Modifiers::COMMAND);
    assert!(close(h.app.doc.guides[0].pos, 300.0, 1e-3));
}

fn x_screen(h: &Harness, world_x: f32) -> f32 {
    h.screen(Vec2::new(world_x, 0.0)).x - h.app.canvas.origin.x
}

#[test]
fn guides_are_only_draggable_with_the_select_tool() {
    use crate::model::GuideAxis;
    let (mut d, _) = one_rect();
    d.guides = vec![guide(GuideAxis::Horizontal, 400.0)];
    let mut h = with_rulers(d);
    h.app.set_tool(Tool::Rect);
    let from = h.screen(Vec2::new(450.0, 400.0));
    let to = h.screen(Vec2::new(520.0, 460.0));
    drag_rotate(&mut h, from, to);
    assert_eq!(
        h.app.doc.guides[0].pos, 400.0,
        "la guía no se mueve con Rectángulo"
    );
    assert_eq!(h.app.doc.shapes.len(), 2, "se crea un rectángulo");
}

#[test]
fn guides_work_without_rulers_visible_and_are_drawn_with_the_painter() {
    use crate::model::GuideAxis;
    let (mut d, _) = one_rect();
    let mut h = Harness::new(d.clone());
    h.frames(2);
    let base = h.shape_count;
    d.guides = vec![
        guide(GuideAxis::Horizontal, 400.0),
        guide(GuideAxis::Vertical, 100.0),
    ];
    h.app.replace_document(d, None);
    h.frames(3);
    assert!(!h.app.grid.rulers);
    assert!(h.shape_count > base, "{} {}", h.shape_count, base);
    let from = h.screen(Vec2::new(450.0, 400.0));
    let to = h.screen(Vec2::new(450.0, 430.0));
    drag_rotate(&mut h, from, to);
    assert!(close(h.app.doc.guides[0].pos, 430.0, 0.5));
}

#[test]
fn exports_ignore_guides() {
    use crate::model::GuideAxis;
    let (d, _) = one_rect();
    let svg0 = crate::export_svg::to_svg(&d);
    let png0 = crate::export_png::png_bytes(&d, 1.0).unwrap();
    let mut g = d.clone();
    g.guides = vec![
        guide(GuideAxis::Horizontal, 50.0),
        guide(GuideAxis::Vertical, 60.0),
    ];
    assert_eq!(crate::export_svg::to_svg(&g), svg0);
    assert_eq!(crate::export_png::png_bytes(&g, 1.0).unwrap(), png0);
    assert!(!crate::export_svg::selection_svg(&g, &[g.shapes[0].id]).contains("guide"));
}

#[test]
fn snap_to_guides_for_create_move_and_resize() {
    use crate::model::GuideAxis;
    let mut d = Document::new();
    d.guides = vec![
        guide(GuideAxis::Vertical, 153.0),
        guide(GuideAxis::Horizontal, 97.0),
    ];
    // Crear: con el ajuste a guías (sin rejilla) el punto cae sobre ellas.
    let mut h = Harness::new(d.clone());
    h.app.grid.snap_guides = true;
    h.app.set_tool(Tool::Rect);
    h.drag_world(Vec2::new(150.0, 100.0), Vec2::new(300.0, 200.0));
    let b = h.app.doc.shapes[0].bounds();
    assert!(
        close(b.min.x, 153.0, 0.01) && close(b.min.y, 97.0, 0.01),
        "{b:?}"
    );
    assert!(
        close(b.max.x, 300.0, 0.6) && close(b.max.y, 200.0, 0.6),
        "no cae en la rejilla"
    );
    // Mover: el borde izquierdo (o el que corresponda) salta a la guía.
    let id = h.app.doc.shapes[0].id;
    h.app.selection = vec![id];
    h.frames(2);
    h.drag_world(Vec2::new(220.0, 150.0), Vec2::new(150.0, 200.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    // El centro (226,5 − 70 ≈ 156,5) es lo más cercano a la guía x = 153 (3,5 frente a
    // los ≥ 40 de los bordes) y es el que salta a ella.
    assert!(close(b.center().x, 153.0, 0.01), "{b:?}");
    assert!(close(b.width(), 147.0, 0.01), "el tamaño no cambia: {b:?}");
    // Sin la opción activada o con Alt no se ajusta.
    let mut h2 = Harness::new(d);
    h2.app.set_tool(Tool::Rect);
    h2.drag_world(Vec2::new(150.0, 100.0), Vec2::new(300.0, 200.0));
    let b = h2.app.doc.shapes[0].bounds();
    assert!(
        close(b.min.x, 150.0, 0.6) && !close(b.min.x, 153.0, 0.2),
        "{b:?}"
    );
}

#[test]
fn resize_snaps_the_dragged_edge_to_a_guide() {
    use crate::model::GuideAxis;
    let (mut d, id) = one_rect(); // x 100..300, y 100..200
    d.guides = vec![guide(GuideAxis::Vertical, 333.0)];
    let mut h = Harness::new(d);
    h.app.grid.snap_guides = true;
    h.click_world(Vec2::new(200.0, 150.0));
    h.drag_world(Vec2::new(300.0, 200.0), Vec2::new(330.0, 200.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(close(b.max.x, 333.0, 0.01), "{b:?}");
}

#[test]
fn guides_are_saved_in_the_document_and_modify_it() {
    use crate::model::GuideAxis;
    let (d, _) = one_rect();
    let mut h = Harness::new(d);
    assert!(!h.app.is_modified());
    h.app.edit_guides().push(guide(GuideAxis::Vertical, 10.0));
    h.app.commit_pending();
    assert!(h.app.is_modified());
    let json = crate::io::to_json(&h.app.doc);
    assert_eq!(crate::io::from_json(&json).unwrap().guides.len(), 1);
}

#[test]
fn move_with_snap_from_a_misaligned_box_aligns_the_closest_edge() {
    let mut d = Document::new();
    // x 103..157 (centro 130), y 100..150.
    let id = d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(103.0, 100.0, 54.0, 50.0),
        },
        Style::default(),
    );
    let mut h = Harness::new(d);
    h.app.grid.snap_grid = true;
    h.click_world(Vec2::new(130.0, 125.0));
    // +12 en x: bordes 115, 142, 169 → el derecho (+1) es la menor corrección.
    h.drag_world(Vec2::new(130.0, 125.0), Vec2::new(142.0, 125.0));
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(close(b.max.x, 170.0, 0.05), "{b:?}");
    assert!(
        !snapped(b.min.x),
        "el izquierdo no está en la rejilla: {b:?}"
    );
    assert!(close(b.width(), 54.0, 0.01), "el tamaño no cambia");
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn resize_with_shift_keeps_ratio_and_snaps_the_dragged_point() {
    let (d, id) = one_rect(); // 200 x 100, proporción 2:1
    let mut h = Harness::new(d);
    h.app.grid.snap_grid = true;
    h.click_world(Vec2::new(200.0, 150.0));
    h.mods = Modifiers::SHIFT;
    h.drag_world(Vec2::new(300.0, 200.0), Vec2::new(343.0, 202.0));
    h.mods = Modifiers::NONE;
    let b = h.app.doc.get(id).unwrap().bounds();
    assert!(
        close(b.min.x, 100.0, 0.01) && close(b.min.y, 100.0, 0.01),
        "{b:?}"
    );
    assert!(
        close(b.width() / b.height(), 2.0, 0.01),
        "se mantiene la proporción: {b:?}"
    );
    // El punto del tirador se ajustó a la rejilla antes de aplicar la proporción:
    // (343, 202) → (340, 200); con 2:1 manda el eje mayor (x): ancho 240, alto 120.
    assert!(
        close(b.max.x, 340.0, 0.05) && close(b.max.y, 220.0, 0.05),
        "{b:?}"
    );
    assert_eq!(h.app.history.undo.len(), 1);
}

#[test]
fn cursor_priority_matches_click_priority_handles_before_guides() {
    use crate::model::GuideAxis;
    let (mut d, id) = one_rect(); // esquina inferior derecha en (300, 200)
    d.guides = vec![guide(GuideAxis::Horizontal, 200.0)];
    let mut h = Harness::new(d);
    h.app.selection = vec![id];
    h.frames(2);
    // Sobre el tirador de la esquina (que está en la guía) manda el tirador.
    let corner = h.screen(Vec2::new(300.0, 200.0));
    assert_eq!(
        canvas::cursor_for_test(&h.app, corner),
        egui::CursorIcon::ResizeNwSe
    );
    // Más a la derecha, solo la guía.
    let on_guide = h.screen(Vec2::new(500.0, 200.0));
    assert_eq!(
        canvas::cursor_for_test(&h.app, on_guide),
        egui::CursorIcon::ResizeVertical
    );
    // Con otra herramienta las guías no se mueven: tampoco hay cursor de guía.
    h.app.tool = Tool::Rect;
    assert_ne!(
        canvas::cursor_for_test(&h.app, on_guide),
        egui::CursorIcon::ResizeVertical
    );
    h.app.tool = Tool::Select;
    // Una guía vertical justo bajo la franja de la regla izquierda: con las reglas
    // ocultas el cursor es de guía; con ellas visibles, no (la regla manda).
    let pos = h.app.camera.screen_to_world(Vec2::new(9.0, 300.0)).x;
    h.app.doc.guides = vec![guide(GuideAxis::Vertical, pos)];
    h.app.selection.clear();
    let under = h.app.canvas.origin + egui::vec2(9.0, 300.0);
    h.app.grid.rulers = false;
    h.frames(2);
    assert_eq!(
        canvas::cursor_for_test(&h.app, under),
        egui::CursorIcon::ResizeHorizontal
    );
    h.app.grid.rulers = true;
    h.frames(2);
    assert_ne!(
        canvas::cursor_for_test(&h.app, under),
        egui::CursorIcon::ResizeHorizontal
    );
}

// ------------------------------------------------------------ opciones de trazo

fn select_for_stroke_options(h: &mut Harness, ids: Vec<u64>) {
    h.app.selection = ids;
    h.frames(3);
}

#[test]
fn stroke_options_panel_changes_style_with_one_history_entry_each() {
    use crate::model::{Cap, Join};
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    select_for_stroke_options(&mut h, vec![id]);
    let before = h.app.history.undo.len();
    // Extremo: un clic, una entrada.
    let r = h.rect("trazo:extremo-redondo");
    h.click_at(r.center());
    assert_eq!(h.app.doc.get(id).unwrap().style.cap, Cap::Round);
    assert_eq!(h.app.history.undo.len(), before + 1);
    // Unión.
    let r = h.rect("trazo:union-bisel");
    h.click_at(r.center());
    assert_eq!(h.app.doc.get(id).unwrap().style.join, Join::Bevel);
    assert_eq!(h.app.history.undo.len(), before + 2);
    // Patrón discontinuo: aparece el patrón por defecto (múltiplos del grosor 2).
    let r = h.rect("trazo:discontinuo");
    h.click_at(r.center());
    assert_eq!(h.app.doc.get(id).unwrap().style.dash, [8.0, 6.0]);
    assert_eq!(h.app.history.undo.len(), before + 3);
    // Volver a hacer clic en la opción ya activa no añade historial.
    let r = h.rect("trazo:discontinuo");
    h.click_at(r.center());
    assert_eq!(h.app.history.undo.len(), before + 3);
    // Los controles nuevos se reflejan en new_style (formas nuevas).
    assert_eq!(h.app.new_style.cap, Cap::Round);
    assert_eq!(h.app.new_style.join, Join::Bevel);
    assert_eq!(h.app.new_style.dash, [8.0, 6.0]);
    // Deshacer devuelve el estilo anterior paso a paso.
    h.app.undo();
    assert_eq!(h.app.doc.get(id).unwrap().style.dash, [0.0, 0.0]);
    h.app.undo();
    h.app.undo();
    let s = h.app.doc.get(id).unwrap().style;
    assert_eq!(
        (s.cap, s.join, s.dash),
        (Cap::Butt, Join::Miter, [0.0, 0.0])
    );
}

#[test]
fn dotted_option_sets_zero_dash_and_round_cap_and_continuous_restores() {
    use crate::model::Cap;
    let (d, id) = one_rect();
    let mut h = Harness::new(d);
    select_for_stroke_options(&mut h, vec![id]);
    let before = h.app.history.undo.len();
    let r = h.rect("trazo:punteado");
    h.click_at(r.center());
    let s = h.app.doc.get(id).unwrap().style;
    assert_eq!(s.dash, [0.0, 4.0]);
    assert_eq!(s.cap, Cap::Round);
    assert_eq!(h.app.history.undo.len(), before + 1, "una sola entrada");
    h.frames(2);
    let r = h.rect("trazo:continuo");
    h.click_at(r.center());
    assert_eq!(h.app.doc.get(id).unwrap().style.dash, [0.0, 0.0]);
    assert_eq!(h.app.history.undo.len(), before + 2);
}

#[test]
fn stroke_options_apply_to_the_whole_selection_and_are_hidden_without_stroke() {
    use crate::model::Cap;
    let (d, [a, b, _]) = three_shapes();
    let mut h = Harness::new(d);
    select_for_stroke_options(&mut h, vec![a, b]);
    let before = h.app.history.undo.len();
    let r = h.rect("trazo:extremo-cuadrado");
    h.click_at(r.center());
    assert_eq!(h.app.doc.get(a).unwrap().style.cap, Cap::Square);
    assert_eq!(h.app.doc.get(b).unwrap().style.cap, Cap::Square);
    assert_eq!(h.app.history.undo.len(), before + 1);
    // Sin trazo no hay controles que no hagan nada.
    for id in [a, b] {
        h.app.doc.get_mut(id).unwrap().style.stroke = None;
    }
    h.app.doc_gen += 1;
    h.frames(3);
    assert!(h.app.layers.rect_of("trazo:extremo-plano").is_none());
}
