//! Integración: historial de deshacer/rehacer.
mod common;

use common::{Rng, sample_doc};
use trazo::io::to_json;
use trazo::ops;
use trazo::{Document, History, PathNode, Rect, ShapeKind, Style, Vec2};

fn add_rect(d: &mut Document, x: f32) -> u64 {
    d.add(ShapeKind::Rect { rect: Rect::from_xywh(x, 0.0, 5.0, 5.0) }, Style::default())
}

#[test]
fn record_undo_redo_sequences() {
    let mut h = History::new();
    let mut d = Document::new();
    let mut states = vec![to_json(&d)];
    for i in 0..5 {
        h.record(&d);
        add_rect(&mut d, i as f32);
        states.push(to_json(&d));
    }
    // Deshacer 2, rehacer 1, deshacer 3...
    assert!(h.undo(&mut d));
    assert!(h.undo(&mut d));
    assert_eq!(to_json(&d), states[3]);
    assert!(h.redo(&mut d));
    assert_eq!(to_json(&d), states[4]);
    for k in (0..4).rev() {
        assert!(h.undo(&mut d));
        assert_eq!(to_json(&d), states[k]);
    }
    assert!(h.can_redo() && !h.can_undo());
    while h.redo(&mut d) {}
    assert_eq!(to_json(&d), states[5]);
    // next_id también se restaura (los ids no se reutilizan tras rehacer)
    assert_eq!(d.next_id, 6);
}

#[test]
fn redo_cleared_after_new_record() {
    let mut h = History::new();
    let mut d = Document::new();
    h.record(&d);
    add_rect(&mut d, 0.0);
    h.record(&d);
    add_rect(&mut d, 1.0);
    assert!(h.undo(&mut d));
    assert!(h.can_redo());
    h.record(&d);
    ops::translate(&mut d, &[1], Vec2::new(1.0, 1.0));
    assert!(!h.can_redo());
    assert!(!h.redo(&mut d), "redo tras un record nuevo no hace nada");
    assert_eq!(d.shapes.len(), 1);
    assert!(h.undo(&mut d));
    assert_eq!(d.get(1).unwrap().bounds().min, Vec2::ZERO);
}

#[test]
fn limit_keeps_newest() {
    for limit in [1usize, 2, 7] {
        let mut h = History::with_limit(limit);
        let mut d = Document::new();
        for i in 0..20 {
            h.record(&d);
            add_rect(&mut d, i as f32);
        }
        assert_eq!(h.undo.len(), limit);
        let mut n = 0;
        while h.undo(&mut d) {
            n += 1;
        }
        assert_eq!(n, limit);
        assert_eq!(d.shapes.len(), 20 - limit);
        // Rehacer todo vuelve al final
        while h.redo(&mut d) {}
        assert_eq!(d.shapes.len(), 20);
    }
    // limit 0 se trata como 1
    let h = History::with_limit(0);
    assert_eq!(h.limit, 1);
}

#[test]
fn undo_past_start_returns_false() {
    let mut h = History::new();
    let mut d = sample_doc();
    let orig = to_json(&d);
    assert!(!h.undo(&mut d));
    assert!(!h.redo(&mut d));
    assert_eq!(to_json(&d), orig, "no toca el documento");
    h.record(&d);
    ops::delete(&mut d, &[1]);
    assert!(h.undo(&mut d));
    for _ in 0..5 {
        assert!(!h.undo(&mut d));
    }
    assert_eq!(to_json(&d), orig);
    h.clear();
    assert!(!h.can_undo() && !h.can_redo());
}

/// Aplica una operación aleatoria determinista (todas las operaciones del núcleo).
fn random_op(d: &mut Document, rng: &mut Rng) {
    let existing: Vec<u64> = d.shapes.iter().map(|s| s.id).collect();
    let pick = |rng: &mut Rng| -> Vec<u64> {
        existing.iter().copied().filter(|_| rng.below(3) == 0).collect()
    };
    let one = |rng: &mut Rng| existing.get(rng.below(existing.len().max(1))).copied().unwrap_or(999);
    match rng.below(14) {
        0 | 1 => {
            let kind = match rng.below(4) {
                0 => ShapeKind::Rect { rect: Rect::from_points(rng.vec(-100.0, 100.0), rng.vec(-100.0, 100.0)) },
                1 => ShapeKind::Ellipse { rect: Rect::from_points(rng.vec(-100.0, 100.0), rng.vec(-100.0, 100.0)) },
                2 => ShapeKind::Line { a: rng.vec(-100.0, 100.0), b: rng.vec(-100.0, 100.0) },
                _ => ShapeKind::Path {
                    nodes: (0..rng.below(5) + 1)
                        .map(|_| PathNode {
                            p: rng.vec(-100.0, 100.0),
                            c_in: if rng.bool() { Some(rng.vec(-100.0, 100.0)) } else { None },
                            c_out: if rng.bool() { Some(rng.vec(-100.0, 100.0)) } else { None },
                        })
                        .collect(),
                    closed: rng.bool(),
                },
            };
            d.add(kind, Style::default());
        }
        2 => ops::translate(d, &pick(rng), rng.vec(-20.0, 20.0)),
        3 => {
            let s = pick(rng);
            if let Some(b) = ops::selection_bounds(d, &s) {
                let h = trazo::Handle::ALL[rng.below(8)];
                let nb = ops::resize_with_handle(b, h, rng.vec(-200.0, 200.0), rng.bool());
                ops::scale_to_bounds(d, &s, b, nb);
            }
        }
        4 => ops::delete(d, &pick(rng)),
        5 => {
            ops::duplicate(d, &pick(rng), rng.vec(-10.0, 10.0));
        }
        6 => ops::bring_forward(d, &pick(rng)),
        7 => ops::send_backward(d, &pick(rng)),
        8 => ops::bring_to_front(d, &pick(rng)),
        9 => ops::send_to_back(d, &pick(rng)),
        10 => {
            let id = one(rng);
            ops::set_visible(d, id, rng.bool());
            ops::set_locked(d, one(rng), rng.below(4) == 0);
        }
        11 => {
            ops::rename(d, one(rng), &format!("n{}", rng.below(100)));
        }
        12 => {
            ops::set_position(d, one(rng), rng.range(-50.0, 50.0), rng.range(-50.0, 50.0));
        }
        _ => {
            ops::set_size(d, one(rng), rng.range(0.0, 80.0), rng.range(0.0, 80.0));
        }
    }
}

#[test]
fn property_n_random_ops_undo_all_restores_original() {
    for seed in 1..=20u64 {
        let mut rng = Rng::new(seed * 7919);
        let mut d = sample_doc();
        let original = to_json(&d);
        let original_doc = d.clone();
        let mut h = History::new();
        let n = 30 + rng.below(60);
        for _ in 0..n {
            h.record(&d);
            random_op(&mut d, &mut rng);
        }
        let final_json = to_json(&d);
        let final_doc = d.clone();
        for i in 0..n {
            assert!(h.undo(&mut d), "seed {seed}: undo {i} de {n}");
        }
        assert!(!h.undo(&mut d));
        assert_eq!(to_json(&d), original, "seed {seed}");
        assert_eq!(d, original_doc);
        for i in 0..n {
            assert!(h.redo(&mut d), "seed {seed}: redo {i} de {n}");
        }
        assert!(!h.redo(&mut d));
        assert_eq!(to_json(&d), final_json, "seed {seed}");
        assert_eq!(d, final_doc);
        // Invariante: ids únicos en el estado final
        let mut ids: Vec<u64> = d.shapes.iter().map(|s| s.id).collect();
        ids.sort();
        let len = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), len, "seed {seed}: ids duplicados");
        assert!(d.shapes.iter().all(|s| s.id < d.next_id));
        // Y el estado final sigue siendo un documento válido al guardar/abrir.
        assert_eq!(trazo::io::from_json(&final_json).map(|x| x.shapes.len()), Ok(d.shapes.len()));
    }
}
