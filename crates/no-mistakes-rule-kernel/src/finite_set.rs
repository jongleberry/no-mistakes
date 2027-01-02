use serde::Deserialize;
use std::path::{Path, PathBuf};

mod options;
mod targets;
pub use targets::{ImportedField, LiteralSet, Target};

pub const RULE_ID: &str = "finite-set-consistency";
pub const TS_CALL_FIRST_STRING_ARGUMENT: &str = "ts-call-first-string-argument";
pub const PATH_REGEX_CAPTURE: &str = "path-regex-capture";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sets: Vec<SetSpec>,
    pub comparisons: Vec<Comparison>,
}

#[derive(Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct SetSpec {
    pub name: String,
    pub file: String,
    pub kind: String,
    pub target: String,
    pub property: String,
    pub ignore_null: bool,
    pub ignore_undefined: bool,
    pub variant: Option<Variant>,
    pub pattern: String,
    pub key: String,
    pub min_size: usize,
    pub strip_prefix: String,
    pub exclude_values: std::collections::BTreeSet<String>,
    pub exclude_prefix: String,
}

#[derive(Debug, Clone, Deserialize, Ord, PartialOrd, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub property: String,
    pub value: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Comparison {
    pub left: String,
    pub right: String,
    pub mode: String,
    pub message: Option<String>,
}

pub fn resolve_spec_files(root: &Path, file: &str, target_roots: &[PathBuf]) -> Vec<PathBuf> {
    let repo_path = crate::paths::resolve(root, Path::new(file));
    if repo_path.exists() {
        return vec![repo_path];
    }
    let paths = target_roots
        .iter()
        .filter(|target_root| *target_root != root)
        .map(|target_root| crate::paths::resolve(target_root, Path::new(file)))
        .filter(|path| path.exists())
        .collect::<Vec<_>>();
    if paths.is_empty() {
        vec![repo_path]
    } else {
        paths
    }
}
