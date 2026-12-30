use super::{Path, SourceStore};

impl SourceStore {
    pub(crate) fn has_cached_queue_tree(&self, path: &Path) -> bool {
        self.queue
            .get()
            .and_then(|trees| trees.get(path))
            .is_some_and(|slot| slot.get().is_some_and(Option::is_some))
    }
}
