//! Request-owned GitHub Actions workflow topology adapter re-exported from
//! [`no_mistakes_workflow_topology::workflow_topology`].

pub use no_mistakes_workflow_topology::workflow_topology::*;

use crate::codebase::ci_workflows::load_workflow_documents_from_snapshot;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::CiConfig;
use std::path::Path;

/// Loads the full workflow topology graph for a repository, building its own
/// visibility snapshot.
pub fn load_workflow_topology(
    root: &Path,
    ci: &CiConfig,
    workflow_filters: &[String],
) -> model::WorkflowTopology {
    let snapshot = VisiblePathSnapshot::new(root);
    load_workflow_topology_from_snapshot(root, ci, &snapshot, workflow_filters)
}

/// Parse-once-per-invocation variant of [`load_workflow_topology`] that
/// reuses a request-scoped [`VisiblePathSnapshot`].
#[doc(hidden)]
pub fn load_workflow_topology_from_snapshot(
    root: &Path,
    ci: &CiConfig,
    snapshot: &VisiblePathSnapshot,
    workflow_filters: &[String],
) -> model::WorkflowTopology {
    let parsed = load_workflow_documents_from_snapshot(root, ci, snapshot);
    load_workflow_topology_from_parsed(root, ci, &parsed, workflow_filters)
}
