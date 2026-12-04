//! Modo de humo (`--smoke`): abre la ventana real, simula interacción mediante la
//! API de la app, exporta y captura la pantalla. Herramienta de verificación.

use super::{Action, TrazoApp};
use crate::model::ShapeKind;
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(20);

type Shot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

pub struct Smoke {
    out_dir: PathBuf,
    frame: u32,
    start: Instant,
    shot: Shot,
    requested: bool,
    done: bool,
    svg_len: u64,
    png_len: u64,
}

fn fail(msg: impl std::fmt::Display) -> ! {
    println!("SMOKE FAIL {msg}");
    std::process::exit(1);
}

impl Smoke {
    pub fn new(out_dir: PathBuf) -> Self {
        Smoke {
            out_dir,
            frame: 0,
            start: Instant::now(),
            shot: Arc::new(Mutex::new(None)),
            requested: false,
            done: false,
            svg_len: 0,
            png_len: 0,
        }
    }

    pub fn step(&mut self, app: &mut TrazoApp, ctx: &egui::Context) {
        if self.done {
            return;
        }
        if self.start.elapsed() > TIMEOUT {
            fail("timeout de 20 s");
        }
        self.frame += 1;
        ctx.request_repaint();
        match self.frame {
            5 => self.interact(app),
            // La captura va antes de exportar: así la barra de estado no muestra
            // rutas del sistema de archivos en la imagen.
            9 => {
                let shot = self.shot.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |img| {
                        *shot.lock().expect("mutex") = Some(img);
                    }),
                ));
                self.requested = true;
            }
            _ => {}
        }
        if self.requested {
            let img = self.shot.lock().expect("mutex").take();
            if let Some(img) = img {
                let (w, h) = (img.width(), img.height());
                let path = self.out_dir.join("screenshot.png");
                if let Err(e) = save_color_image(&img, &path) {
                    fail(e);
                }
                self.export(app);
                println!(
                    "SMOKE OK svg={} png={} screenshot={w}x{h}",
                    self.svg_len, self.png_len
                );
                self.done = true;
                // Salida directa en lugar de ViewportCommand::Close: bajo Xvfb, winit
                // 0.30 puede entrar en pánico al consultar la posición de una ventana
                // ya destruida (ver DECISIONES, D12). La verificación ya terminó.
                use std::io::Write;
                let _ = std::io::stdout().flush();
                std::process::exit(0);
            }
        }
    }

    fn interact(&mut self, app: &mut TrazoApp) {
        let n = app.doc.shapes.len();
        if n == 0 {
            fail("el documento no tiene formas");
        }
        let target = app
            .doc
            .shapes
            .iter()
            .find(|s| matches!(s.kind, ShapeKind::Ellipse { .. }))
            .unwrap_or(&app.doc.shapes[0])
            .id;
        app.select_only(target);
        app.run_action(Action::Duplicate);
        if app.doc.shapes.len() != n + 1 || app.selection.len() != 1 || app.selection[0] == target {
            fail("duplicar no creó la copia seleccionada");
        }
        let copy = app.selection[0];
        app.run_action(Action::Undo);
        if app.doc.shapes.len() != n || app.doc.get(copy).is_some() || !app.selection.is_empty() {
            fail("deshacer no eliminó la copia o no limpió la selección");
        }
        app.run_action(Action::Redo);
        if app.doc.shapes.len() != n + 1 || app.doc.get(copy).is_none() {
            fail("rehacer no restauró la copia");
        }
        app.select_only(copy);
    }

    fn export(&mut self, app: &mut TrazoApp) {
        let svg = self.out_dir.join("smoke.svg");
        let png = self.out_dir.join("smoke.png");
        if let Err(e) = app.export_svg_to(&svg) {
            fail(e);
        }
        if let Err(e) = app.export_png_to(&png, 1.0) {
            fail(e);
        }
        let text = std::fs::read_to_string(&svg).unwrap_or_default();
        if !text.contains("<svg") || !text.contains("</svg>") {
            fail("el SVG exportado no es válido");
        }
        let bytes = std::fs::read(&png).unwrap_or_default();
        if tiny_skia::Pixmap::decode_png(&bytes).is_err() {
            fail("el PNG exportado no se puede decodificar");
        }
        self.svg_len = text.len() as u64;
        self.png_len = bytes.len() as u64;
    }
}

/// Guarda una captura de egui como PNG (vía tiny-skia).
pub fn save_color_image(img: &egui::ColorImage, path: &std::path::Path) -> Result<(), String> {
    let (w, h) = (img.width() as u32, img.height() as u32);
    let mut data = Vec::with_capacity(img.pixels().len() * 4);
    for c in img.pixels() {
        data.extend_from_slice(&c.to_array());
    }
    let size = tiny_skia::IntSize::from_wh(w, h).ok_or("captura vacía")?;
    let pm = tiny_skia::Pixmap::from_vec(data, size).ok_or("captura con tamaño inválido")?;
    pm.save_png(path)
        .map_err(|e| format!("no se pudo guardar la captura: {e}"))
}
