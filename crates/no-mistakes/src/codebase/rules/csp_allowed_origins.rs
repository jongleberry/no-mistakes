use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "csp-allowed-origins";

pub(crate) fn collect_for_plan_opaque(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
) -> Option<Box<dyn std::any::Any + Send + Sync>> {
    plan.csp_allowed_origins_paths
        .contains(path)
        .then(|| (super::rule_set::quality().ts_graph.csp_collect_for_plan)(path, source, program))
}

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Arc<BTreeSet<PathBuf>>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Arc::new(BTreeSet::new()));
    }
    (super::rule_set::quality().ts_graph.csp_required_files)(root, config, files)
}

/// Check configured JS/TS/JSX/TSX files for third-party browser origins missing from CSP.
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files(root, config, files).map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<AnalysisDiagnostics> {
    let paths = required_files(root, config, files)?;
    let sources = super::source_store_for_files(files);
    let target_paths: Vec<PathBuf> = paths.iter().cloned().collect();
    let plan = CheckFactPlan {
        csp_allowed_origins_paths: paths,
        ..Default::default()
    };
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            target_paths,
            Vec::new(),
            plan,
            None,
            Arc::clone(&sources),
        );
    diagnostics_prepared(root, config, files, Some(&facts), &sources, None, false)
}

#[doc(hidden)]
pub fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, facts, sources, session, true)
        .map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    (super::rule_set::quality().ts_graph.csp_diagnostics_prepared)(
        root,
        config,
        files,
        facts,
        sources,
        session,
        defer_suppression,
    )
}
