//! Modo de capturas (`--capturas <dir>`): abre la ventana real con la app real y
//! la lleva a cada estado con eventos de entrada sintéticos (ratón, teclado,
//! rueda) inyectados en `eframe::App::raw_input_hook`, que pasan por el mismo
//! `show_ui` que usa una persona. En cada estado pide una captura de pantalla de
//! egui y la guarda como PNG. Herramienta de documentación: genera `docs/capturas`.

use super::smoke::save_color_image;
use super::{Action, Tool, TrazoApp};
use crate::geom::{Rect, Vec2};
use crate::model::{Color, Document, PathNode, ShapeKind, Style};
use crate::ops;
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(180);

/// Nombre ficticio del archivo abierto: sin carpeta, para que ninguna ruta del
/// sistema aparezca en la interfaz.
pub const FILE_NAME: &str = "escena-ejemplo.trazo.json";

type Shot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;
type Act = Box<dyn FnOnce(&mut TrazoApp) -> Vec<Step>>;

pub enum Step {
    /// Eventos de entrada para un frame.
    Ev(Vec<Event>),
    /// Espera de N frames sin eventos.
    Frames(u32),
    /// Espera de tiempo real (para que se asienten las caches de render).
    Wait(f64),
    /// Cambia los modificadores que acompañan a los eventos siguientes.
    Mods(Modifiers),
    /// Acción sobre la app; devuelve los pasos que se ejecutan a continuación.
    Act(Act),
    /// Captura de pantalla con este nombre de archivo.
    Shot(&'static str),
}

pub struct Capturas {
    out_dir: PathBuf,
    queue: VecDeque<Step>,
    start: Instant,
    mods: Modifiers,
    frames_left: u32,
    wait_until: Option<Instant>,
    shot: Shot,
    pending_shot: Option<&'static str>,
    saved: Vec<&'static str>,
}

fn fail(msg: impl std::fmt::Display) -> ! {
    println!("CAPTURAS FAIL {msg}");
    std::process::exit(1);
}

// ------------------------------------------------------------ documentos

fn style(fill: Option<Color>, stroke: Option<Color>, w: f32) -> Style {
    Style {
        fill,
        stroke,
        stroke_width: w,
        ..Style::default()
    }
}

fn smooth(p: Vec2, cin: Vec2, cout: Vec2) -> PathNode {
    PathNode {
        p,
        c_in: Some(cin),
        c_out: Some(cout),
    }
}

/// Documento de ejemplo con formas variadas y nombres descriptivos.
pub fn document() -> Document {
    let mut d = Document::new();
    d.background = Color::rgb(0xfb, 0xf8, 0xf1);
    let ink = Color::rgb(0x2f, 0x48, 0x58);
    let mut add = |name: &str, kind: ShapeKind, st: Style| {
        let id = d.add(kind, st);
        d.get_mut(id).expect("existe").name = name.to_string();
    };
    add(
        "Cielo",
        ShapeKind::Rect {
            rect: Rect::from_xywh(40.0, 40.0, 720.0, 300.0),
        },
        style(Some(Color::rgb(0xcf, 0xe3, 0xf0)), None, 0.0),
    );
    add(
        "Sol",
        ShapeKind::Ellipse {
            rect: Rect::from_xywh(560.0, 70.0, 110.0, 110.0),
        },
        style(
            Some(Color::rgb(0xf2, 0xc1, 0x4e)),
            Some(Color::rgb(0xc9, 0x8f, 0x1a)),
            3.0,
        ),
    );
    add(
        "Colina",
        ShapeKind::Path {
            nodes: vec![
                smooth(
                    Vec2::new(40.0, 330.0),
                    Vec2::new(40.0, 330.0),
                    Vec2::new(200.0, 270.0),
                ),
                smooth(
                    Vec2::new(430.0, 300.0),
                    Vec2::new(330.0, 300.0),
                    Vec2::new(560.0, 300.0),
                ),
                smooth(
                    Vec2::new(760.0, 340.0),
                    Vec2::new(680.0, 300.0),
                    Vec2::new(760.0, 340.0),
                ),
                PathNode::corner(Vec2::new(760.0, 560.0)),
                PathNode::corner(Vec2::new(40.0, 560.0)),
            ],
            closed: true,
        },
        style(
            Some(Color::rgb(0x8f, 0xb5, 0x73)),
            Some(Color::rgb(0x4d, 0x6b, 0x3c)),
            2.0,
        ),
    );
    add(
        "Casa",
        ShapeKind::Rect {
            rect: Rect::from_xywh(140.0, 340.0, 170.0, 120.0),
        },
        style(Some(Color::rgb(0xe0, 0x7a, 0x5f)), Some(ink), 2.0),
    );
    add(
        "Tejado",
        ShapeKind::Path {
            nodes: vec![
                PathNode::corner(Vec2::new(120.0, 340.0)),
                PathNode::corner(Vec2::new(225.0, 255.0)),
                PathNode::corner(Vec2::new(330.0, 340.0)),
            ],
            closed: true,
        },
        style(Some(Color::rgb(0x3d, 0x40, 0x5b)), Some(ink), 2.0),
    );
    add(
        "Camino",
        ShapeKind::Line {
            a: Vec2::new(225.0, 460.0),
            b: Vec2::new(380.0, 550.0),
        },
        style(None, Some(Color::rgb(0xb5, 0x8b, 0x5a)), 8.0),
    );
    add(
        "Río",
        ShapeKind::Path {
            nodes: vec![
                smooth(
                    Vec2::new(470.0, 400.0),
                    Vec2::new(440.0, 380.0),
                    Vec2::new(520.0, 420.0),
                ),
                smooth(
                    Vec2::new(600.0, 470.0),
                    Vec2::new(560.0, 440.0),
                    Vec2::new(650.0, 500.0),
                ),
                smooth(
                    Vec2::new(700.0, 545.0),
                    Vec2::new(680.0, 520.0),
                    Vec2::new(720.0, 555.0),
                ),
            ],
            closed: false,
        },
        style(None, Some(Color::rgb(0x4a, 0x90, 0xd9)), 7.0),
    );
    d
}

// ------------------------------------------------------------ pasos de entrada

fn world_pos(app: &TrazoApp, w: (f32, f32)) -> Pos2 {
    let s = app.camera.world_to_screen(Vec2::new(w.0, w.1));
    app.canvas.origin + egui::vec2(s.x, s.y)
}

fn moved(p: Pos2) -> Step {
    Step::Ev(vec![Event::PointerMoved(p)])
}

fn button(p: Pos2, pressed: bool) -> Step {
    Step::Ev(vec![
        Event::PointerMoved(p),
        Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ])
}

fn click(p: Pos2) -> Vec<Step> {
    vec![
        moved(p),
        Step::Frames(2),
        button(p, true),
        button(p, false),
        Step::Frames(2),
    ]
}

/// Pulsar en `a`, arrastrar hasta `b` y mantener pulsado.
fn drag_hold(a: Pos2, b: Pos2) -> Vec<Step> {
    let mut v = vec![moved(a), Step::Frames(2), button(a, true), Step::Frames(1)];
    for i in 1..=8 {
        v.push(moved(a + (b - a) * (i as f32 / 8.0)));
    }
    v.push(Step::Frames(3));
    v
}

fn release(p: Pos2) -> Vec<Step> {
    vec![button(p, false), Step::Frames(2)]
}

fn drag(a: Pos2, b: Pos2) -> Vec<Step> {
    let mut v = drag_hold(a, b);
    v.extend(release(b));
    v
}

fn act(f: impl FnOnce(&mut TrazoApp) -> Vec<Step> + 'static) -> Step {
    Step::Act(Box::new(f))
}

fn act0(f: impl FnOnce(&mut TrazoApp) + 'static) -> Step {
    act(|app| {
        f(app);
        vec![]
    })
}

/// Sustituye el documento por `doc` con el nombre de archivo ficticio.
fn load(app: &mut TrazoApp, doc: Document, named: bool) {
    let path = named.then(|| PathBuf::from(FILE_NAME));
    app.replace_document(doc, path);
    app.set_tool(Tool::Select);
    app.set_status("");
}

fn shot(name: &'static str) -> Vec<Step> {
    vec![Step::Wait(0.4), Step::Shot(name)]
}

fn shape_id(app: &TrazoApp, name: &str) -> u64 {
    app.doc
        .shapes
        .iter()
        .find(|s| s.name == name)
        .map(|s| s.id)
        .unwrap_or_else(|| fail(format!("no existe la forma {name}")))
}

fn rect_of(app: &TrazoApp, key: &str) -> egui::Rect {
    app.layers
        .rect_of(key)
        .unwrap_or_else(|| fail(format!("no hay control {key}")))
}

/// Guion completo, en el orden de ejecución.
fn script() -> VecDeque<Step> {
    let mut q: Vec<Step> = Vec::new();
    q.push(Step::Wait(0.5));

    // 01 Vista general: documento de ejemplo con la casa seleccionada.
    q.push(act(|app| {
        load(app, document(), true);
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let p = world_pos(app, (225.0, 420.0));
        let mut v = click(p);
        v.push(moved(Pos2::new(1.0, 1.0)));
        v.extend(shot("01-vista-general.png"));
        v
    }));

    // 02 Formas recién creadas con las herramientas.
    q.push(act(|app| {
        load(app, Document::new(), false);
        app.new_style = Style {
            fill: Some(Color::rgb(0x4a, 0x90, 0xd9)),
            stroke: Some(Color::rgb(0x1f, 0x2d, 0x3d)),
            stroke_width: 2.0,
            ..Style::default()
        };
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        app.set_tool(Tool::Rect);
        let (a, b) = (world_pos(app, (60.0, 60.0)), world_pos(app, (330.0, 240.0)));
        drag(a, b)
    }));
    q.push(act(|app| {
        app.new_style.fill = Some(Color::rgb(0xe0, 0x7a, 0x5f));
        app.set_tool(Tool::Ellipse);
        let (a, b) = (
            world_pos(app, (420.0, 60.0)),
            world_pos(app, (700.0, 240.0)),
        );
        drag(a, b)
    }));
    q.push(act(|app| {
        app.new_style.stroke = Some(Color::rgb(0x3d, 0x40, 0x5b));
        app.new_style.stroke_width = 5.0;
        app.set_tool(Tool::Line);
        let (a, b) = (
            world_pos(app, (60.0, 320.0)),
            world_pos(app, (330.0, 520.0)),
        );
        drag(a, b)
    }));
    q.push(act(|app| {
        app.new_style.fill = Some(Color::rgba(0x8f, 0xb5, 0x73, 0xe6));
        app.new_style.stroke = Some(Color::rgb(0x4d, 0x6b, 0x3c));
        app.new_style.stroke_width = 3.0;
        app.set_tool(Tool::Pen);
        let pts = [
            (430.0, 520.0),
            (500.0, 330.0),
            (700.0, 340.0),
            (640.0, 490.0),
        ];
        let mut v = Vec::new();
        for (x, y) in pts {
            v.extend(click(world_pos(app, (x, y))));
        }
        // Clic en el primer nodo: cierra la ruta.
        v.extend(click(world_pos(app, pts[0])));
        v
    }));
    q.push(act(|app| {
        // Muestra las cuatro formas sin selección.
        app.run_action(Action::Escape);
        let mut v = vec![moved(Pos2::new(1.0, 1.0))];
        v.extend(shot("02-herramientas-formas.png"));
        v
    }));

    // 03 Ruta Bézier a medio dibujar.
    q.push(act(|app| {
        load(app, Document::new(), false);
        app.set_tool(Tool::Pen);
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let mut v = Vec::new();
        v.extend(click(world_pos(app, (120.0, 440.0))));
        v.extend(drag(
            world_pos(app, (300.0, 200.0)),
            world_pos(app, (380.0, 200.0)),
        ));
        v.extend(drag(
            world_pos(app, (520.0, 420.0)),
            world_pos(app, (590.0, 480.0)),
        ));
        v.push(moved(world_pos(app, (680.0, 220.0))));
        v.push(Step::Frames(3));
        v.extend(shot("03-ruta-bezier-en-curso.png"));
        v
    }));
    q.push(act(|app| {
        app.run_action(Action::Escape);
        app.run_action(Action::Escape);
        vec![]
    }));

    // 04 Marquesina y 05 tiradores.
    q.push(act(|app| {
        load(app, document(), true);
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let a = world_pos(app, (20.0, 20.0));
        let b = world_pos(app, (700.0, 300.0));
        let mut v = drag_hold(a, b);
        v.extend(shot("04-seleccion-multiple-marquesina.png"));
        v.extend(release(b));
        v
    }));
    q.push(act(|app| {
        app.run_action(Action::Escape);
        let id = shape_id(app, "Casa");
        app.select_only(id);
        vec![Step::Frames(3)]
    }));
    q.push(act(|app| {
        // Arrastrar el tirador inferior derecho de la casa y mantener.
        let a = world_pos(app, (310.0, 460.0));
        let b = world_pos(app, (360.0, 500.0));
        let mut v = drag_hold(a, b);
        v.extend(shot("05-tiradores-escalado.png"));
        v.extend(release(b));
        v
    }));

    // 06 Panel de capas: oculta, bloqueada y renombrándose.
    q.push(act(|app| {
        load(app, document(), true);
        app.select_only(shape_id(app, "Colina"));
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let sol = shape_id(app, "Sol");
        let tejado = shape_id(app, "Tejado");
        let rio = shape_id(app, "Río");
        let mut v = Vec::new();
        v.extend(click(rect_of(app, &format!("eye:{sol}")).center()));
        v.push(act(move |app| {
            click(rect_of(app, &format!("lock:{tejado}")).center())
        }));
        v.push(act(move |app| {
            // Renombrar en línea: se abre el editor de la fila (lo mismo que hace el
            // doble clic) y se escribe con eventos de texto reales.
            app.layers.renaming = Some((rio, "Río".to_string()));
            app.layers.focus_pending = true;
            vec![
                Step::Frames(4),
                Step::Ev(vec![Event::Text(" del valle".into())]),
                Step::Frames(3),
                moved(Pos2::new(1.0, 1.0)),
            ]
        }));
        v.extend(shot("06-panel-capas.png"));
        v
    }));
    // Confirma el renombrado con Enter.
    q.push(Step::Ev(vec![Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]));
    q.push(Step::Frames(3));

    // 07 Panel de propiedades con el selector de color abierto.
    q.push(act(|app| {
        load(app, document(), true);
        app.layers.filter.clear();
        app.select_only(shape_id(app, "Casa"));
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let mut v = click(rect_of(app, "color:fill").center());
        v.push(Step::Wait(0.3));
        v.extend(shot("07-panel-propiedades.png"));
        v
    }));

    // 08 Zoom alto anclado en el sol (rueda real).
    q.push(act(|app| {
        load(app, document(), true);
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let p = world_pos(app, (615.0, 60.0));
        let mut v = vec![moved(p), Step::Frames(2)];
        for _ in 0..5 {
            v.push(Step::Ev(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 100.0),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: egui::MouseWheelSource::Wheel,
            }]));
            v.push(Step::Frames(2));
        }
        v.push(Step::Wait(0.6));
        v.push(act(|app| {
            let id = shape_id(app, "Sol");
            app.select_only(id);
            let mut v = vec![moved(Pos2::new(1.0, 1.0))];
            v.extend(shot("08-zoom.png"));
            v
        }));
        v
    }));

    // Documento con un cambio (para menús y diálogo de cambios sin guardar).
    q.push(act(|app| {
        load(app, document(), true);
        app.select_only(shape_id(app, "Casa"));
        app.run_action(Action::Duplicate);
        vec![Step::Wait(0.4)]
    }));

    // 09 Diálogo de exportar PNG.
    q.push(act(|app| {
        app.run_action(Action::ExportPng);
        if let Some(d) = &mut app.dialog {
            d.path = "escena-ejemplo.png".into();
        }
        shot("09-dialogo-exportar-png.png")
    }));
    q.push(act0(|app| app.dialog = None));

    // 10 Diálogo de cambios sin guardar.
    q.push(act(|app| {
        app.run_action(Action::New);
        shot("10-dialogo-cambios-sin-guardar.png")
    }));
    q.push(act0(|app| app.dialog = None));
    q.push(Step::Frames(3));

    // 11 y 12 Menús (clic real en la barra superior).
    q.push(act(|_| {
        let mut v = click(Pos2::new(30.0, 14.0));
        v.extend(shot("11-menu-archivo.png"));
        v
    }));
    q.push(act(|_| {
        // Cierra el menú con un clic en la barra de estado y abre Editar.
        let mut v = click(Pos2::new(600.0, 786.0));
        v.extend(click(Pos2::new(88.0, 14.0)));
        v.extend(shot("12-menu-editar.png"));
        v
    }));
    // 13 Grupo: Casa y Tejado agrupados, y un clic en el lienzo selecciona ambos.
    // Cierra el menú Editar con un clic en la barra de estado.
    q.push(act(|_| click(Pos2::new(600.0, 786.0))));
    q.push(act(|app| {
        load(app, document(), true);
        let casa = shape_id(app, "Casa");
        let tejado = shape_id(app, "Tejado");
        app.selection = vec![casa, tejado];
        app.run_action(Action::Group);
        app.run_action(Action::Escape);
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let casa = shape_id(app, "Casa");
        let c = app.doc.get(casa).map(|s| s.bounds().center()).unwrap();
        let mut v = click(world_pos(app, (c.x, c.y)));
        v.extend(shot("13-grupo-seleccionado.png"));
        v
    }));

    // 14 Menú Objeto con tres formas seleccionadas (Alinear y Distribuir activos).
    q.push(act(|app| {
        load(app, document(), true);
        app.selection = ["Casa", "Sol", "Colina"]
            .iter()
            .map(|n| shape_id(app, n))
            .collect();
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|_| {
        let mut v = click(Pos2::new(150.0, 14.0));
        v.extend(shot("14-menu-objeto.png"));
        v
    }));

    // 15 Editar con algo en el portapapeles: «Pegar en el mismo sitio» activa.
    q.push(act(|app| {
        load(app, document(), true);
        app.selection = vec![shape_id(app, "Casa")];
        app.run_action(Action::Copy);
        // Cierra el menú Objeto con un clic en la barra de estado.
        let mut v = click(Pos2::new(600.0, 786.0));
        v.extend(vec![Step::Wait(0.4)]);
        v
    }));
    q.push(act(|_| {
        let mut v = click(Pos2::new(88.0, 14.0));
        v.extend(shot("15-menu-editar-pegar-en-sitio.png"));
        v
    }));

    // 16 Voltear en horizontal: Casa, Tejado y Camino espejados (atajo Mayús+H).
    q.push(act(|app| {
        load(app, document(), true);
        app.selection = ["Casa", "Tejado", "Camino"]
            .iter()
            .map(|n| shape_id(app, n))
            .collect();
        // Cierra el menú Editar con un clic en la barra de estado.
        let mut v = click(Pos2::new(600.0, 786.0));
        v.push(Step::Wait(0.4));
        v
    }));
    q.push(act(|app| {
        app.run_action(Action::Flip(ops::Axis::Horizontal));
        let mut v = vec![Step::Wait(0.4)];
        v.extend(shot("16-voltear-horizontal.png"));
        v
    }));

    // 17 Búsqueda de capas: se escribe «ca» en el campo con eventos de texto reales.
    q.push(act(|app| {
        load(app, document(), true);
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let mut v = click(rect_of(app, "search").center());
        v.push(Step::Frames(2));
        v.push(Step::Ev(vec![Event::Text("ca".into())]));
        v.push(Step::Frames(3));
        v.extend(shot("17-busqueda-de-capas.png"));
        v
    }));

    // 18 Giro con el tirador circular: se arrastra el de «Casa» unos 30° a la derecha
    // y se captura con el botón aún pulsado (se ve el ángulo).
    q.push(act(|app| {
        load(app, document(), true);
        app.select_only(shape_id(app, "Casa"));
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|app| {
        let b = app.doc.get(shape_id(app, "Casa")).unwrap().bounds();
        let c = b.center();
        let from = world_pos(app, (c.x, b.min.y)) - egui::vec2(0.0, 24.0);
        let center = world_pos(app, (c.x, c.y));
        let r = from.distance(center);
        let a = 30f32.to_radians();
        let to = center + egui::vec2(r * a.sin(), -r * a.cos());
        let mut v = drag_hold(from, to);
        v.extend(shot("18-giro-con-tirador.png"));
        v.extend(release(to));
        v
    }));

    // 19 Menú Ver con la rejilla visible y el ajuste activado.
    q.push(act(|app| {
        load(app, document(), true);
        app.layers.filter.clear();
        app.grid.visible = true;
        app.grid.snap_grid = true;
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|_| {
        // Cierra posibles menús abiertos con un clic en la barra de estado.
        let mut v = click(Pos2::new(600.0, 786.0));
        v.extend(click(Pos2::new(168.0, 14.0)));
        v.extend(shot("19-menu-ver-rejilla.png"));
        v
    }));

    // 20 Reglas y guías: una guía horizontal ya puesta y otra vertical que se está
    // arrastrando desde la regla de la izquierda (botón aún pulsado, se ve su valor).
    q.push(act(|app| {
        load(app, document(), true);
        app.layers.filter.clear();
        app.grid.visible = false;
        app.grid.snap_grid = false;
        app.grid.rulers = true;
        app.doc.guides = vec![crate::model::Guide {
            axis: crate::model::GuideAxis::Horizontal,
            pos: 330.0,
        }];
        // Cierra el menú Ver (del paso anterior) con un clic en la barra de estado.
        let mut v = click(Pos2::new(600.0, 786.0));
        v.push(Step::Wait(0.4));
        v
    }));
    q.push(act(|app| {
        let o = app.canvas.origin;
        let from = o + egui::vec2(9.0, 300.0);
        let to = world_pos(app, (260.0, 300.0));
        let mut v = drag_hold(from, to);
        v.extend(shot("20-reglas-y-guias.png"));
        v.extend(release(to));
        v
    }));

    // 21 Opciones de trazo: «Sol» con trazo discontinuo de extremos redondos,
    // seleccionada, con el panel Propiedades mostrando patrón, extremo y unión.
    q.push(act(|app| {
        let mut d = document();
        let sol = d
            .shapes
            .iter_mut()
            .find(|s| s.name == "Sol")
            .expect("Sol existe");
        sol.style.stroke_width = 7.0;
        sol.style.dash = [14.0, 11.0];
        sol.style.cap = crate::model::Cap::Round;
        load(app, d, true);
        app.layers.filter.clear();
        app.grid.rulers = false;
        app.doc.guides.clear();
        app.select_only(shape_id(app, "Sol"));
        vec![Step::Wait(0.4)]
    }));
    q.push(act(|_| {
        let mut v = click(Pos2::new(600.0, 786.0));
        v.push(Step::Frames(3));
        v.extend(shot("21-opciones-de-trazo.png"));
        v
    }));
    q.into()
}

impl Capturas {
    pub fn new(out_dir: PathBuf) -> Self {
        Capturas {
            out_dir,
            queue: script(),
            start: Instant::now(),
            mods: Modifiers::NONE,
            frames_left: 0,
            wait_until: None,
            shot: Arc::new(Mutex::new(None)),
            pending_shot: None,
            saved: Vec::new(),
        }
    }

    /// Llamado al principio de cada frame con la entrada que va a procesar egui.
    pub fn step(&mut self, app: &mut TrazoApp, ctx: &egui::Context, raw: &mut egui::RawInput) {
        ctx.request_repaint();
        if self.start.elapsed() > TIMEOUT {
            fail("timeout");
        }
        if let Some(name) = self.pending_shot {
            let img = self.shot.lock().expect("mutex").take();
            if let Some(img) = img {
                let path = self.out_dir.join(name);
                if let Err(e) = save_color_image(&img, &path) {
                    fail(e);
                }
                self.saved.push(name);
                self.pending_shot = None;
            }
            return;
        }
        if self.frames_left > 0 {
            self.frames_left -= 1;
            return;
        }
        if let Some(t) = self.wait_until {
            if Instant::now() < t {
                return;
            }
            self.wait_until = None;
        }
        match self.queue.pop_front() {
            None => {
                println!("CAPTURAS OK {}", self.saved.join(" "));
                use std::io::Write;
                let _ = std::io::stdout().flush();
                // Salida directa: ver el problema conocido con Xvfb en el README.
                std::process::exit(0);
            }
            Some(Step::Ev(mut events)) => {
                events.insert(0, Event::ModifiersChanged(self.mods));
                raw.events.extend(events);
            }
            Some(Step::Frames(n)) => self.frames_left = n,
            Some(Step::Wait(s)) => {
                self.wait_until = Some(Instant::now() + Duration::from_secs_f64(s))
            }
            Some(Step::Mods(m)) => self.mods = m,
            Some(Step::Act(f)) => {
                let steps = f(app);
                for s in steps.into_iter().rev() {
                    self.queue.push_front(s);
                }
            }
            Some(Step::Shot(name)) => {
                let slot = self.shot.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |img| {
                        *slot.lock().expect("mutex") = Some(img);
                    }),
                ));
                self.pending_shot = Some(name);
            }
        }
    }
}
