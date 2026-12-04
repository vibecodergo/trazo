//! Tema visual de Trazo: oscuro sobrio con acento verde matcha.

use eframe::egui;
use egui::{Color32, CornerRadius, Shadow, Stroke, Theme};

pub const PANEL_BG: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x1c);
pub const CANVAS_BG: Color32 = Color32::from_rgb(0x23, 0x26, 0x25);
pub const BORDER: Color32 = Color32::from_rgb(0x2e, 0x32, 0x30);
pub const TEXT: Color32 = Color32::from_rgb(0xd8, 0xdc, 0xd9);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8a, 0x91, 0x8c);
pub const ACCENT: Color32 = Color32::from_rgb(0x8f, 0xb5, 0x73);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xa3, 0xc7, 0x88);
/// Acento translúcido para fondos de filas/botones activos.
pub const ACCENT_FAINT: Color32 = Color32::from_rgba_premultiplied(0x16, 0x1c, 0x12, 0x28);
/// Fondo de campos de texto.
pub const FIELD_BG: Color32 = Color32::from_rgb(0x14, 0x16, 0x15);
pub const WIDGET_BG: Color32 = Color32::from_rgb(0x25, 0x28, 0x27);
pub const WIDGET_HOVER: Color32 = Color32::from_rgb(0x2c, 0x30, 0x2e);
pub const WIDGET_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x38, 0x35);
pub const DANGER: Color32 = Color32::from_rgb(0xd9, 0x7a, 0x6c);

pub const RADIUS: u8 = 2;

/// Aplica el tema al contexto (modo oscuro, sin animaciones, radio 2 px).
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.style_mut_of(Theme::Dark, |style| {
        style.animation_time = 0.0;
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(6.0, 2.0);
        let r = CornerRadius::same(RADIUS);
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.panel_fill = PANEL_BG;
        v.window_fill = PANEL_BG;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = r;
        v.menu_corner_radius = r;
        v.window_shadow = Shadow::NONE;
        v.popup_shadow = Shadow::NONE;
        v.extreme_bg_color = FIELD_BG;
        v.text_edit_bg_color = Some(FIELD_BG);
        v.faint_bg_color = Color32::from_rgb(0x20, 0x22, 0x21);
        v.weak_text_color = Some(TEXT_DIM);
        v.hyperlink_color = ACCENT_HOVER;
        v.selection.bg_fill = Color32::from_rgb(0x3d, 0x4d, 0x32);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.text_cursor.stroke = Stroke::new(1.5, ACCENT_HOVER);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL_BG;
        w.noninteractive.weak_bg_fill = PANEL_BG;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.bg_fill = WIDGET_BG;
        w.inactive.weak_bg_fill = WIDGET_BG;
        w.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x3a, 0x3f, 0x3c));
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.hovered.bg_fill = WIDGET_HOVER;
        w.hovered.weak_bg_fill = WIDGET_HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x46, 0x4c, 0x48));
        w.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        w.active.bg_fill = WIDGET_ACTIVE;
        w.active.weak_bg_fill = WIDGET_ACTIVE;
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        w.open.bg_fill = WIDGET_ACTIVE;
        w.open.weak_bg_fill = WIDGET_ACTIVE;
        w.open.bg_stroke = Stroke::new(1.0, BORDER);
        w.open.fg_stroke = Stroke::new(1.0, TEXT);
        for wv in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            wv.corner_radius = r;
            wv.expansion = 0.0;
        }
    });
}

/// Convierte un color del modelo (no premultiplicado) a `Color32`.
pub fn to_color32(c: crate::model::Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Convierte un `Color32` (premultiplicado) a color del modelo.
pub fn from_color32(c: Color32) -> crate::model::Color {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    crate::model::Color::rgba(r, g, b, a)
}
