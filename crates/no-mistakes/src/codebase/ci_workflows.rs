//! Request-owned CI documents adapter re-exported from
//! [`no_mistakes_workflow_topology::ci_workflows`].

mod prepared;

pub use no_mistakes_workflow_topology::ci_workflows::*;
pub use prepared::{PreparedWorkflowDocuments, PreparedWorkflowTopologyInputs};

use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::schema::CiConfig;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl WorkflowSnapshot for VisiblePathSnapshot {
    fn visible_paths_for(&self, dir: &Path) -> Arc<Vec<PathBuf>> {
        self.paths_for(dir)
    }
}

impl WorkflowYamlSource for SourceStore {
    fn parse_workflow_yaml(
        &self,
        path: &Path,
    ) -> Result<Arc<serde_yaml::Value>, WorkflowDocumentError> {
        self.parse_yaml_path(path)
            .map_err(|error| WorkflowDocumentError {
                kind: if error.is_io() {
                    WorkflowDocumentErrorKind::Read
                } else {
                    WorkflowDocumentErrorKind::Parse
                },
                message: error.to_string(),
            })
    }

    fn read_workflow_source(&self, path: &Path) -> Option<Arc<str>> {
        reread_source(self, path)
    }
}

/// Discover and parse workflow YAML documents under `ci.workflow_dirs`.
pub(crate) fn load_workflow_documents(root: &Path, ci: &CiConfig) -> ParsedWorkflowSet {
    let snapshot = VisiblePathSnapshot::new(root);
    load_workflow_documents_from_snapshot(root, ci, &snapshot)
}

/// Discover and parse workflow YAML documents while reusing a visibility snapshot.
pub(crate) fn load_workflow_documents_from_snapshot(
    root: &Path,
    ci: &CiConfig,
    snapshot: &VisiblePathSnapshot,
) -> ParsedWorkflowSet {
    let sources = snapshot.source_store_for(root);
    ParsedWorkflowSet::load_from_snapshot_and_sources(root, ci, snapshot, &sources)
}

/// Parse workflow YAML documents from an explicit list of paths using `SourceStore`.
pub(crate) fn parse_workflow_documents_from_paths(
    root: &Path,
    paths: impl IntoIterator<Item = PathBuf>,
) -> ParsedWorkflowSet {
    let paths: Vec<PathBuf> = paths.into_iter().collect();
    let sources = VisiblePathSnapshot::from_paths(root, &paths).source_store_for(root);
    ParsedWorkflowSet::from_paths_and_sources(root, paths, &sources)
}
