use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;
use std::path::PathBuf;

const DEFAULT_GLOBS: [&str; 2] = ["**/node_modules/**", "**/.git/**"];

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    #[serde(default)]
    pub config: Option<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default = "default_globs")]
    pub required_globs: Vec<String>,
}

fn default_globs() -> Vec<String> {
    DEFAULT_GLOBS.into_iter().map(str::to_owned).collect()
}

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
