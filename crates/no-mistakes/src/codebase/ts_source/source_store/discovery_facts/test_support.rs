use super::{Path, SourceStore};

impl SourceStore {
    pub(crate) fn has_php_discovery_facts(&self, path: &Path) -> bool {
        self.php_discovery_facts
            .get()
            .is_some_and(|slots| slots.contains_key(path))
    }

    pub(crate) fn has_jvm_discovery_symbols(&self, path: &Path) -> bool {
        self.jvm_discovery_symbols
            .get()
            .is_some_and(|slots| slots.contains_key(path))
    }
}
