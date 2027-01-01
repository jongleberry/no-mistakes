//! Delegating facade for `no-cross-package-relative-imports`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;

pub const RULE_ID: &str = "no-cross-package-relative-imports";

pub(in crate::codebase::rules) fn accept_declared_options(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .export_dep
        .relative_imports_accept_options)(rule)
}

pub(super) fn validate_options(
    root: &Path,
    config_path: Option<&Path>,
    config: &NoMistakesConfig,
    workspace: &IndexedWorkspaceMap,
) -> Result<()> {
    (super::rule_set::graph_policy()
        .export_dep
        .relative_imports_validate_options)(root, config_path, config, workspace)
}

pub(super) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    graph: &DepGraph,
    workspace: &IndexedWorkspaceMap,
    session: &AnalysisSession,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .export_dep
        .relative_imports_check)(root, config, shared, graph, workspace, session)
}
