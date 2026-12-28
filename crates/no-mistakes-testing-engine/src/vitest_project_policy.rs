//! Shared options, validation, and diagnostic types for `vitest-project-policy`.

mod options;

use no_mistakes_rule_kernel::finding::RuleFinding;
pub use options::{Declared, LiteralKind, Options, Parity};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(crate) fn resolve_path(root: &Path, path: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_native_path(root, Path::new(path))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IncompleteFailure {
    pub consumer: String,
    pub file: Option<PathBuf>,
    pub property: Option<String>,
    pub message: String,
}

#[derive(Default)]
pub struct PolicyDiagnostics {
    pub findings: Vec<RuleFinding>,
    pub incomplete: Vec<IncompleteFailure>,
    pub analysis_gaps: BTreeMap<IncompleteFailure, BTreeSet<PathBuf>>,
}
