//! Delegating facade for `production-exports-only-used-by-tests`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "production-exports-only-used-by-tests";

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        symbol_import_selectors: true,
        extends: true,
        // Side-effect and package loads are file edges, not symbol selectors.
        imports: true,
        workspace: true,
        ..Default::default()
    })
}

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef, root: &Path) -> Result<()> {
    (super::rule_set::graph_policy()
        .export_dep
        .production_exports_validate)(rule, root)
}

pub(crate) fn uses_csharp_projects(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> bool {
    (super::rule_set::graph_policy()
        .export_dep
        .production_exports_uses_csharp_projects)(root, config, files)
}

pub(crate) fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    shared: &CheckFactMap,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .export_dep
        .production_exports_check)(root, config, graph, shared, session)
}
