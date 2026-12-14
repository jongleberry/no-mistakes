//! Request-scoped GitHub Actions workflow documents.
//!
//! CI consumers deliberately share this raw YAML layer rather than each
//! discovering, reading, and deserializing workflow files for themselves.
//! Consumers retain ownership of their output-specific diagnostics: `ci
//! topology` coalesces load failures into malformed-workflow diagnostics while
//! `ci impact` and `ci env` distinguish read and parse warnings.

use crate::ci_graph::{discover_workflow_files_from_snapshot, relative_slash};
use no_mistakes_rule_kernel::config::ci_checks::CiConfig;
use rayon::prelude::*;
use serde_yaml::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Snapshot of visible paths rooted under a directory.
pub trait WorkflowSnapshot {
    fn visible_paths_for(&self, dir: &Path) -> Arc<Vec<PathBuf>>;
}

/// Request-owned YAML parser and source reader for workflow files.
pub trait WorkflowYamlSource: Sync {
    fn parse_workflow_yaml(&self, path: &Path) -> Result<Arc<Value>, WorkflowDocumentError>;
    fn read_workflow_source(&self, path: &Path) -> Option<Arc<str>>;
}

impl<S: WorkflowYamlSource + Send + ?Sized> WorkflowYamlSource for Arc<S> {
    fn parse_workflow_yaml(&self, path: &Path) -> Result<Arc<Value>, WorkflowDocumentError> {
        (**self).parse_workflow_yaml(path)
    }

    fn read_workflow_source(&self, path: &Path) -> Option<Arc<str>> {
        (**self).read_workflow_source(path)
    }
}

/// A workflow YAML load failure retained for consumer-specific rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowDocumentError {
    pub kind: WorkflowDocumentErrorKind,
    pub message: String,
}

/// Whether loading failed before or during YAML deserialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowDocumentErrorKind {
    Read,
    Parse,
}

/// One discovered workflow path and its parsed YAML document.
#[derive(Debug, Clone)]
pub struct ParsedWorkflowDocument {
    /// Repository-relative, slash-normalized path (or the normalized external
    /// path when a standalone CI command explicitly configures one).
    pub path: String,
    /// Raw GitHub Actions YAML, parsed exactly once for this request.
    pub value: Result<Value, WorkflowDocumentError>,
    /// Source for distinguishing plain merge keys from quoted string keys.
    #[doc(hidden)]
    pub source: Option<Arc<str>>,
}

/// All configured workflow documents for one invocation, sorted by path.
#[derive(Debug, Clone)]
pub struct ParsedWorkflowSet {
    pub documents: Vec<ParsedWorkflowDocument>,
}

impl ParsedWorkflowSet {
    /// Reuses both an invocation's visibility snapshot and canonical source store.
    #[doc(hidden)]
    pub fn load_from_snapshot_and_sources(
        root: &Path,
        ci: &CiConfig,
        snapshot: &impl WorkflowSnapshot,
        sources: &impl WorkflowYamlSource,
    ) -> Self {
        Self::from_paths_and_sources(
            root,
            discover_workflow_files_from_snapshot(root, ci, snapshot),
            sources,
        )
    }

    /// Parse a caller-provided workflow universe through prepared request sources.
    #[doc(hidden)]
    pub fn from_paths_and_sources(
        root: &Path,
        paths: impl IntoIterator<Item = PathBuf>,
        sources: &impl WorkflowYamlSource,
    ) -> Self {
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let documents = paths
            .into_par_iter()
            .map(|absolute| {
                let path = relative_slash(root, &absolute);
                let value = sources
                    .parse_workflow_yaml(&absolute)
                    .map(|value| value.as_ref().clone());
                let source = value
                    .as_ref()
                    .ok()
                    .and_then(|_| sources.read_workflow_source(&absolute));
                ParsedWorkflowDocument {
                    path,
                    value,
                    source,
                }
            })
            .collect::<Vec<_>>();

        let mut documents = documents;
        documents.sort_by(|left, right| left.path.cmp(&right.path));
        Self { documents }
    }

    /// Project already-parsed documents onto an output-specific path universe.
    #[doc(hidden)]
    pub fn project_paths(&self, root: &Path, paths: impl IntoIterator<Item = PathBuf>) -> Self {
        let selected = paths
            .into_iter()
            .map(|path| relative_slash(root, &path))
            .collect::<BTreeSet<_>>();
        Self {
            documents: self
                .documents
                .iter()
                .filter(|document| selected.contains(&document.path))
                .cloned()
                .collect(),
        }
    }
}
