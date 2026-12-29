//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::WebRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_vite_prepared(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: bool,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_nextjs_interrupt(
    _: &Path,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: &DepGraph,
    _: Option<&SourceStore>,
    _: Option<&InferredRoots>,
    _: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_files_findings(_: &Path, _: &NoMistakesConfig, _: &[PathBuf]) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_aggregate_findings(
    _: &Path,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: Option<&InferredRoots>,
    _: bool,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_aggregate_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: Option<&InferredRoots>,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_redirect_advisories(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: &PreparedConfigResolver<'_>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_redirect_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: Option<&VisiblePathSnapshot>,
    _: &PreparedConfigResolver<'_>,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn passthrough_findings(diagnostics: AnalysisDiagnostics) -> Vec<RuleFinding> {
    diagnostics.findings
}

pub(in super::super) static CORE_FALLBACK: WebRules = WebRules {
    vite_validate_options: noop_validate,
    vite_check_prepared: noop_vite_prepared,
    nextjs_interrupt_validate_options: noop_validate,
    nextjs_interrupt_check: noop_nextjs_interrupt,
    nextjs_api_routes_check_files: noop_files_findings,
    nextjs_api_routes_check_aggregate: noop_aggregate_findings,
    nextjs_caching_check_files: noop_files_findings,
    nextjs_caching_diagnostics_aggregate: noop_aggregate_diagnostics,
    nextjs_redirect_validate_options: noop_validate,
    nextjs_redirect_advisories_prepared: noop_redirect_advisories,
    nextjs_redirect_diagnostics_prepared: noop_redirect_diagnostics,
    nextjs_redirect_finish_findings: passthrough_findings,
};
