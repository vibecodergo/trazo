//! Interfaz de usuario (egui). El estado vive en `TrazoApp`; toda la lógica del
//! documento se delega en la biblioteca (`ops`, `hit`, `history`, `io`...).

pub mod canvas;
pub mod capturas;
pub mod dialogs;
pub mod icons;
pub mod panels;
pub mod smoke;
pub mod theme;

#[cfg(test)]
mod tests;

use crate::geom::{Rect, Vec2};
use crate::history::History;
use crate::model::{Color, Document, PathNode, Shape, ShapeKind, Style};
use crate::view::Camera;
use crate::{export_png, export_svg, io, ops};
use dialogs::{AfterDiscard, Dialog, DialogKind, DialogResult};
use eframe::egui;
use egui::{Key, Modifiers};
use std::path::{Path, PathBuf};

/// Herramientas del lienzo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Rect,
    Ellipse,
    Line,
    Pen,
}

impl Tool {
    pub const ALL: [Tool; 5] = [
        Tool::Select,
        Tool::Rect,
        Tool::Ellipse,
        Tool::Line,
        Tool::Pen,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Seleccionar (V)",
            Tool::Rect => "Rectángulo (R)",
            Tool::Ellipse => "Elipse (E)",
            Tool::Line => "Línea (L)",
            Tool::Pen => "Ruta (P)",
        }
    }

    pub fn icon(self) -> icons::Icon {
        match self {
            Tool::Select => icons::Icon::Select,
            Tool::Rect => icons::Icon::Rect,
            Tool::Ellipse => icons::Icon::Ellipse,
            Tool::Line => icons::Icon::Line,
            Tool::Pen => icons::Icon::Pen,
        }
    }

    fn key(self) -> Key {
        match self {
            Tool::Select => Key::V,
            Tool::Rect => Key::R,
            Tool::Ellipse => Key::E,
            Tool::Line => Key::L,
            Tool::Pen => Key::P,
        }
    }
}

/// Acciones de menú y de teclado (el mismo camino para ambos).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    ExportSvg,
    ExportPng,
    Undo,
    Redo,
    Duplicate,
    Delete,
    Copy,
    Cut,
    Paste,
    /// Pegar con desplazamiento cero aunque el sitio esté ocupado.
    PasteInPlace,
    Group,
    Ungroup,
    Align(ops::Align),
    Distribute(ops::Axis),
    /// Voltear: `Horizontal` espeja izquierda-derecha, `Vertical` arriba-abajo.
    Flip(ops::Axis),
    /// Girar 90°: `true` a la derecha (sentido horario), `false` a la izquierda.
    Rotate90(bool),
    /// Mostrar u ocultar la rejilla.
    ToggleGrid,
    /// Activar o desactivar el ajuste a la rejilla.
    ToggleSnapGrid,
    /// Mostrar u ocultar las reglas.
    ToggleRulers,
    /// Activar o desactivar el ajuste a las guías.
    ToggleSnapGuides,
    SelectAll,
    Escape,
    Enter,
    FitView,
    SetTool(Tool),
    Nudge(f32, f32),
}

/// Preferencias de rejilla y ajuste. Son de la aplicación, no del documento: no se
/// guardan en el archivo ni entran en el historial.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSettings {
    /// Dibujar la rejilla sobre la mesa (solo en pantalla; nunca en PNG ni SVG).
    pub visible: bool,
    /// Separación de las líneas, en unidades de mundo.
    pub size: f32,
    /// Ajustar al crear, mover y escalar.
    pub snap_grid: bool,
    /// Ajustar a las guías del documento al crear, mover y escalar.
    pub snap_guides: bool,
    /// Mostrar las reglas (18 px arriba y a la izquierda del lienzo).
    pub rulers: bool,
}

impl Default for GridSettings {
    fn default() -> Self {
        GridSettings {
            visible: false,
            size: 10.0,
            snap_grid: false,
            snap_guides: false,
            rulers: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub text: String,
    pub is_error: bool,
}

pub struct TrazoApp {
    pub doc: Document,
    pub history: History,
    pub selection: Vec<u64>,
    pub tool: Tool,
    /// Cámara relativa a la esquina superior izquierda del lienzo, en puntos.
    pub camera: Camera,
    pub camera_ready: bool,
    pub file_path: Option<PathBuf>,
    /// Estilo con el que se crean las formas nuevas.
    pub new_style: Style,
    /// Rejilla y ajuste (preferencias de la aplicación).
    pub grid: GridSettings,
    /// Contador que cambia con cada modificación del documento (caché de render).
    pub doc_gen: u64,
    /// Parte de `doc_gen` debida solo a cambios de guías: no invalidan el render
    /// (las guías se dibujan con el `Painter`), ver `raster_gen`.
    guide_gen: u64,
    pub status: Status,
    pub cursor_world: Option<Vec2>,
    pub canvas: canvas::CanvasState,
    pub layers: panels::LayersState,
    pub dialog: Option<Dialog>,
    /// Portapapeles interno (formas en orden z). No es parte del documento ni del
    /// historial.
    pub clipboard: Vec<Shape>,
    /// SVG que Copiar quiere dejar en el portapapeles del sistema; `show_ui` lo envía
    /// con `Context::copy_text` (así Ctrl+V siempre recibe un `Event::Paste`).
    copy_text_out: Option<String>,
    pub smoke: Option<smoke::Smoke>,
    pub capturas: Option<capturas::Capturas>,
    saved_doc: Document,
    /// Estado del documento antes de la edición en curso (una entrada de historial
    /// por gesto: se confirma al soltar el puntero y sin foco de teclado).
    pending: Option<Document>,
    modified_cache: (u64, bool),
    window_title: String,
    /// Si un campo de texto tenía el foco al final del frame anterior: las teclas
    /// que lo cierran (Esc, Enter) no deben disparar atajos globales.
    text_focus_last_frame: bool,
    /// Widget con foco de teclado al final del frame anterior: si cambia (Tab entre
    /// campos) la edición en curso se confirma, una entrada de historial por campo.
    focus_last_frame: Option<egui::Id>,
    /// El usuario ya confirmó descartar los cambios: la próxima petición de cierre
    /// de la ventana se deja pasar.
    allow_close: bool,
}

impl TrazoApp {
    pub fn new(doc: Document, file_path: Option<PathBuf>) -> Self {
        TrazoApp {
            saved_doc: doc.clone(),
            doc,
            history: History::new(),
            selection: Vec::new(),
            tool: Tool::Select,
            camera: Camera::default(),
            camera_ready: false,
            file_path,
            new_style: Style::default(),
            grid: GridSettings::default(),
            doc_gen: 1,
            guide_gen: 0,
            status: Status::default(),
            cursor_world: None,
            canvas: canvas::CanvasState::default(),
            layers: panels::LayersState::default(),
            dialog: None,
            clipboard: Vec::new(),
            copy_text_out: None,
            smoke: None,
            capturas: None,
            pending: None,
            modified_cache: (0, false),
            window_title: String::new(),
            text_focus_last_frame: false,
            focus_last_frame: None,
            allow_close: false,
        }
    }

    // ---------------------------------------------------------------- edición

    /// Acceso mutable al documento para editarlo. La primera llamada de un gesto
    /// guarda el estado previo; `commit_pending` decide si va al historial.
    pub fn edit(&mut self) -> &mut Document {
        if self.pending.is_none() {
            self.pending = Some(self.doc.clone());
        }
        self.doc_gen += 1;
        &mut self.doc
    }

    /// Como `edit`, pero solo para las guías: entra en el mismo historial por
    /// `commit_pending`, y no invalida la caché de render (`raster_gen`).
    pub fn edit_guides(&mut self) -> &mut Vec<crate::model::Guide> {
        if self.pending.is_none() {
            self.pending = Some(self.doc.clone());
        }
        self.doc_gen += 1;
        self.guide_gen += 1;
        &mut self.doc.guides
    }

    /// Generación del documento relevante para rasterizar: ignora las ediciones de
    /// guías.
    pub fn raster_gen(&self) -> u64 {
        self.doc_gen - self.guide_gen
    }

    /// Cierra la edición en curso: si el documento cambió, registra el estado
    /// previo en el historial.
    pub fn commit_pending(&mut self) {
        if let Some(before) = self.pending.take()
            && before != self.doc
        {
            self.history.record(&before);
        }
    }

    fn maybe_commit(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|m| m.focused());
        let focus_changed = focused != self.focus_last_frame;
        self.focus_last_frame = focused;
        if self.pending.is_none() {
            return;
        }
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        if !pointer_down && (focus_changed || !ctx.egui_wants_keyboard_input()) {
            self.commit_pending();
        }
    }

    pub fn is_modified(&mut self) -> bool {
        if self.modified_cache.0 != self.doc_gen {
            self.modified_cache = (self.doc_gen, self.doc != self.saved_doc);
        }
        self.modified_cache.1
    }

    /// Quita de la selección los ids que ya no existen.
    pub fn prune_selection(&mut self) {
        let doc = &self.doc;
        self.selection.retain(|id| doc.get(*id).is_some());
    }

    pub fn select_only(&mut self, id: u64) {
        self.selection = vec![id];
    }

    pub fn undo(&mut self) {
        self.canvas.cancel_gesture();
        self.commit_pending();
        if self.history.undo(&mut self.doc) {
            self.doc_gen += 1;
            self.prune_selection();
        }
    }

    pub fn redo(&mut self) {
        self.canvas.cancel_gesture();
        self.commit_pending();
        if self.history.redo(&mut self.doc) {
            self.doc_gen += 1;
            self.prune_selection();
        }
    }

    /// Sustituye el documento (nuevo/abrir): limpia historial y selección.
    pub fn replace_document(&mut self, doc: Document, path: Option<PathBuf>) {
        self.canvas.cancel_gesture();
        self.canvas.pen = None;
        self.pending = None;
        self.history.clear();
        self.selection.clear();
        self.saved_doc = doc.clone();
        self.doc = doc;
        self.file_path = path;
        self.doc_gen += 1;
        self.camera_ready = false;
    }

    pub fn file_label(&self) -> String {
        match &self.file_path {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.display().to_string()),
            None => "Sin título".to_string(),
        }
    }

    pub fn set_status(&mut self, text: impl Into<String>) {
        self.status = Status {
            text: text.into(),
            is_error: false,
        };
    }

    pub fn set_error(&mut self, text: impl Into<String>) {
        self.status = Status {
            text: text.into(),
            is_error: true,
        };
    }

    // ------------------------------------------------------- archivo y export

    pub fn open_path(&mut self, path: &Path) -> Result<(), String> {
        let doc = io::load(path).map_err(|e| e.to_string())?;
        self.replace_document(doc, Some(path.to_path_buf()));
        self.set_status(format!("Abierto {}", path.display()));
        Ok(())
    }

    pub fn save_to(&mut self, path: &Path) -> Result<(), String> {
        self.commit_pending();
        io::save(path, &self.doc).map_err(|e| e.to_string())?;
        self.file_path = Some(path.to_path_buf());
        self.saved_doc = self.doc.clone();
        self.modified_cache = (0, false);
        self.set_status(format!("Guardado en {}", path.display()));
        Ok(())
    }

    pub fn export_svg_to(&mut self, path: &Path) -> Result<(), String> {
        export_svg::save_svg(&self.doc, path)?;
        self.set_status(format!("Exportado a {}", path.display()));
        Ok(())
    }

    pub fn export_png_to(&mut self, path: &Path, scale: f32) -> Result<(), String> {
        export_png::export_png(&self.doc, path, scale)?;
        self.set_status(format!("Exportado a {} ({}x)", path.display(), scale));
        Ok(())
    }

    /// Ruta propuesta para un diálogo: misma carpeta y nombre base que el archivo
    /// actual, con la extensión indicada.
    fn suggested_path(&self, ext: &str) -> String {
        let (dir, stem) = match &self.file_path {
            Some(p) => {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let stem = name
                    .strip_suffix(".trazo.json")
                    .or_else(|| name.strip_suffix(".json"))
                    .unwrap_or(&name)
                    .to_string();
                (p.parent().map(Path::to_path_buf).unwrap_or_default(), stem)
            }
            None => (
                std::env::current_dir().unwrap_or_default(),
                "dibujo".to_string(),
            ),
        };
        dir.join(format!("{stem}{ext}")).display().to_string()
    }

    fn open_dialog(&mut self, kind: DialogKind) {
        let path = match kind {
            DialogKind::Open => match &self.file_path {
                Some(p) => p.display().to_string(),
                None => self.suggested_path(".trazo.json"),
            },
            DialogKind::SaveAs => self.suggested_path(".trazo.json"),
            DialogKind::ExportSvg => self.suggested_path(".svg"),
            DialogKind::ExportPng => self.suggested_path(".png"),
            DialogKind::ConfirmDiscard(_) => String::new(),
        };
        self.dialog = Some(Dialog::new(kind, path));
    }

    fn accept_dialog(&mut self, dialog: &Dialog) -> Result<(), String> {
        let raw = dialog.path.trim();
        let need_path = !matches!(dialog.kind, DialogKind::ConfirmDiscard(_));
        if need_path && raw.is_empty() {
            return Err("Escribe una ruta de archivo.".into());
        }
        match dialog.kind {
            DialogKind::Open => self.open_path(Path::new(raw)),
            DialogKind::SaveAs => self.save_to(&dialogs::with_extension(raw, ".trazo.json")),
            DialogKind::ExportSvg => self.export_svg_to(&dialogs::with_extension(raw, ".svg")),
            DialogKind::ExportPng => {
                self.export_png_to(&dialogs::with_extension(raw, ".png"), dialog.scale)
            }
            DialogKind::ConfirmDiscard(AfterDiscard::New) => {
                self.replace_document(Document::new(), None);
                self.set_status("Documento nuevo");
                Ok(())
            }
            DialogKind::ConfirmDiscard(AfterDiscard::Open) => {
                // Se encadena con el diálogo de abrir (se abre tras cerrar éste).
                Ok(())
            }
            DialogKind::ConfirmDiscard(AfterDiscard::Close) => {
                // `show_dialog` envía la orden de cierre.
                self.allow_close = true;
                Ok(())
            }
        }
    }

    // ------------------------------------------------------------- acciones

    pub fn can_edit_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    /// Agrupar aplica con 2 o más formas seleccionadas que no sean ya, todas
    /// juntas, un mismo grupo.
    pub fn can_group(&self) -> bool {
        let mut seen = Vec::new();
        let mut groups: Vec<Option<u64>> = Vec::new();
        for id in &self.selection {
            if let Some(s) = self.doc.get(*id)
                && !seen.contains(id)
            {
                seen.push(*id);
                groups.push(s.group);
            }
        }
        groups.len() >= 2 && !(groups[0].is_some() && groups.iter().all(|g| *g == groups[0]))
    }

    /// Desagrupar aplica si alguna forma seleccionada pertenece a un grupo.
    pub fn can_ungroup(&self) -> bool {
        self.selection
            .iter()
            .filter_map(|id| self.doc.get(*id))
            .any(|s| s.group.is_some())
    }

    /// "Copiada 1 forma" / "Copiadas 3 formas".
    fn count_msg(n: usize, sing: &str, plur: &str) -> String {
        if n == 1 {
            format!("{sing} 1 forma")
        } else {
            format!("{plur} {n} formas")
        }
    }

    /// Copia la selección al portapapeles interno y prepara el SVG para el del
    /// sistema. No toca el historial.
    fn copy_selection(&mut self) {
        let clip = ops::copy_shapes(&self.doc, &self.selection);
        let ids: Vec<u64> = clip.iter().map(|s| s.id).collect();
        // Con solo formas ocultas no hay nada que dibujar: no se manda un SVG vacío
        // al portapapeles del sistema (se conserva lo que hubiera).
        if clip.iter().any(|s| s.visible) {
            self.copy_text_out = Some(export_svg::selection_svg(&self.doc, &ids));
        }
        self.clipboard = clip;
    }

    /// Alinear aplica con 2 o más unidades (grupos o formas sueltas, visibles y
    /// desbloqueadas) en la selección.
    pub fn can_align(&self) -> bool {
        ops::align_unit_count(&self.doc, &self.selection) >= 2
    }

    /// Girar aplica si hay alguna forma seleccionada visible y desbloqueada (D12.4).
    pub fn can_rotate(&self) -> bool {
        ops::movable_bounds(&self.doc, &self.selection).is_some()
    }

    /// Voltear aplica si hay alguna forma seleccionada visible y desbloqueada (D12.4).
    pub fn can_flip(&self) -> bool {
        ops::movable_bounds(&self.doc, &self.selection).is_some()
    }

    /// Distribuir aplica con 3 o más unidades.
    pub fn can_distribute(&self) -> bool {
        ops::align_unit_count(&self.doc, &self.selection) >= 3
    }

    pub fn run_action(&mut self, action: Action) {
        match action {
            Action::New => {
                if self.is_modified() {
                    self.open_dialog(DialogKind::ConfirmDiscard(AfterDiscard::New));
                } else {
                    self.replace_document(Document::new(), None);
                    self.set_status("Documento nuevo");
                }
            }
            Action::Open => {
                if self.is_modified() {
                    self.open_dialog(DialogKind::ConfirmDiscard(AfterDiscard::Open));
                } else {
                    self.open_dialog(DialogKind::Open);
                }
            }
            Action::Save => match self.file_path.clone() {
                Some(p) => {
                    if let Err(e) = self.save_to(&p) {
                        self.set_error(e);
                    }
                }
                None => self.open_dialog(DialogKind::SaveAs),
            },
            Action::SaveAs => self.open_dialog(DialogKind::SaveAs),
            Action::ExportSvg => self.open_dialog(DialogKind::ExportSvg),
            Action::ExportPng => self.open_dialog(DialogKind::ExportPng),
            Action::Undo => self.undo(),
            Action::Redo => self.redo(),
            Action::Duplicate => {
                if self.can_edit_selection() {
                    let ids = self.selection.clone();
                    let new_ids = ops::duplicate(self.edit(), &ids, Vec2::new(10.0, 10.0));
                    self.commit_pending();
                    self.selection = new_ids;
                }
            }
            Action::Delete => {
                if self.can_edit_selection() {
                    let ids = std::mem::take(&mut self.selection);
                    ops::delete(self.edit(), &ids);
                    self.commit_pending();
                }
            }
            Action::Copy => {
                if self.can_edit_selection() {
                    self.copy_selection();
                    let n = self.clipboard.len();
                    self.set_status(Self::count_msg(n, "Copiada", "Copiadas"));
                }
            }
            Action::Cut => {
                if self.can_edit_selection() {
                    self.copy_selection();
                    let ids = std::mem::take(&mut self.selection);
                    ops::delete(self.edit(), &ids);
                    self.commit_pending();
                    let n = self.clipboard.len();
                    self.set_status(Self::count_msg(n, "Cortada", "Cortadas"));
                }
            }
            Action::Paste => {
                if self.clipboard.is_empty() {
                    self.set_status("El portapapeles de Trazo está vacío");
                } else {
                    let clip = self.clipboard.clone();
                    let offset = ops::paste_offset(&self.doc, &clip);
                    self.selection = ops::paste(self.edit(), &clip, offset);
                    self.commit_pending();
                    let n = self.selection.len();
                    self.set_status(Self::count_msg(n, "Pegada", "Pegadas"));
                }
            }
            Action::PasteInPlace => {
                if self.clipboard.is_empty() {
                    self.set_status("El portapapeles de Trazo está vacío");
                } else {
                    let clip = self.clipboard.clone();
                    self.selection = ops::paste(self.edit(), &clip, Vec2::ZERO);
                    self.commit_pending();
                    let n = self.selection.len();
                    let msg = Self::count_msg(n, "Pegada", "Pegadas");
                    self.set_status(format!("{msg} en su sitio"));
                }
            }
            Action::Group => {
                if self.can_group() {
                    let ids = self.selection.clone();
                    if ops::group(self.edit(), &ids).is_some() {
                        self.selection = ops::expand_to_groups(&self.doc, &ids);
                        let n = self.selection.len();
                        self.set_status(format!("Agrupadas {n} formas"));
                    }
                    self.commit_pending();
                }
            }
            Action::Ungroup => {
                if self.can_ungroup() {
                    let ids = ops::expand_to_groups(&self.doc, &self.selection);
                    if ops::ungroup(self.edit(), &ids) {
                        self.selection = ids;
                        self.set_status("Grupo deshecho");
                    }
                    self.commit_pending();
                }
            }
            Action::Align(how) => {
                if self.can_align() {
                    let ids = self.selection.clone();
                    let changed = ops::align(self.edit(), &ids, how);
                    self.commit_pending();
                    let (done, already) = match how {
                        ops::Align::Left => ("Alineado a la izquierda", "izquierda"),
                        ops::Align::CenterH => ("Centrado horizontalmente", "centro"),
                        ops::Align::Right => ("Alineado a la derecha", "derecha"),
                        ops::Align::Top => ("Alineado arriba", "arriba"),
                        ops::Align::CenterV => ("Centrado verticalmente", "centro"),
                        ops::Align::Bottom => ("Alineado abajo", "abajo"),
                    };
                    if changed {
                        self.set_status(done);
                    } else {
                        self.set_status(format!("Ya estaban alineadas ({already})"));
                    }
                }
            }
            Action::Distribute(axis) => {
                if self.can_distribute() {
                    let ids = self.selection.clone();
                    let changed = ops::distribute(self.edit(), &ids, axis);
                    self.commit_pending();
                    let dir = match axis {
                        ops::Axis::Horizontal => "horizontalmente",
                        ops::Axis::Vertical => "verticalmente",
                    };
                    if changed {
                        self.set_status(format!("Distribuido {dir}"));
                    } else {
                        self.set_status(format!("Ya estaban distribuidas {dir}"));
                    }
                }
            }
            Action::Flip(axis) => {
                if self.can_flip() {
                    let ids = self.selection.clone();
                    ops::flip(self.edit(), &ids, axis);
                    self.commit_pending();
                    self.set_status(match axis {
                        ops::Axis::Horizontal => "Volteado en horizontal",
                        ops::Axis::Vertical => "Volteado en vertical",
                    });
                }
            }
            Action::Rotate90(right) => {
                let ids = self.selection.clone();
                if let Some(b) = ops::movable_bounds(&self.doc, &ids) {
                    let quarter = std::f32::consts::FRAC_PI_2;
                    let angle = if right { quarter } else { -quarter };
                    ops::rotate(self.edit(), &ids, b.center(), angle);
                    self.commit_pending();
                    self.set_status(if right {
                        "Girado 90° a la derecha"
                    } else {
                        "Girado 90° a la izquierda"
                    });
                }
            }
            Action::ToggleGrid => {
                self.grid.visible = !self.grid.visible;
                self.set_status(if self.grid.visible {
                    "Rejilla visible"
                } else {
                    "Rejilla oculta"
                });
            }
            Action::ToggleSnapGrid => {
                self.grid.snap_grid = !self.grid.snap_grid;
                self.set_status(if self.grid.snap_grid {
                    "Ajuste a la rejilla activado"
                } else {
                    "Ajuste a la rejilla desactivado"
                });
            }
            Action::ToggleRulers => {
                self.grid.rulers = !self.grid.rulers;
                self.set_status(if self.grid.rulers {
                    "Reglas visibles"
                } else {
                    "Reglas ocultas"
                });
            }
            Action::ToggleSnapGuides => {
                self.grid.snap_guides = !self.grid.snap_guides;
                self.set_status(if self.grid.snap_guides {
                    "Ajuste a las guías activado"
                } else {
                    "Ajuste a las guías desactivado"
                });
            }
            Action::SelectAll => {
                self.selection = self
                    .doc
                    .shapes
                    .iter()
                    .filter(|s| s.visible && !s.locked)
                    .map(|s| s.id)
                    .collect();
            }
            Action::Escape => {
                if self.canvas.pen.is_some() {
                    canvas::pen_escape(self);
                } else {
                    self.selection.clear();
                }
            }
            Action::Enter => {
                if self.canvas.pen.is_some() {
                    canvas::finish_pen(self, false);
                }
            }
            Action::FitView => self.camera_ready = false,
            Action::SetTool(t) => self.set_tool(t),
            Action::Nudge(dx, dy) => {
                if self.can_edit_selection() {
                    let ids = self.selection.clone();
                    ops::translate(self.edit(), &ids, Vec2::new(dx, dy));
                    self.commit_pending();
                }
            }
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        if self.tool == Tool::Pen && tool != Tool::Pen && self.canvas.pen.is_some() {
            canvas::finish_pen(self, false);
        }
        self.canvas.cancel_gesture();
        self.tool = tool;
    }

    /// Atajos de teclado (solo si no hay un diálogo abierto ni un campo de texto
    /// con foco).
    fn collect_shortcuts(&self, ctx: &egui::Context) -> Vec<Action> {
        if self.dialog.is_some() || self.text_focus_last_frame || ctx.egui_wants_keyboard_input() {
            return Vec::new();
        }
        let cs = Modifiers::COMMAND | Modifiers::SHIFT;
        let c = Modifiers::COMMAND;
        let n = Modifiers::NONE;
        ctx.input_mut(|i| {
            let mut out = Vec::new();
            // Con `clipboard_shortcuts` (por defecto) Ctrl+C/X/V no llegan como
            // `Event::Key` sino como estos eventos (ver D13).
            for ev in &i.events {
                match ev {
                    egui::Event::Copy => out.push(Action::Copy),
                    egui::Event::Cut => out.push(Action::Cut),
                    egui::Event::Paste(_) | egui::Event::PasteImage(_) => out.push(Action::Paste),
                    _ => {}
                }
            }
            // Primero las combinaciones con Mayús (la comparación es "lógica").
            // Ctrl+Mayús+V no es un comando de pegado para egui-winit (exige solo
            // Ctrl): llega como `Event::Key` y no como `Event::Paste` (D17).
            if i.consume_key(cs, Key::V) {
                out.push(Action::PasteInPlace);
            }
            // Ctrl+K / Ctrl+Mayús+K: mostrar reglas / ajustar a las guías.
            if i.consume_key(cs, Key::K) {
                out.push(Action::ToggleSnapGuides);
            }
            // Ctrl+J / Ctrl+Mayús+J: mostrar rejilla / ajustar a la rejilla.
            if i.consume_key(cs, Key::J) {
                out.push(Action::ToggleSnapGrid);
            }
            // Ctrl+R / Ctrl+Mayús+R: girar 90° a la derecha / a la izquierda.
            if i.consume_key(cs, Key::R) {
                out.push(Action::Rotate90(false));
            }
            if i.consume_key(cs, Key::S) {
                out.push(Action::SaveAs);
            }
            if i.consume_key(cs, Key::E) {
                out.push(Action::ExportPng);
            }
            if i.consume_key(cs, Key::Z) {
                out.push(Action::Redo);
            }
            if i.consume_key(cs, Key::G) {
                out.push(Action::Ungroup);
            }
            let pairs = [
                (Key::N, Action::New),
                (Key::O, Action::Open),
                (Key::S, Action::Save),
                (Key::E, Action::ExportSvg),
                (Key::Z, Action::Undo),
                (Key::Y, Action::Redo),
                (Key::D, Action::Duplicate),
                (Key::G, Action::Group),
                (Key::A, Action::SelectAll),
                (Key::R, Action::Rotate90(true)),
                (Key::J, Action::ToggleGrid),
                (Key::K, Action::ToggleRulers),
                (Key::Num0, Action::FitView),
            ];
            for (k, a) in pairs {
                if i.consume_key(c, k) {
                    out.push(a);
                }
            }
            if i.modifiers.command || i.modifiers.alt {
                return out;
            }
            if i.consume_key(n, Key::Delete) || i.consume_key(n, Key::Backspace) {
                out.push(Action::Delete);
            }
            if i.consume_key(n, Key::Escape) {
                out.push(Action::Escape);
            }
            if i.consume_key(n, Key::Enter) {
                out.push(Action::Enter);
            }
            // Mayús+H / Mayús+V: voltear. No chocan con las herramientas (V es
            // Seleccionar, pero solo sin Mayús) ni con las flechas.
            if i.consume_key(Modifiers::SHIFT, Key::H) {
                out.push(Action::Flip(ops::Axis::Horizontal));
            }
            if i.consume_key(Modifiers::SHIFT, Key::V) {
                out.push(Action::Flip(ops::Axis::Vertical));
            }
            let step = if i.modifiers.shift { 10.0 } else { 1.0 };
            for (k, dx, dy) in [
                (Key::ArrowLeft, -step, 0.0),
                (Key::ArrowRight, step, 0.0),
                (Key::ArrowUp, 0.0, -step),
                (Key::ArrowDown, 0.0, step),
            ] {
                if i.consume_key(n, k) {
                    out.push(Action::Nudge(dx, dy));
                }
            }
            for t in Tool::ALL {
                if !i.modifiers.shift && i.consume_key(n, t.key()) {
                    out.push(Action::SetTool(t));
                }
            }
            out
        })
    }

    fn show_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        match dialogs::show(ctx, &mut dialog) {
            DialogResult::Pending => self.dialog = Some(dialog),
            DialogResult::Cancel => {}
            DialogResult::Accept => match self.accept_dialog(&dialog) {
                Ok(()) => match dialog.kind {
                    DialogKind::ConfirmDiscard(AfterDiscard::Open) => {
                        self.open_dialog(DialogKind::Open)
                    }
                    DialogKind::ConfirmDiscard(AfterDiscard::Close) => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                    }
                    _ => {}
                },
                Err(e) => {
                    dialog.set_error(e);
                    self.dialog = Some(dialog);
                }
            },
        }
    }

    /// Cierre de la ventana con cambios sin guardar: se cancela y se pregunta.
    /// En modo de humo el cierre nunca se bloquea.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        if !requested || self.allow_close || self.smoke.is_some() || self.capturas.is_some() {
            return;
        }
        self.commit_pending();
        if self.is_modified() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.open_dialog(DialogKind::ConfirmDiscard(AfterDiscard::Close));
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let mark = if self.is_modified() { "*" } else { "" };
        let title = format!("{}{} — Trazo", self.file_label(), mark);
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let mut actions = Vec::new();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Archivo", |ui| {
                let items = [
                    ("Nuevo", "Ctrl+N", Action::New),
                    ("Abrir…", "Ctrl+O", Action::Open),
                    ("Guardar", "Ctrl+S", Action::Save),
                    ("Guardar como…", "Ctrl+Mayús+S", Action::SaveAs),
                ];
                for (label, sc, a) in items {
                    if ui.add(egui::Button::new(label).shortcut_text(sc)).clicked() {
                        actions.push(a);
                        ui.close();
                    }
                }
                ui.separator();
                for (label, sc, a) in [
                    ("Exportar SVG…", "Ctrl+E", Action::ExportSvg),
                    ("Exportar PNG…", "Ctrl+Mayús+E", Action::ExportPng),
                ] {
                    if ui.add(egui::Button::new(label).shortcut_text(sc)).clicked() {
                        actions.push(a);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Editar", |ui| {
                let has_sel = !self.selection.is_empty();
                let items = [
                    ("Deshacer", "Ctrl+Z", Action::Undo, self.history.can_undo()),
                    (
                        "Rehacer",
                        "Ctrl+Mayús+Z",
                        Action::Redo,
                        self.history.can_redo(),
                    ),
                    ("Duplicar", "Ctrl+D", Action::Duplicate, has_sel),
                    ("Eliminar", "Supr", Action::Delete, has_sel),
                    ("Copiar", "Ctrl+C", Action::Copy, has_sel),
                    ("Cortar", "Ctrl+X", Action::Cut, has_sel),
                    ("Pegar", "Ctrl+V", Action::Paste, !self.clipboard.is_empty()),
                    (
                        "Pegar en el mismo sitio",
                        "Ctrl+Mayús+V",
                        Action::PasteInPlace,
                        !self.clipboard.is_empty(),
                    ),
                    ("Agrupar", "Ctrl+G", Action::Group, self.can_group()),
                    (
                        "Desagrupar",
                        "Ctrl+Mayús+G",
                        Action::Ungroup,
                        self.can_ungroup(),
                    ),
                ];
                for (label, sc, a, enabled) in items {
                    if ui
                        .add_enabled(enabled, egui::Button::new(label).shortcut_text(sc))
                        .clicked()
                    {
                        actions.push(a);
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .add(egui::Button::new("Seleccionar todo").shortcut_text("Ctrl+A"))
                    .clicked()
                {
                    actions.push(Action::SelectAll);
                    ui.close();
                }
                if ui
                    .add(egui::Button::new("Ajustar vista a la mesa").shortcut_text("Ctrl+0"))
                    .clicked()
                {
                    actions.push(Action::FitView);
                    ui.close();
                }
            });
            ui.menu_button("Objeto", |ui| {
                let align_items = [
                    ("Alinear a la izquierda", ops::Align::Left),
                    ("Centrar horizontalmente", ops::Align::CenterH),
                    ("Alinear a la derecha", ops::Align::Right),
                    ("Alinear arriba", ops::Align::Top),
                    ("Centrar verticalmente", ops::Align::CenterV),
                    ("Alinear abajo", ops::Align::Bottom),
                ];
                let can_align = self.can_align();
                for (label, how) in align_items {
                    if ui
                        .add_enabled(can_align, egui::Button::new(label))
                        .clicked()
                    {
                        actions.push(Action::Align(how));
                        ui.close();
                    }
                }
                ui.separator();
                let can_dist = self.can_distribute();
                for (label, axis) in [
                    ("Distribuir horizontalmente", ops::Axis::Horizontal),
                    ("Distribuir verticalmente", ops::Axis::Vertical),
                ] {
                    if ui.add_enabled(can_dist, egui::Button::new(label)).clicked() {
                        actions.push(Action::Distribute(axis));
                        ui.close();
                    }
                }
                ui.separator();
                let can_flip = self.can_flip();
                for (label, sc, axis) in [
                    ("Voltear en horizontal", "Mayús+H", ops::Axis::Horizontal),
                    ("Voltear en vertical", "Mayús+V", ops::Axis::Vertical),
                ] {
                    if ui
                        .add_enabled(can_flip, egui::Button::new(label).shortcut_text(sc))
                        .clicked()
                    {
                        actions.push(Action::Flip(axis));
                        ui.close();
                    }
                }
                ui.separator();
                let can_rotate = self.can_rotate();
                for (label, sc, right) in [
                    ("Girar 90° a la derecha", "Ctrl+R", true),
                    ("Girar 90° a la izquierda", "Ctrl+Mayús+R", false),
                ] {
                    if ui
                        .add_enabled(can_rotate, egui::Button::new(label).shortcut_text(sc))
                        .clicked()
                    {
                        actions.push(Action::Rotate90(right));
                        ui.close();
                    }
                }
            });
            ui.menu_button("Ver", |ui| {
                for (label, sc, on, a) in [
                    (
                        "Mostrar rejilla",
                        "Ctrl+J",
                        self.grid.visible,
                        Action::ToggleGrid,
                    ),
                    (
                        "Ajustar a la rejilla",
                        "Ctrl+Mayús+J",
                        self.grid.snap_grid,
                        Action::ToggleSnapGrid,
                    ),
                    (
                        "Mostrar reglas",
                        "Ctrl+K",
                        self.grid.rulers,
                        Action::ToggleRulers,
                    ),
                    (
                        "Ajustar a las guías",
                        "Ctrl+Mayús+K",
                        self.grid.snap_guides,
                        Action::ToggleSnapGuides,
                    ),
                ] {
                    if ui
                        .add(egui::Button::new(label).shortcut_text(sc).selected(on))
                        .clicked()
                    {
                        actions.push(a);
                        ui.close();
                    }
                }
            });
            ui.add_space(12.0);
            let modified = self.is_modified();
            ui.label(egui::RichText::new(self.file_label()).color(theme::TEXT));
            if modified {
                ui.label(egui::RichText::new("*").color(theme::ACCENT))
                    .on_hover_text("Cambios sin guardar");
            }
        });
        for a in actions {
            self.run_action(a);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            for t in Tool::ALL {
                if icons::icon_button(ui, t.icon(), self.tool == t, 30.0, t.label()).clicked() {
                    self.set_tool(t);
                }
                ui.add_space(2.0);
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let color = if self.status.is_error {
                theme::DANGER
            } else {
                theme::TEXT_DIM
            };
            ui.label(egui::RichText::new(&self.status.text).color(color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let coords = match self.cursor_world {
                    Some(p) => format!("x {:.1}   y {:.1}", p.x, p.y),
                    None => "x –   y –".to_string(),
                };
                ui.label(
                    egui::RichText::new(coords)
                        .color(theme::TEXT_DIM)
                        .monospace(),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("{:.0} %", self.camera.zoom * 100.0))
                        .color(theme::TEXT_DIM),
                );
                ui.separator();
                let n = self.selection.len();
                if n > 0 {
                    let txt = if n == 1 {
                        "1 seleccionada".to_string()
                    } else {
                        format!("{n} seleccionadas")
                    };
                    ui.label(egui::RichText::new(txt).color(theme::TEXT_DIM));
                }
            });
        });
    }
}

impl eframe::App for TrazoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show_ui(ui);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(mut c) = self.capturas.take() {
            c.step(self, ctx, raw_input);
            self.capturas = Some(c);
        }
    }
}

impl TrazoApp {
    /// Dibuja toda la interfaz para un frame (separado de `eframe::App` para poder
    /// probarlo sin ventana con `egui::Context::run_ui`).
    pub fn show_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        for a in self.collect_shortcuts(&ctx) {
            self.run_action(a);
        }

        let bar_frame = egui::Frame::new()
            .fill(theme::PANEL_BG)
            .inner_margin(egui::Margin::symmetric(8, 3));
        egui::Panel::top("top_bar")
            .frame(bar_frame)
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status_bar")
            .frame(bar_frame)
            .show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("toolbar")
            .resizable(false)
            .exact_size(44.0)
            .frame(egui::Frame::new().fill(theme::PANEL_BG))
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::right("side_panel")
            .resizable(true)
            .default_size(270.0)
            .min_size(230.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL_BG)
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| panels::side_panel(self, ui));
        egui::CentralPanel::no_frame().show(ui, |ui| canvas::show(self, ui));

        if let Some(svg) = self.copy_text_out.take() {
            ctx.copy_text(svg);
        }

        self.handle_close_request(&ctx);
        self.show_dialog(&ctx);
        self.maybe_commit(&ctx);
        self.update_title(&ctx);
        self.text_focus_last_frame = ctx.egui_wants_keyboard_input();

        if let Some(mut s) = self.smoke.take() {
            s.step(self, &ctx);
            self.smoke = Some(s);
        }
    }
}

/// Documento de ejemplo construido en código (lo usa el modo de humo).
pub fn demo_document() -> Document {
    let mut d = Document::new();
    d.background = Color::rgb(0xf4, 0xf1, 0xea);
    let ink = Color::rgb(0x2f, 0x48, 0x58);
    d.add(
        ShapeKind::Rect {
            rect: Rect::from_xywh(70.0, 70.0, 300.0, 190.0),
        },
        Style {
            fill: Some(ink),
            stroke: None,
            stroke_width: 0.0,
            ..Style::default()
        },
    );
    d.add(
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(440.0, 60.0, 240.0, 240.0),
        },
        Style {
            fill: Some(Color::rgb(0x8f, 0xb5, 0x73)),
            stroke: Some(Color::rgb(0x4d, 0x6b, 0x3c)),
            stroke_width: 3.0,
            ..Style::default()
        },
    );
    d.add(
        ShapeKind::Line {
            a: Vec2::new(70.0, 340.0),
            b: Vec2::new(730.0, 340.0),
        },
        Style {
            fill: None,
            stroke: Some(ink),
            stroke_width: 4.0,
            ..Style::default()
        },
    );
    let nodes = vec![
        PathNode {
            p: Vec2::new(110.0, 500.0),
            c_in: Some(Vec2::new(90.0, 560.0)),
            c_out: Some(Vec2::new(130.0, 440.0)),
        },
        PathNode {
            p: Vec2::new(330.0, 410.0),
            c_in: Some(Vec2::new(240.0, 400.0)),
            c_out: Some(Vec2::new(420.0, 420.0)),
        },
        PathNode {
            p: Vec2::new(560.0, 470.0),
            c_in: Some(Vec2::new(480.0, 400.0)),
            c_out: Some(Vec2::new(640.0, 540.0)),
        },
        PathNode::corner(Vec2::new(700.0, 420.0)),
        PathNode {
            p: Vec2::new(620.0, 560.0),
            c_in: Some(Vec2::new(700.0, 560.0)),
            c_out: Some(Vec2::new(500.0, 560.0)),
        },
        PathNode {
            p: Vec2::new(300.0, 540.0),
            c_in: Some(Vec2::new(400.0, 580.0)),
            c_out: Some(Vec2::new(200.0, 500.0)),
        },
    ];
    d.add(
        ShapeKind::Path {
            nodes,
            closed: true,
        },
        Style {
            fill: Some(Color::rgba(0xe0, 0x7a, 0x5f, 0xe6)),
            stroke: Some(ink),
            stroke_width: 2.0,
            ..Style::default()
        },
    );
    d
}
