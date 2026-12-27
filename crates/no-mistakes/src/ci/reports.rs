use super::resolve_root;
use super::{unknown_files, CiEnvReport, CiImpactReport, WorkflowTopology};
use crate::codebase::ci_graph::analyze_env_from_snapshot;
use crate::codebase::workflow_topology::load_workflow_topology_from_snapshot;
use crate::config::v2::load_v2_config_from_source_store;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Compute the impact report for changed files (shared by CLI and N-API).
pub fn impact_report(
    root: &Path,
    config: Option<&Path>,
    files: &[PathBuf],
) -> Result<CiImpactReport> {
    let root = resolve_root(root)?;
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible_paths = snapshot.paths_for(&root);
    let config = load_v2_config_from_source_store(
        &root,
        config,
        &visible_paths,
        &snapshot.source_store_for(&root),
    )?;
    let set = crate::codebase::ci_graph::load_from_snapshot(&root, &config.ci, &snapshot);
    unknown_files::impact_with_warnings(&root, &set, files)
}

/// Compute the env report for a variable (shared by CLI and N-API).
pub fn env_report(root: &Path, config: Option<&Path>, var: &str) -> Result<CiEnvReport> {
    let root = resolve_root(root)?;
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible_paths = snapshot.paths_for(&root);
    let config = load_v2_config_from_source_store(
        &root,
        config,
        &visible_paths,
        &snapshot.source_store_for(&root),
    )?;
    Ok(analyze_env_from_snapshot(&root, &config.ci, var, &snapshot))
}

/// Compute the workflow topology graph (shared by CLI and N-API). Reuses
/// the same visibility snapshot for config loading and graph discovery —
/// one file-universe discovery pass per invocation, matching the sibling
/// `impact_report`/`env_report` shared entrypoints above.
pub fn topology_report(
    root: &Path,
    config: Option<&Path>,
    workflows: &[String],
) -> Result<WorkflowTopology> {
    let root = resolve_root(root)?;
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let visible_paths = snapshot.paths_for(&root);
    let config = load_v2_config_from_source_store(
        &root,
        config,
        &visible_paths,
        &snapshot.source_store_for(&root),
    )?;
    Ok(load_workflow_topology_from_snapshot(
        &root, &config.ci, &snapshot, workflows,
    ))
}
