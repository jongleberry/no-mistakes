use super::state::MISSING;
use super::values::{FileId, TextId};
use super::Evaluator;
use crate::navigation::ir::Text;
use std::sync::Arc;

impl Evaluator<'_> {
    /// The evaluator's id of a text of this file.
    pub(super) fn text_id(&mut self, file: FileId, text: Text) -> TextId {
        let file = self.files[file as usize].origin;
        let known = self.files[file as usize].texts[text.0 as usize];
        if known != MISSING {
            return known;
        }
        let id = self.intern_owned(self.files[file as usize].facts.text(text).to_owned());
        self.files[file as usize].texts[text.0 as usize] = id;
        id
    }

    pub(super) fn intern(&mut self, text: &str) -> TextId {
        if let Some(id) = self.text_ids.get(text) {
            return *id;
        }
        let arc: Arc<str> = Arc::from(text);
        let id = self.texts.len() as TextId;
        self.texts.push(Arc::clone(&arc));
        self.text_ids.insert(arc, id);
        id
    }

    pub(super) fn intern_owned(&mut self, text: String) -> TextId {
        if let Some(id) = self.text_ids.get(text.as_str()) {
            return *id;
        }
        let arc: Arc<str> = Arc::from(text);
        let id = self.texts.len() as TextId;
        self.texts.push(Arc::clone(&arc));
        self.text_ids.insert(arc, id);
        id
    }

    /// Compact round history after a base evaluator has reached a fixed point.
    pub(super) fn freeze(&mut self) {
        for entry in &mut self.results {
            if entry.round != 0 {
                entry.round = 1;
            }
        }
        for (round, _) in &mut self.reached_state {
            if *round != 0 {
                *round = 1;
            }
        }
        self.changes.clear();
        self.changes.extend([0, 0]);
        self.suffix_changes.clear();
        self.suffix_changes.extend([0, 0]);
        self.escaped.clear();
        self.ran_auto_fixtures.clear();
    }
}
