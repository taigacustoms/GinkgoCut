//! The open design with its undo history.
//!
//! Each edit keeps a copy of the design before it. Vinyl designs are small
//! (a few thousand points), so copies are simple and safe.

use crate::Design;

/// The most undo steps that are kept.
const MAX_UNDO: usize = 200;

#[derive(Debug, Clone, Default)]
pub struct Doc {
    design: Design,
    undo: Vec<(String, Design)>,
    redo: Vec<(String, Design)>,
    /// A number that changes with each change of the design.
    revision: u64,
    saved_revision: u64,
    /// The name of the last edit and the time it may merge until (drags).
    merge_key: Option<String>,
}

impl Doc {
    pub fn new(design: Design) -> Self {
        Doc {
            design,
            ..Default::default()
        }
    }

    pub fn design(&self) -> &Design {
        &self.design
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes the design in one undo step named `name`.
    pub fn edit<R>(&mut self, name: &str, f: impl FnOnce(&mut Design) -> R) -> R {
        let before = self.design.clone();
        let r = f(&mut self.design);
        if self.design != before {
            self.undo.push((name.to_string(), before));
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.revision += 1;
        }
        self.merge_key = None;
        r
    }

    /// As [`Doc::edit`], but edits with the same `key` that follow each
    /// other (the frames of one drag) make one undo step.
    pub fn edit_merged<R>(&mut self, name: &str, key: &str, f: impl FnOnce(&mut Design) -> R) -> R {
        if self.merge_key.as_deref() == Some(key) && !self.undo.is_empty() {
            let r = f(&mut self.design);
            self.redo.clear();
            self.revision += 1;
            return r;
        }
        let r = self.edit(name, f);
        self.merge_key = Some(key.to_string());
        r
    }

    /// Ends a merged edit (the drag ends).
    pub fn end_merge(&mut self) {
        self.merge_key = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|(n, _)| n.as_str())
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|(n, _)| n.as_str())
    }

    pub fn undo(&mut self) -> bool {
        let Some((name, before)) = self.undo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.design, before);
        self.redo.push((name, now));
        self.revision += 1;
        self.merge_key = None;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some((name, after)) = self.redo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.design, after);
        self.undo.push((name, now));
        self.revision += 1;
        self.merge_key = None;
        true
    }

    pub fn is_modified(&self) -> bool {
        self.revision != self.saved_revision
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_and_merge() {
        let mut doc = Doc::new(Design::default());
        assert!(!doc.is_modified());
        doc.edit("Margin", |d| d.media.margin_mm = 1.0);
        doc.edit("No change", |_| ());
        assert_eq!(doc.undo_name(), Some("Margin"));
        assert!(doc.is_modified());
        for k in 0..5 {
            doc.edit_merged("Move", "drag", |d| d.media.margin_mm = 2.0 + f64::from(k));
        }
        doc.end_merge();
        assert_eq!(doc.design().media.margin_mm, 6.0);
        assert!(doc.undo());
        assert_eq!(doc.design().media.margin_mm, 1.0, "one step for the drag");
        assert!(doc.redo());
        assert_eq!(doc.design().media.margin_mm, 6.0);
        doc.undo();
        doc.undo();
        assert!(!doc.can_undo());
        assert_eq!(doc.design(), &Design::default());
    }
}
