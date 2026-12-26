use rustc_hash::{FxHashMap, FxHashSet};
use std::path::PathBuf;

#[derive(Default)]
pub struct CollectedExcludes {
    pub default_export: Vec<ExcludeArray>,
    pub test_literals: Vec<ExcludeArray>,
    pub exports: FxHashMap<String, FxHashSet<String>>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
pub struct SpreadImport {
    pub specifier: String,
    pub name: String,
}

pub type ResolvedSpreads = FxHashMap<PathBuf, FxHashMap<SpreadImport, FxHashSet<String>>>;

pub struct ExcludeArray {
    pub line: usize,
    pub globs: FxHashSet<String>,
    pub spreads_config_defaults: bool,
    pub imports: Vec<SpreadImport>,
    pub unknown: bool,
    pub var_spread: bool,
}
