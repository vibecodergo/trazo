//! Arranque de Trazo. Uso:
//!   trazo [archivo.trazo.json]
//!   trazo --smoke <dir_salida> [archivo.trazo.json]   (prueba de humo)
//!   trazo --capturas <dir_salida>                     (capturas para la documentación)

use eframe::egui;
use std::path::PathBuf;
use trazo::app::{self, TrazoApp};
use trazo::{Document, io};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let capturas_dir = if args.first().map(String::as_str) == Some("--capturas") {
        match args.get(1) {
            Some(d) => Some(PathBuf::from(d)),
            None => {
                println!("CAPTURAS FAIL falta el directorio de salida");
                std::process::exit(1);
            }
        }
    } else {
        None
    };
    let smoke_dir = if args.first().map(String::as_str) == Some("--smoke") {
        match args.get(1) {
            Some(d) => Some(PathBuf::from(d)),
            None => {
                println!("SMOKE FAIL falta el directorio de salida");
                std::process::exit(1);
            }
        }
    } else {
        None
    };
    let file_arg = if capturas_dir.is_some() {
        None
    } else if smoke_dir.is_some() {
        args.get(2)
    } else {
        args.first()
    }
    .map(PathBuf::from);

    let (doc, path, load_error) = match &file_arg {
        Some(p) => match io::load(p) {
            Ok(d) => (d, Some(p.clone()), None),
            Err(e) => {
                if smoke_dir.is_some() {
                    println!("SMOKE FAIL no se pudo abrir {}: {e}", p.display());
                    std::process::exit(1);
                }
                (
                    Document::new(),
                    None,
                    Some(format!("No se pudo abrir {}: {e}", p.display())),
                )
            }
        },
        None if capturas_dir.is_some() => (
            app::capturas::document(),
            Some(PathBuf::from(app::capturas::FILE_NAME)),
            None,
        ),
        None if smoke_dir.is_some() => (app::demo_document(), None, None),
        None => (Document::new(), None, None),
    };

    let mut trazo = TrazoApp::new(doc, path);
    if let Some(e) = load_error {
        trazo.set_error(e);
    }
    if let Some(dir) = &smoke_dir {
        if let Err(e) = std::fs::create_dir_all(dir) {
            println!("SMOKE FAIL no se pudo crear {}: {e}", dir.display());
            std::process::exit(1);
        }
        trazo.smoke = Some(app::smoke::Smoke::new(dir.clone()));
    }

    if let Some(dir) = &capturas_dir {
        if let Err(e) = std::fs::create_dir_all(dir) {
            println!("CAPTURAS FAIL no se pudo crear {}: {e}", dir.display());
            std::process::exit(1);
        }
        trazo.capturas = Some(app::capturas::Capturas::new(dir.clone()));
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Trazo")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Trazo",
        options,
        Box::new(move |cc| {
            app::theme::apply(&cc.egui_ctx);
            Ok(Box::new(trazo))
        }),
    );
    if let Err(e) = result {
        if smoke_dir.is_some() {
            println!("SMOKE FAIL eframe: {e}");
        } else {
            eprintln!("Error al iniciar la ventana: {e}");
        }
        std::process::exit(1);
    }
}
