//! Deshacer/rehacer por instantáneas. Un proyecto de edición pesa poco (es
//! solo la estructura, no los medios), así que clonar es barato y a prueba de
//! errores: cada acción, también las de la IA, es una única entrada.

use crate::model::Project;

#[derive(Debug, Clone)]
pub struct Entry {
    pub label: String,
    pub project: Project,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    limit: usize,
}

impl History {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: limit.max(1),
        }
    }

    /// Guarda el estado *anterior* a un cambio.
    pub fn push(&mut self, label: impl Into<String>, before: Project) {
        self.undo.push(Entry {
            label: label.into(),
            project: before,
        });
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: &mut Project) -> Option<String> {
        let e = self.undo.pop()?;
        let label = e.label.clone();
        let now = std::mem::replace(current, e.project);
        self.redo.push(Entry {
            label: e.label,
            project: now,
        });
        Some(label)
    }

    pub fn redo(&mut self, current: &mut Project) -> Option<String> {
        let e = self.redo.pop()?;
        let label = e.label.clone();
        let now = std::mem::replace(current, e.project);
        self.undo.push(Entry {
            label: e.label,
            project: now,
        });
        Some(label)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().rev().map(|e| e.label.as_str())
    }
}

/// Ejecuta `f` sobre el proyecto y, si cambió algo, lo apunta en el historial.
pub fn record<T>(
    history: &mut History,
    project: &mut Project,
    label: &str,
    f: impl FnOnce(&mut Project) -> T,
) -> T {
    let before = project.clone();
    let out = f(project);
    if *project != before {
        history.push(label, before);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_cycle() {
        let mut h = History::new(10);
        let mut p = Project::new("a");
        record(&mut h, &mut p, "renombrar", |p| p.name = "b".into());
        record(&mut h, &mut p, "nada", |_| ());
        assert_eq!(h.labels().count(), 1);
        assert_eq!(h.undo(&mut p).as_deref(), Some("renombrar"));
        assert_eq!(p.name, "a");
        h.redo(&mut p);
        assert_eq!(p.name, "b");
    }
}
