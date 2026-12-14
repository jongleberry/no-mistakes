//! GitHub Actions workflow-graph adapter re-exported from
//! [`no_mistakes_workflow_topology::ci_graph`].

pub mod env_query;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

use crate::codebase::ci_workflows::load_workflow_documents_from_snapshot;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::CiConfig;
use std::path::{Path, PathBuf};

pub use env_query::{analyze_env, analyze_env_from_parsed, analyze_env_from_snapshot, CiEnvReport};
pub use no_mistakes_workflow_topology::ci_graph::{
    glob, impact, impact::analyze_impact, impact::CiImpactReport, model, parse, permissions,
    relative_slash, resolve_workflow_dir, triggers, WorkflowSet,
};

/// Discover and parse every workflow under `ci.workflow_dirs`.
pub fn load(root: &Path, ci: &CiConfig) -> WorkflowSet {
    let snapshot = VisiblePathSnapshot::new(root);
    load_from_snapshot(root, ci, &snapshot)
}

/// Parse workflows while reusing a request-scoped visibility snapshot.
#[doc(hidden)]
pub fn load_from_snapshot(
    root: &Path,
    ci: &CiConfig,
    snapshot: &VisiblePathSnapshot,
) -> WorkflowSet {
    let parsed = load_workflow_documents_from_snapshot(root, ci, snapshot);
    WorkflowSet::from_parsed(&parsed)
}

/// List workflow YAML files under the configured directories, sorted by path.
pub fn discover_workflow_files(root: &Path, ci: &CiConfig) -> Vec<PathBuf> {
    let snapshot = VisiblePathSnapshot::new(root);
    discover_workflow_files_from_snapshot(root, ci, &snapshot)
}

#[doc(hidden)]
pub fn discover_workflow_files_from_snapshot(
    root: &Path,
    ci: &CiConfig,
    snapshot: &VisiblePathSnapshot,
) -> Vec<PathBuf> {
    no_mistakes_workflow_topology::ci_graph::discover_workflow_files_from_snapshot(
        root, ci, snapshot,
    )
}
