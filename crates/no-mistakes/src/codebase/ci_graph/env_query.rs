//! Thin CI env adapter delegating pure parsing to
//! [`no_mistakes_workflow_topology::ci_graph::env_query`].

pub use no_mistakes_workflow_topology::ci_graph::env_query::*;

use crate::codebase::ci_workflows::{
    load_workflow_documents, load_workflow_documents_from_snapshot,
};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::CiConfig;
use std::path::Path;

/// Analyze all workflows under `ci.workflow_dirs` for `var`.
pub fn analyze_env(root: &Path, ci: &CiConfig, var: &str) -> CiEnvReport {
    let parsed = load_workflow_documents(root, ci);
    analyze_env_from_parsed(&parsed, var)
}

/// Analyze CI environment usage with a request-scoped visibility snapshot.
#[doc(hidden)]
pub fn analyze_env_from_snapshot(
    root: &Path,
    ci: &CiConfig,
    var: &str,
    snapshot: &VisiblePathSnapshot,
) -> CiEnvReport {
    let parsed = load_workflow_documents_from_snapshot(root, ci, snapshot);
    analyze_env_from_parsed(&parsed, var)
}
