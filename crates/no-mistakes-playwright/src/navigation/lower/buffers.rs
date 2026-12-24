use super::Lowerer;
use crate::navigation::ir::{Expr, ExprId, List, Text};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

impl Lowerer<'_> {
    /// Store equal texts once, so that equal texts have equal ids.
    pub(super) fn text(&mut self, text: &str) -> Text {
        let mut hasher = FxHasher::default();
        text.hash(&mut hasher);
        let mut place = hasher.finish();
        loop {
            match self.texts.get(&place) {
                Some(known) if self.file.text(*known) == text => return *known,
                Some(_) => place = place.wrapping_add(1),
                None => {
                    let new = self.file.push_text(text);
                    self.texts.insert(place, new);
                    return new;
                }
            }
        }
    }

    pub(super) fn list<T>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        lower: impl Fn(&mut Self, T) -> Option<ExprId>,
    ) -> List {
        let start = self.items.len();
        for item in items {
            if let Some(item) = lower(self, item) {
                self.items.push(item);
            }
        }
        self.file.push_list(self.items.drain(start..))
    }

    pub(super) fn literal(&mut self, text: &str) -> ExprId {
        let text = self.text(text);
        self.push(Expr::Text(text))
    }
}
