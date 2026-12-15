use dashmap::DashMap;
use oxc_ast::ast::Program;
use oxc_semantic::Semantic;
use oxc_syntax::symbol::SymbolId;

mod asset_uses;
mod bindings;
mod record_lookup;
mod visitor;
use asset_uses::AssetUses;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Binding {
    Local(SymbolId),
    Import { source: String, name: String },
    Derived { origin: Box<Binding>, member: bool },
    Namespace(String),
    Unresolved,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Accessor {
    pub name: String,
    pub binding: Binding,
}

#[derive(Debug, Default)]
pub struct AccessorUses {
    pub keys: BTreeSet<String>,
    pub called: bool,
    pub dynamic: bool,
    pub escaped: bool,
}

#[derive(Debug, Default)]
pub struct JsonKeyUses {
    pub accessors: BTreeMap<Accessor, AccessorUses>,
    pub exports: BTreeMap<String, Binding>,
    pub dynamic_loader: bool,
    pub opaque_modules: BTreeSet<String>,
    pub resolved_paths: BTreeSet<String>,
    pub star_exports: BTreeSet<String>,
    pub assets: AssetUses,
}

/// Key observations collected during the planner's existing TS fact pass.
#[derive(Debug)]
pub struct JsonKeyUseIndex {
    keys: HashSet<String>,
    accessors: HashSet<String>,
    assets: HashSet<PathBuf>,
    files: DashMap<PathBuf, Arc<JsonKeyUses>>,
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

    pub(crate) fn record(&self, path: &Path, program: &Program<'_>, semantic: &Semantic<'_>) {
        if self.files.contains_key(path) {
            return;
        }
        let uses = Arc::new(visitor::collect(self, path, program, semantic));
        self.files.entry(path.to_path_buf()).or_insert(uses);
    }

    pub fn with_uses<R>(&self, path: &Path, visit: impl FnOnce(&JsonKeyUses) -> R) -> Option<R> {
        let uses = Arc::clone(self.files.get(path)?.value());
        Some(visit(&uses))
    }
}
