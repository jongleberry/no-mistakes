use dashmap::DashMap;
use oxc_ast::ast::Program;

mod asset_uses;
mod visitor;
use asset_uses::AssetUses;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct JsonKeyUses {
    pub literals: BTreeSet<String>,
    pub calls: BTreeMap<String, BTreeSet<String>>,
    pub dynamic: BTreeSet<String>,
    pub escaped: BTreeSet<String>,
    pub assets: AssetUses,
}

/// Key observations collected during the planner's existing TS fact pass.
#[derive(Debug)]
pub struct JsonKeyUseIndex {
    keys: HashSet<String>,
    accessors: HashSet<String>,
    assets: HashSet<PathBuf>,
    files: DashMap<PathBuf, JsonKeyUses>,
}

impl JsonKeyUseIndex {
    pub fn new(
        keys: HashSet<String>,
        accessors: HashSet<String>,
        assets: HashSet<PathBuf>,
    ) -> Self {
        Self {
            keys,
            accessors,
            assets,
            files: DashMap::new(),
        }
    }

    pub(crate) fn record(&self, path: &Path, program: &Program<'_>) {
        if self.files.contains_key(path) {
            return;
        }
        let uses = visitor::collect(self, path, program);
        self.files.entry(path.to_path_buf()).or_insert(uses);
    }

    pub fn with_uses<R>(&self, path: &Path, visit: impl FnOnce(&JsonKeyUses) -> R) -> Option<R> {
        self.files.get(path).map(|uses| visit(&uses))
    }
}
