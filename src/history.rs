//! Deshacer/rehacer por instantáneas completas del documento (ver D6).

use crate::model::Document;

pub const DEFAULT_LIMIT: usize = 200;

#[derive(Debug, Clone)]
pub struct History {
    pub undo: Vec<Document>,
    pub redo: Vec<Document>,
    /// Número máximo de instantáneas en la pila de deshacer.
    pub limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: DEFAULT_LIMIT,
        }
    }
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limit(limit: usize) -> Self {
        History {
            limit: limit.max(1),
            ..Self::default()
        }
    }

    /// Guarda el estado actual ANTES de mutarlo. Vacía la pila de rehacer y
    /// descarta las instantáneas más antiguas si se supera el límite.
    pub fn record(&mut self, doc: &Document) {
        self.undo.push(doc.clone());
        let limit = self.limit.max(1);
        if self.undo.len() > limit {
            let excess = self.undo.len() - limit;
            self.undo.drain(..excess);
        }
        self.redo.clear();
    }

    /// Restaura la instantánea anterior. Devuelve `false` si no hay nada que deshacer.
    pub fn undo(&mut self, doc: &mut Document) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(doc, prev));
                true
            }
            None => false,
        }
    }

    /// Reaplica la última instantánea deshecha. Devuelve `false` si no hay.
    pub fn redo(&mut self, doc: &mut Document) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(doc, next));
                true
            }
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::model::{ShapeKind, Style};

    fn add_rect(d: &mut Document) -> u64 {
        d.add(
            ShapeKind::Rect {
                rect: Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
            },
            Style::default(),
        )
    }

    #[test]
    fn undo_redo_cycle() {
        let mut h = History::new();
        let mut d = Document::new();
        assert!(!h.can_undo() && !h.can_redo());
        assert!(!h.undo(&mut d));

        h.record(&d);
        add_rect(&mut d);
        h.record(&d);
        add_rect(&mut d);
        assert_eq!(d.shapes.len(), 2);

        assert!(h.undo(&mut d));
        assert_eq!(d.shapes.len(), 1);
        assert!(h.undo(&mut d));
        assert_eq!(d.shapes.len(), 0);
        assert!(!h.can_undo());
        assert!(h.redo(&mut d));
        assert!(h.redo(&mut d));
        assert_eq!(d.shapes.len(), 2);
        assert!(!h.redo(&mut d));
    }

    #[test]
    fn record_clears_redo() {
        let mut h = History::new();
        let mut d = Document::new();
        h.record(&d);
        add_rect(&mut d);
        h.undo(&mut d);
        assert!(h.can_redo());
        h.record(&d);
        add_rect(&mut d);
        assert!(!h.can_redo());
    }

    #[test]
    fn limit_drops_oldest() {
        let mut h = History::with_limit(3);
        let mut d = Document::new();
        for _ in 0..5 {
            h.record(&d);
            add_rect(&mut d);
        }
        assert_eq!(h.undo.len(), 3);
        while h.undo(&mut d) {}
        // Las dos instantáneas más antiguas (0 y 1 formas) se descartaron.
        assert_eq!(d.shapes.len(), 2);
        assert_eq!(History::new().limit, 200);
    }
}
