use super::SourceStore;
use crate::codebase::lang_frontends::{JvmSymbols, PhpTreeFacts};
use dashmap::DashMap;
use std::path::{Path, PathBuf};

pub(super) type PhpSlots = DashMap<PathBuf, PhpTreeFacts>;
pub(super) type JvmSlots = DashMap<PathBuf, JvmSymbols>;

impl SourceStore {
    pub(crate) fn store_php_tree_facts(&self, path: &Path, facts: PhpTreeFacts) {
        self.php_discovery_facts
            .get_or_init(DashMap::new)
            .insert(path.to_path_buf(), facts);
    }

    pub(crate) fn take_php_tree_facts(&self, path: &Path) -> Option<PhpTreeFacts> {
        self.php_discovery_facts
            .get()?
            .remove(path)
            .map(|(_, facts)| facts)
    }

    pub(crate) fn store_jvm_discovery_symbols(&self, path: &Path, symbols: JvmSymbols) {
        self.jvm_discovery_symbols
            .get_or_init(DashMap::new)
            .insert(path.to_path_buf(), symbols);
    }

    pub(crate) fn take_jvm_discovery_symbols(&self, path: &Path) -> Option<JvmSymbols> {
        self.jvm_discovery_symbols
            .get()?
            .remove(path)
            .map(|(_, symbols)| symbols)
    }
}

#[cfg(test)]
mod test_support;
