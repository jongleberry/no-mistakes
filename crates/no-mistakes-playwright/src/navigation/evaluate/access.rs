use super::values::{FileId, TextId};
use super::Evaluator;
use crate::navigation::ir::{Expr, ExprId, FileNavigation, List, Text};
use std::sync::Arc;

/// Marks a text or a result that has no place yet.
pub(super) const MISSING: u32 = u32::MAX;

impl Evaluator<'_> {
    pub(super) fn facts(&self, file: FileId) -> &FileNavigation {
        &self.files[file as usize].facts
    }

    pub(super) fn facts_arc(&self, file: FileId) -> Arc<FileNavigation> {
        Arc::clone(&self.files[file as usize].facts)
    }

    pub(super) fn expression(&self, file: FileId, id: ExprId) -> Expr {
        self.facts(file).expressions[id as usize]
    }

    pub(super) fn list(&self, file: FileId, list: List) -> &[ExprId] {
        self.facts(file).list(list)
    }

    /// The evaluator's id of a text of this file.
    pub(super) fn text_id(&mut self, file: FileId, text: Text) -> TextId {
        let file = self.files[file as usize].origin;
        let known = self.files[file as usize].texts[text.0 as usize];
        if known != MISSING {
            return known;
        }
        let id = if let Some(&existing) = self.text_ids.get(self.facts(file).text(text)) {
            existing
        } else {
            let owned = self.facts(file).text(text).to_owned();
            let id = self.texts.len() as TextId;
            self.texts.push(owned.clone());
            self.text_ids.insert(owned, id);
            id
        };
        self.files[file as usize].texts[text.0 as usize] = id;
        id
    }

    pub(super) fn intern(&mut self, text: &str) -> TextId {
        if let Some(&id) = self.text_ids.get(text) {
            return id;
        }
        let owned = text.to_owned();
        let id = self.texts.len() as TextId;
        self.texts.push(owned.clone());
        self.text_ids.insert(owned, id);
        id
    }
}
