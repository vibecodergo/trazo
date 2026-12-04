//! Diálogos modales propios (sin `rfd`, ver D5): ruta de archivo y confirmación.

use super::theme;
use eframe::egui;
use egui::{Key, RichText};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterDiscard {
    New,
    Open,
    /// Cerrar la ventana.
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Open,
    SaveAs,
    ExportSvg,
    ExportPng,
    ConfirmDiscard(AfterDiscard),
}

#[derive(Debug, Clone)]
pub struct Dialog {
    pub kind: DialogKind,
    pub path: String,
    /// Escala de exportación PNG (1x o 2x).
    pub scale: f32,
    pub error: Option<String>,
    focus_requested: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogResult {
    Pending,
    Cancel,
    Accept,
}

impl Dialog {
    /// Muestra un error y devuelve el foco al campo de ruta.
    pub fn set_error(&mut self, err: String) {
        self.error = Some(err);
        self.focus_requested = false;
    }

    pub fn new(kind: DialogKind, path: String) -> Self {
        Dialog {
            kind,
            path,
            scale: 1.0,
            error: None,
            focus_requested: false,
        }
    }

    fn title(&self) -> &'static str {
        match self.kind {
            DialogKind::Open => "Abrir documento",
            DialogKind::SaveAs => "Guardar como",
            DialogKind::ExportSvg => "Exportar SVG",
            DialogKind::ExportPng => "Exportar PNG",
            DialogKind::ConfirmDiscard(_) => "Cambios sin guardar",
        }
    }

    fn accept_label(&self) -> &'static str {
        match self.kind {
            DialogKind::Open => "Abrir",
            DialogKind::SaveAs => "Guardar",
            DialogKind::ExportSvg | DialogKind::ExportPng => "Exportar",
            DialogKind::ConfirmDiscard(_) => "Descartar cambios",
        }
    }
}

/// Añade la extensión por defecto si la ruta no la lleva.
pub fn with_extension(path: &str, ext: &str) -> PathBuf {
    let lower = path.to_lowercase();
    let ok = if ext == ".trazo.json" {
        lower.ends_with(".json")
    } else {
        lower.ends_with(ext)
    };
    if ok {
        PathBuf::from(path)
    } else {
        PathBuf::from(format!("{path}{ext}"))
    }
}

/// Muestra el diálogo y devuelve qué decidió el usuario en este frame.
pub fn show(ctx: &egui::Context, d: &mut Dialog) -> DialogResult {
    let mut result = DialogResult::Pending;
    let frame = egui::Frame::popup(&ctx.global_style())
        .fill(theme::PANEL_BG)
        .stroke(egui::Stroke::new(1.0, theme::BORDER))
        .inner_margin(egui::Margin::same(16));
    egui::Modal::new(egui::Id::unique("trazo_dialog"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.label(
                RichText::new(d.title())
                    .color(theme::TEXT)
                    .strong()
                    .size(15.0),
            );
            ui.add_space(10.0);
            let (esc, enter) =
                ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
            if let DialogKind::ConfirmDiscard(_) = d.kind {
                ui.label("El documento tiene cambios sin guardar. ¿Quieres descartarlos?");
                if enter {
                    result = DialogResult::Accept;
                }
            } else {
                ui.label(RichText::new("Ruta del archivo").color(theme::TEXT_DIM));
                let r =
                    ui.add(egui::TextEdit::singleline(&mut d.path).desired_width(f32::INFINITY));
                if !d.focus_requested {
                    r.request_focus();
                    d.focus_requested = true;
                }
                // Enter acepta si el campo tiene (o acaba de perder) el foco, o si
                // no hay ningún widget enfocado.
                let nothing_focused = ui.memory(|m| m.focused().is_none());
                if enter && (r.lost_focus() || r.has_focus() || nothing_focused) {
                    result = DialogResult::Accept;
                }
                if r.changed() {
                    d.error = None;
                }
                let hint = match d.kind {
                    DialogKind::Open | DialogKind::SaveAs => "Formato .trazo.json",
                    DialogKind::ExportSvg => "Se exporta la mesa de trabajo como .svg",
                    DialogKind::ExportPng => "Se exporta la mesa de trabajo como .png",
                    DialogKind::ConfirmDiscard(_) => "",
                };
                ui.label(RichText::new(hint).color(theme::TEXT_DIM).size(11.5));
                if d.kind == DialogKind::ExportPng {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Escala").color(theme::TEXT_DIM));
                        ui.selectable_value(&mut d.scale, 1.0, "1x");
                        ui.selectable_value(&mut d.scale, 2.0, "2x");
                    });
                }
            }
            if let Some(err) = &d.error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).color(theme::DANGER));
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let accept =
                    egui::Button::new(RichText::new(d.accept_label()).color(theme::PANEL_BG))
                        .fill(theme::ACCENT);
                if ui.add(accept).clicked() {
                    result = DialogResult::Accept;
                }
                if ui.button("Cancelar").clicked() {
                    result = DialogResult::Cancel;
                }
            });
            if esc {
                result = DialogResult::Cancel;
            }
        });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_extensions() {
        assert_eq!(
            with_extension("a", ".trazo.json"),
            PathBuf::from("a.trazo.json")
        );
        assert_eq!(
            with_extension("a.json", ".trazo.json"),
            PathBuf::from("a.json")
        );
        assert_eq!(
            with_extension("dibujo", ".svg"),
            PathBuf::from("dibujo.svg")
        );
        assert_eq!(with_extension("x.PNG", ".png"), PathBuf::from("x.PNG"));
    }
}
