//! Checks React lists that guard row mutations with a single shared pending ID.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "react-no-shared-pending-id";

/// Imports resolve through the canonical graph, to follow custom hooks and child components.
pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        imports: true,
        ..Default::default()
    })
}

/// Every script file: a selected component may import a hook or child outside `include`.
#[doc(hidden)]
pub fn required_files(
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    if config.rule_applications(RULE_ID).into_iter().next().is_none() {
        return Ok(Arc::default());
    }
    Ok(Arc::new(
        files
            .iter()
            .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
            .cloned()
            .collect(),
    ))
}

pub(crate) fn collect_program_opaque(
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    semantic: Option<&oxc_semantic::Semantic<'_>>,
) -> Box<dyn std::any::Any + Send + Sync> {
    (super::rule_set::web().shared_pending_id_collect_program)(source, program, semantic)
}

/// Check scoped JS/TS/JSX/TSX files for shared scalar pending IDs across row mutations.
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let plan = CheckFactPlan {
        shared_pending_id_paths: required_files(config, files)?,
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            plan.shared_pending_id_paths.iter().cloned().collect(),
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    Ok(
        diagnostics_with_graph(root, config, files, (Some(&facts), None), &sources, None, false)?
            .findings,
    )
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    Ok(
        diagnostics_with_graph(root, config, files, (facts, None), sources, session, true)?
            .findings,
    )
}

/// Entry point of the aggregate check, which holds the canonical graph.
#[doc(hidden)]
pub fn diagnostics_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts_and_graph: (Option<&CheckFactMap>, Option<&DepGraph>),
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::web().shared_pending_id_diagnostics_with_graph)(
        root,
        config,
        files,
        facts_and_graph,
        sources,
        session,
        defer_suppression,
    )
}
