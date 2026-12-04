//! Panel derecho: Capas (arriba) y Propiedades (abajo).

use super::icons::{self, Icon};
use super::{TrazoApp, theme};
use crate::geom::{Rect, Vec2};
use crate::model::{Cap, Color, Join, ShapeKind, Style};
use crate::ops;
use eframe::egui;
use egui::color_picker::{Alpha, color_edit_button_srgba};
use egui::{Color32, RichText, Sense, Stroke, StrokeKind};

#[derive(Default)]
pub struct LayersState {
    /// Forma que se está renombrando y texto provisional.
    pub renaming: Option<(u64, String)>,
    pub focus_pending: bool,
    /// Texto de la búsqueda por nombre (filtra solo la lista; no es del documento).
    pub filter: String,
    /// Rects de los controles del último frame (para pruebas sin ventana).
    pub rects: Vec<(String, egui::Rect)>,
}

impl LayersState {
    fn mark(&mut self, key: String, rect: egui::Rect) {
        self.rects.push((key, rect));
    }

    /// Rect de un control del último frame (p. ej. "row:3", "eye:3", "X").
    pub fn rect_of(&self, key: &str) -> Option<egui::Rect> {
        self.rects.iter().find(|(k, _)| k == key).map(|(_, r)| *r)
    }
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .color(theme::TEXT_DIM)
            .size(11.5)
            .strong(),
    );
}

pub fn side_panel(app: &mut TrazoApp, ui: &mut egui::Ui) {
    app.layers.rects.clear();
    let total = ui.available_height();
    let layers_h = (total * 0.45).max(140.0);
    ui.allocate_ui(egui::vec2(ui.available_width(), layers_h), |ui| {
        ui.set_min_height(layers_h);
        layers(app, ui);
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .id_salt("props_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            properties(app, ui);
        });
}

fn kind_label(k: &ShapeKind) -> &'static str {
    k.base_name()
}

// ------------------------------------------------------------------ Capas

fn layers(app: &mut TrazoApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        section_title(ui, "CAPAS");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let has_sel = !app.selection.is_empty();
            ui.add_enabled_ui(has_sel, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let ids = app.selection.clone();
                let r = icons::icon_button(ui, Icon::ToBack, false, 22.0, "Al fondo");
                app.layers.mark("btn:back".into(), r.rect);
                if r.clicked() {
                    ops::send_to_back(app.edit(), &ids);
                }
                let r = icons::icon_button(ui, Icon::Down, false, 22.0, "Bajar");
                app.layers.mark("btn:down".into(), r.rect);
                if r.clicked() {
                    ops::send_backward(app.edit(), &ids);
                }
                let r = icons::icon_button(ui, Icon::Up, false, 22.0, "Subir");
                app.layers.mark("btn:up".into(), r.rect);
                if r.clicked() {
                    ops::bring_forward(app.edit(), &ids);
                }
                let r = icons::icon_button(ui, Icon::ToFront, false, 22.0, "Al frente");
                app.layers.mark("btn:front".into(), r.rect);
                if r.clicked() {
                    ops::bring_to_front(app.edit(), &ids);
                }
            });
        });
    });
    ui.add_space(4.0);

    if app.doc.shapes.is_empty() {
        ui.label(
            RichText::new("Sin formas. Dibuja con las herramientas de la izquierda.")
                .color(theme::TEXT_DIM),
        );
        return;
    }

    search_field(app, ui);

    // Índices (en `doc.shapes`) de las filas a mostrar, de arriba abajo: la fila 0 es
    // la forma de más arriba (la última del documento). Sin filtro es la lista
    // completa; con filtro, solo los nombres que contienen el texto.
    let needle = app.layers.filter.trim().to_lowercase();
    let n = app.doc.shapes.len();
    let matches: Option<Vec<usize>> = if needle.is_empty() {
        None
    } else {
        Some(
            (0..n)
                .rev()
                .filter(|&i| name_matches(&app.doc.shapes[i].name, &needle))
                .collect(),
        )
    };
    let count = matches.as_ref().map_or(n, Vec::len);
    if count == 0 {
        ui.label(RichText::new("Ninguna capa coincide con la búsqueda.").color(theme::TEXT_DIM));
        return;
    }

    // Lista virtualizada: solo se maquetan las filas visibles.
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        egui::ScrollArea::vertical()
            .id_salt("layers_scroll")
            .auto_shrink([false, false])
            .show_rows(ui, LAYER_ROW_H, count, |ui, range| {
                for row in range {
                    let idx = match &matches {
                        Some(m) => m[row],
                        None => n - 1 - row,
                    };
                    let Some(s) = app.doc.shapes.get(idx) else {
                        continue;
                    };
                    let (id, name, visible, locked) = (s.id, s.name.clone(), s.visible, s.locked);
                    let group = s.group;
                    layer_row(app, ui, (id, group), &name, visible, locked);
                }
            });
    });
}

const LAYER_ROW_H: f32 = 24.0;

/// `needle` ya viene recortado y en minúsculas; compara sin distinguir mayúsculas.
fn name_matches(name: &str, needle: &str) -> bool {
    name.to_lowercase().contains(needle)
}

/// Campo de búsqueda sobre la lista de Capas, con un botón para limpiarlo que solo
/// existe mientras hay texto. No toca el documento ni el historial.
fn search_field(app: &mut TrazoApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let has_text = !app.layers.filter.is_empty();
        let clear_w = if has_text {
            22.0 + ui.spacing().item_spacing.x
        } else {
            0.0
        };
        let r = ui.add(
            egui::TextEdit::singleline(&mut app.layers.filter)
                .hint_text("Buscar capa por nombre")
                .desired_width((ui.available_width() - clear_w).max(40.0))
                .margin(egui::vec2(4.0, 2.0)),
        );
        app.layers.mark("search".into(), r.rect);
        if has_text {
            let c = icons::icon_button(ui, Icon::Close, false, 22.0, "Borrar búsqueda");
            app.layers.mark("search:clear".into(), c.rect);
            if c.clicked() {
                app.layers.filter.clear();
            }
        }
    });
    ui.add_space(4.0);
}

fn layer_row(
    app: &mut TrazoApp,
    ui: &mut egui::Ui,
    (id, group): (u64, Option<u64>),
    name: &str,
    visible: bool,
    locked: bool,
) {
    let row_h = LAYER_ROW_H;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, row_h), Sense::click());
    app.layers.mark(format!("row:{id}"), rect);
    let selected = app.selection.contains(&id);
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, theme::RADIUS, theme::ACCENT_FAINT);
        painter.rect_stroke(
            rect.shrink(0.5),
            theme::RADIUS,
            Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)),
            StrokeKind::Inside,
        );
    } else if resp.hovered() {
        painter.rect_filled(rect, theme::RADIUS, theme::WIDGET_BG);
    }

    // Pertenencia a un grupo: barra fina de acento en el borde izquierdo (las filas
    // contiguas del mismo grupo forman una línea continua).
    if group.is_some() {
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(3.0, row_h));
        painter.rect_filled(bar, 0, theme::ACCENT);
    }

    let renaming = app
        .layers
        .renaming
        .as_ref()
        .is_some_and(|(rid, _)| *rid == id);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(4.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 4.0;
    let eye = if visible { Icon::Eye } else { Icon::EyeOff };
    let eye_tip = if visible { "Ocultar" } else { "Mostrar" };
    let eye_resp = icons::toggle_icon(&mut child, eye, !visible, 18.0, eye_tip);
    app.layers.mark(format!("eye:{id}"), eye_resp.rect);
    if eye_resp.clicked() {
        ops::set_visible(app.edit(), id, !visible);
        if visible {
            app.selection.retain(|s| *s != id);
        }
    }
    let lock = if locked {
        Icon::LockClosed
    } else {
        Icon::LockOpen
    };
    let lock_tip = if locked { "Desbloquear" } else { "Bloquear" };
    let lock_resp = icons::toggle_icon(&mut child, lock, !locked, 18.0, lock_tip);
    app.layers.mark(format!("lock:{id}"), lock_resp.rect);
    if lock_resp.clicked() {
        ops::set_locked(app.edit(), id, !locked);
    }
    child.add_space(2.0);

    if renaming {
        let (esc, enter) = child.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
            )
        });
        let mut confirm = None;
        if let Some((_, buf)) = &mut app.layers.renaming {
            let r = child.add(
                egui::TextEdit::singleline(buf)
                    .desired_width(f32::INFINITY)
                    .margin(egui::vec2(4.0, 1.0)),
            );
            if app.layers.focus_pending {
                r.request_focus();
                app.layers.focus_pending = false;
            }
            if esc {
                app.layers.renaming = None;
            } else if r.lost_focus() || (enter && r.has_focus()) {
                confirm = Some(buf.trim().to_string());
            }
        }
        if let Some(new_name) = confirm {
            app.layers.renaming = None;
            if !new_name.is_empty() && new_name != name {
                ops::rename(app.edit(), id, &new_name);
            }
        }
        return;
    }

    let color = if !visible {
        theme::TEXT_DIM.gamma_multiply(0.7)
    } else if selected {
        Color32::WHITE
    } else {
        theme::TEXT
    };
    let text_rect = child.available_rect_before_wrap();
    let galley =
        child
            .painter()
            .layout_no_wrap(name.to_string(), egui::FontId::proportional(13.0), color);
    let pos = egui::pos2(text_rect.min.x, rect.center().y - galley.size().y * 0.5);
    child
        .painter()
        .with_clip_rect(text_rect.intersect(rect))
        .galley(pos, galley, color);

    if resp.double_clicked() {
        app.layers.renaming = Some((id, name.to_string()));
        app.layers.focus_pending = true;
    } else if resp.clicked() {
        if ui.input(|i| i.modifiers.shift) {
            if let Some(i) = app.selection.iter().position(|s| *s == id) {
                app.selection.remove(i);
            } else {
                app.selection.push(id);
            }
        } else {
            app.select_only(id);
        }
    }
    let tip = "Clic: seleccionar · Mayús+clic: añadir · Doble clic: renombrar";
    if group.is_some() {
        resp.on_hover_text(format!("{tip}\nForma de un grupo"));
    } else {
        resp.on_hover_text(tip);
    }
}

// ------------------------------------------------------------- Propiedades

fn drag(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
) -> egui::Response {
    ui.label(RichText::new(label).color(theme::TEXT_DIM));
    ui.add(
        egui::DragValue::new(value)
            .speed(speed)
            .range(range)
            .max_decimals(2),
    )
}

fn properties(app: &mut TrazoApp, ui: &mut egui::Ui) {
    section_title(ui, "PROPIEDADES");
    ui.add_space(4.0);
    let sel: Vec<u64> = app
        .selection
        .iter()
        .copied()
        .filter(|id| app.doc.get(*id).is_some())
        .collect();
    if sel.is_empty() {
        document_props(app, ui);
        return;
    }

    if sel.len() == 1 {
        let s = app.doc.get(sel[0]).expect("existe");
        ui.label(RichText::new(&s.name).color(theme::TEXT).strong());
        ui.label(
            RichText::new(kind_label(&s.kind))
                .color(theme::TEXT_DIM)
                .size(11.5),
        );
    } else {
        ui.label(
            RichText::new(format!("{} formas seleccionadas", sel.len()))
                .color(theme::TEXT)
                .strong(),
        );
    }
    ui.add_space(6.0);

    let all_locked = sel
        .iter()
        .all(|id| app.doc.get(*id).is_some_and(|s| s.locked));
    let geom_ids: Vec<u64> = sel
        .iter()
        .copied()
        .filter(|id| app.doc.get(*id).is_some_and(|s| !s.locked))
        .collect();
    if let Some(b) = ops::selection_bounds(&app.doc, &geom_ids) {
        geometry_fields(app, ui, &geom_ids, b);
    }
    if all_locked {
        ui.label(
            RichText::new("Bloqueada: desbloquéala en Capas para moverla o escalarla.")
                .color(theme::TEXT_DIM),
        );
    }
    ui.add_space(8.0);
    if sel.len() > 1 {
        ui.label(
            RichText::new(
                "Relleno y trazo muestran la primera forma; los cambios se aplican a todas.",
            )
            .color(theme::TEXT_DIM)
            .size(11.5),
        );
    }
    style_fields(app, ui, &sel);
}

fn geometry_fields(app: &mut TrazoApp, ui: &mut egui::Ui, ids: &[u64], b: Rect) {
    let (mut x, mut y, mut w, mut h) = (b.min.x, b.min.y, b.width(), b.height());
    let big = -1.0e6..=1.0e6;
    let mut changed = (false, false);
    let mut marks = Vec::new();
    egui::Grid::new("geom_grid")
        .num_columns(4)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            let rx = drag(ui, "X", &mut x, 1.0, big.clone());
            let ry = drag(ui, "Y", &mut y, 1.0, big.clone());
            changed.0 |= rx.changed() || ry.changed();
            marks.push(("X".to_string(), rx.rect));
            ui.end_row();
            let can_w = b.width() > 1e-6;
            let can_h = b.height() > 1e-6;
            ui.label(RichText::new("An").color(theme::TEXT_DIM));
            changed.1 |= ui
                .add_enabled(
                    can_w,
                    egui::DragValue::new(&mut w)
                        .speed(1.0)
                        .range(1.0..=1.0e6)
                        .max_decimals(2),
                )
                .changed();
            ui.label(RichText::new("Al").color(theme::TEXT_DIM));
            changed.1 |= ui
                .add_enabled(
                    can_h,
                    egui::DragValue::new(&mut h)
                        .speed(1.0)
                        .range(1.0..=1.0e6)
                        .max_decimals(2),
                )
                .changed();
            ui.end_row();
        });
    for (k, r) in marks {
        app.layers.mark(k, r);
    }
    if changed.0 {
        if ids.len() == 1 {
            ops::set_position(app.edit(), ids[0], x, y);
        } else {
            ops::translate(app.edit(), ids, Vec2::new(x, y) - b.min);
        }
    }
    if changed.1 {
        if ids.len() == 1 {
            ops::set_size(app.edit(), ids[0], w, h);
        } else {
            let nb = Rect {
                min: b.min,
                max: b.min + Vec2::new(w.max(1.0), h.max(1.0)),
            };
            ops::scale_to_bounds(app.edit(), ids, b, nb);
        }
    }
}

fn style_fields(app: &mut TrazoApp, ui: &mut egui::Ui, ids: &[u64]) {
    let first = app.doc.get(ids[0]).expect("existe").style;
    let only_lines = ids.iter().all(|id| {
        app.doc
            .get(*id)
            .is_some_and(|s| matches!(s.kind, ShapeKind::Line { .. }))
    });

    if !only_lines {
        let mut has_fill = first.fill.is_some();
        let mut fill = theme::to_color32(
            first
                .fill
                .unwrap_or(app.new_style.fill.unwrap_or(Color::WHITE)),
        );
        let mut fill_changed = false;
        let mut fill_rect = None;
        ui.horizontal(|ui| {
            fill_changed |= ui.checkbox(&mut has_fill, "Relleno").changed();
            ui.add_enabled_ui(has_fill, |ui| {
                let r = color_button(ui, &mut fill);
                fill_rect = Some(r.rect);
                fill_changed |= r.changed();
            });
        });
        if let Some(r) = fill_rect {
            app.layers.mark("color:fill".into(), r);
        }
        if fill_changed {
            let value = has_fill.then(|| theme::from_color32(fill));
            let doc = app.edit();
            for id in ids {
                if let Some(s) = doc.get_mut(*id) {
                    s.style.fill = value;
                }
            }
            if let Some(c) = value {
                app.new_style.fill = Some(c);
            }
        }
    }

    let mut has_stroke = first.stroke.is_some();
    let mut stroke = theme::to_color32(
        first
            .stroke
            .unwrap_or(app.new_style.stroke.unwrap_or(Color::BLACK)),
    );
    let mut width = first.stroke_width;
    let mut stroke_changed = false;
    let mut width_changed = false;
    ui.horizontal(|ui| {
        stroke_changed |= ui.checkbox(&mut has_stroke, "Trazo").changed();
        ui.add_enabled_ui(has_stroke, |ui| {
            stroke_changed |= color_button(ui, &mut stroke).changed();
            ui.label(RichText::new("Grosor").color(theme::TEXT_DIM));
            width_changed |= ui
                .add(
                    egui::DragValue::new(&mut width)
                        .speed(0.1)
                        .range(0.0..=100.0)
                        .max_decimals(2),
                )
                .changed();
        });
    });
    if stroke_changed || width_changed {
        let value = has_stroke.then(|| theme::from_color32(stroke));
        let doc = app.edit();
        for id in ids {
            if let Some(s) = doc.get_mut(*id) {
                if stroke_changed {
                    s.style.stroke = value;
                }
                if width_changed {
                    s.style.stroke_width = width;
                }
            }
        }
        if let Some(c) = value {
            app.new_style.stroke = Some(c);
        }
    }
    if first.stroke.is_some() && first.stroke_width > 0.0 {
        stroke_options(app, ui, ids, first);
    }
}

/// Un cambio en las opciones de trazo (se aplica a toda la selección y a
/// `new_style`, en una sola entrada del historial).
#[derive(Clone, Copy, PartialEq, Debug)]
enum StrokeOption {
    Cap(Cap),
    Join(Join),
    Dash([f32; 2]),
    /// Punteado de puntos: raya de longitud 0 y extremos redondos.
    Dots(f32),
}

/// Patrón de raya y hueco por defecto al elegir «Discontinuo» (múltiplos del grosor).
fn dashed_preset(width: f32) -> [f32; 2] {
    let w = width.max(1.0);
    [4.0 * w, 3.0 * w]
}

/// Aplica una opción de trazo a un estilo.
fn apply_stroke_option(style: &mut Style, opt: StrokeOption) {
    match opt {
        StrokeOption::Cap(c) => style.cap = c,
        StrokeOption::Join(j) => style.join = j,
        StrokeOption::Dash(d) => style.dash = d,
        StrokeOption::Dots(gap) => {
            style.dash = [0.0, gap];
            style.cap = Cap::Round;
        }
    }
}

fn stroke_options(app: &mut TrazoApp, ui: &mut egui::Ui, ids: &[u64], first: Style) {
    let mut change: Option<StrokeOption> = None;
    let dashed = first.dash_pattern();
    let dotted = matches!(dashed, Some([on, _]) if on == 0.0);
    let w = first.stroke_width;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Patrón").color(theme::TEXT_DIM));
        let mut pick = |ui: &mut egui::Ui, text: &str, on: bool, opt: StrokeOption, key: &str| {
            let r = ui.selectable_label(on, text);
            app.layers.mark(key.into(), r.rect);
            if r.clicked() && !on {
                change = Some(opt);
            }
        };
        pick(
            ui,
            "Continuo",
            dashed.is_none(),
            StrokeOption::Dash([0.0, 0.0]),
            "trazo:continuo",
        );
        pick(
            ui,
            "Discontinuo",
            dashed.is_some() && !dotted,
            StrokeOption::Dash(dashed_preset(w)),
            "trazo:discontinuo",
        );
        pick(
            ui,
            "Punteado",
            dotted,
            StrokeOption::Dots(2.0 * w.max(1.0)),
            "trazo:punteado",
        );
    });
    if let Some([mut on, mut off]) = dashed {
        let (mut c_on, mut c_off) = (false, false);
        ui.horizontal(|ui| {
            if !dotted {
                ui.label(RichText::new("Raya").color(theme::TEXT_DIM));
                c_on = ui
                    .add(
                        egui::DragValue::new(&mut on)
                            .speed(0.1)
                            .range(0.1..=1000.0)
                            .max_decimals(2),
                    )
                    .changed();
            }
            ui.label(RichText::new("Hueco").color(theme::TEXT_DIM));
            c_off = ui
                .add(
                    egui::DragValue::new(&mut off)
                        .speed(0.1)
                        .range(0.1..=1000.0)
                        .max_decimals(2),
                )
                .changed();
        });
        if c_on || c_off {
            change = Some(StrokeOption::Dash([on, off]));
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Extremo").color(theme::TEXT_DIM));
        for (c, text, key) in [
            (Cap::Butt, "Plano", "trazo:extremo-plano"),
            (Cap::Round, "Redondo", "trazo:extremo-redondo"),
            (Cap::Square, "Cuadrado", "trazo:extremo-cuadrado"),
        ] {
            let r = ui.selectable_label(first.cap == c, text);
            app.layers.mark(key.into(), r.rect);
            if r.clicked() && first.cap != c {
                change = Some(StrokeOption::Cap(c));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Unión").color(theme::TEXT_DIM));
        for (j, text, key) in [
            (Join::Miter, "Inglete", "trazo:union-inglete"),
            (Join::Round, "Redonda", "trazo:union-redonda"),
            (Join::Bevel, "Bisel", "trazo:union-bisel"),
        ] {
            let r = ui.selectable_label(first.join == j, text);
            app.layers.mark(key.into(), r.rect);
            if r.clicked() && first.join != j {
                change = Some(StrokeOption::Join(j));
            }
        }
    });
    if let Some(opt) = change {
        let doc = app.edit();
        for id in ids {
            if let Some(s) = doc.get_mut(*id) {
                apply_stroke_option(&mut s.style, opt);
            }
        }
        apply_stroke_option(&mut app.new_style, opt);
    }
}

fn document_props(app: &mut TrazoApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Documento").color(theme::TEXT).strong());
    ui.add_space(6.0);
    let (mut w, mut h) = (app.doc.width, app.doc.height);
    let mut changed = false;
    egui::Grid::new("doc_grid")
        .num_columns(4)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            changed |= drag(ui, "An", &mut w, 1.0, 1.0..=10000.0).changed();
            changed |= drag(ui, "Al", &mut h, 1.0, 1.0..=10000.0).changed();
            ui.end_row();
        });
    if changed {
        let d = app.edit();
        d.width = w;
        d.height = h;
    }
    let mut bg = theme::to_color32(app.doc.background);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Fondo").color(theme::TEXT_DIM));
        if color_button(ui, &mut bg).changed() {
            app.edit().background = theme::from_color32(bg);
        }
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new("La mesa de trabajo es el área que se exporta a SVG y PNG.")
            .color(theme::TEXT_DIM)
            .size(11.5),
    );
}

/// Botón de color con borde de contraste: sin él, una muestra oscura se pierde
/// sobre el panel oscuro (y una clara sobre un tema claro).
fn color_button(ui: &mut egui::Ui, color: &mut Color32) -> egui::Response {
    let r = color_edit_button_srgba(ui, color, Alpha::OnlyBlend);
    ui.painter().rect_stroke(
        r.rect,
        2.0,
        Stroke::new(1.0, theme::TEXT_DIM),
        StrokeKind::Outside,
    );
    r
}
