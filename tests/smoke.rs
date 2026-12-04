//! Prueba de humo automatizada: lanza el binario real con `--smoke <dir>` bajo
//! `xvfb-run` (o con el DISPLAY existente). Si no hay ninguno, se omite.
mod common;

use common::check_well_formed;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Mutex;
use tiny_skia::Pixmap;

/// Las ventanas reales se lanzan de una en una (evita carreras de xvfb-run -a).
static SERIAL: Mutex<()> = Mutex::new(());

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/ejemplo.trazo.json");

fn has_xvfb_run() -> bool {
    Command::new("sh")
        .args(["-c", "command -v xvfb-run"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Comando para lanzar el binario con pantalla, o `None` si no hay ninguna.
fn display_command() -> Option<Command> {
    let bin = env!("CARGO_BIN_EXE_trazo");
    if has_xvfb_run() {
        let mut c = Command::new("xvfb-run");
        c.args(["-a", "-s", "-screen 0 1280x800x24", bin]);
        Some(c)
    } else if std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty())
        || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty())
    {
        Some(Command::new(bin))
    } else {
        None
    }
}

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("trazo-smoke-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Ejecuta `trazo --smoke <dir> [doc]`. `None` = omitida por falta de pantalla.
fn run_smoke(dir: &Path, doc: Option<&Path>) -> Option<Output> {
    let Some(mut cmd) = display_command() else {
        println!("SKIP: no hay DISPLAY ni xvfb-run; prueba de humo omitida");
        return None;
    };
    cmd.arg("--smoke").arg(dir);
    if let Some(d) = doc {
        cmd.arg(d);
    }
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = cmd.output().expect("no se pudo lanzar el binario");
    // Fallo intermitente observado 1 vez en ~90 ejecuciones: winit 0.30.13 hace
    // unwrap de XTranslateCoordinates (x11/window.rs:1200, BadWindow) al arrancar
    // bajo Xvfb, antes de que la app haga nada. Solo para esa firma exacta se
    // reintenta una vez (con aviso); cualquier otro fallo cuenta.
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success()
        && !String::from_utf8_lossy(&out.stdout).contains("SMOKE")
        && stderr.contains("x11/window.rs")
        && stderr.contains("panicked")
    {
        println!("AVISO: pánico conocido de winit/X11 al arrancar; se reintenta una vez:\n{}", tail(&stderr, 5));
        out = cmd.output().expect("no se pudo lanzar el binario");
    }
    println!(
        "estado: {:?}\nstdout: {}\nstderr (final): {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim(),
        tail(&String::from_utf8_lossy(&out.stderr), 10)
    );
    Some(out)
}

fn tail(s: &str, n: usize) -> String {
    let v: Vec<&str> = s.lines().collect();
    v[v.len().saturating_sub(n)..].join("\n")
}

fn decode(path: &Path) -> Pixmap {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{}", path.display());
    Pixmap::decode_png(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn rgba(pm: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let c = pm.pixel(x, y).unwrap().demultiply();
    [c.red(), c.green(), c.blue(), c.alpha()]
}

fn assert_ok(out: &Output) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(0), "código de salida; stdout: {stdout}");
    assert!(stdout.contains("SMOKE OK"), "stdout: {stdout}");
    assert!(!stdout.contains("SMOKE FAIL"), "stdout: {stdout}");
    stdout
}

#[test]
fn smoke_demo_document() {
    let dir = tmpdir("demo");
    let Some(out) = run_smoke(&dir, None) else { return };
    assert_ok(&out);

    // SVG
    let svg = std::fs::read_to_string(dir.join("smoke.svg")).expect("smoke.svg");
    check_well_formed(&svg).unwrap_or_else(|e| panic!("SVG mal formado: {e}"));
    for tag in ["<rect", "<ellipse", "<line", "<path"] {
        assert!(svg.contains(tag), "smoke.svg no contiene {tag}");
    }

    // PNG exportado: tamaño de la mesa y algún píxel distinto del fondo
    let demo = trazo::app::demo_document();
    let png = decode(&dir.join("smoke.png"));
    assert_eq!(
        (png.width(), png.height()),
        (demo.width.ceil() as u32, demo.height.ceil() as u32),
        "tamaño de smoke.png"
    );
    let bg = demo.background;
    let bg = [bg.r, bg.g, bg.b, bg.a];
    let mut non_bg = 0usize;
    for y in 0..png.height() {
        for x in 0..png.width() {
            if rgba(&png, x, y) != bg {
                non_bg += 1;
            }
        }
    }
    assert!(non_bg > 0, "smoke.png es todo fondo");
    assert_eq!(rgba(&png, 1, 1), bg, "esquina sup-izq debería ser fondo");

    // Captura de pantalla
    let shot = decode(&dir.join("screenshot.png"));
    assert_eq!((shot.width(), shot.height()), (1280, 800), "tamaño de la captura");
    let first = shot.pixels()[0];
    assert!(shot.pixels().iter().any(|p| *p != first), "la captura es de un solo color");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn smoke_with_fixture_document() {
    let dir = tmpdir("fixture");
    let Some(out) = run_smoke(&dir, Some(Path::new(FIXTURE))) else { return };
    assert_ok(&out);
    let svg = std::fs::read_to_string(dir.join("smoke.svg")).expect("smoke.svg");
    check_well_formed(&svg).unwrap_or_else(|e| panic!("SVG mal formado: {e}"));
    // Nombres del fixture: "Horizonte" está oculta y no se exporta (D10/SVG).
    let doc = trazo::io::load(FIXTURE).unwrap();
    for s in doc.shapes.iter().filter(|s| s.visible && !s.name.is_empty()) {
        let attr = format!("data-name=\"{}\"", trazo::export_svg::escape_xml(&s.name));
        assert!(svg.contains(&attr), "falta {attr} en smoke.svg");
    }
    assert!(svg.contains("data-name=\"Cielo\"") && svg.contains("data-name=\"Colina\""));
    assert!(!svg.contains("Horizonte"), "la forma oculta no debe exportarse");
    let png = decode(&dir.join("smoke.png"));
    assert_eq!((png.width(), png.height()), (640, 480));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn smoke_rejects_future_schema_version() {
    let dir = tmpdir("futuro");
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(FIXTURE).unwrap()).unwrap();
    v["schema_version"] = serde_json::json!(999);
    let bad = dir.join("futuro.trazo.json");
    std::fs::write(&bad, v.to_string()).unwrap();
    let out_dir = dir.join("out");
    let Some(out) = run_smoke(&out_dir, Some(&bad)) else { return };
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_ne!(out.status.code(), Some(0), "debe fallar; stdout: {stdout}");
    assert!(stdout.contains("SMOKE FAIL"), "stdout: {stdout}");
    assert!(!stdout.contains("SMOKE OK"));
    assert!(stdout.contains("999"), "el motivo debe citar la versión: {stdout}");
    assert!(!out_dir.join("smoke.svg").exists(), "no debe exportar nada");
    let _ = std::fs::remove_dir_all(&dir);
}
