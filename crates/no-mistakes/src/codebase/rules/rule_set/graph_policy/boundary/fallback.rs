//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::BoundaryRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::ts_source::facts::react_analysis::ServerRouteClientBoundaryFacts;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_extract_program(
    _: &Path,
    _: &str,
    _: &oxc_ast::ast::Program<'_>,
    _: Option<crate::codebase::ts_source::facts::react_analysis::BoundaryScope<'_>>,
) -> ServerRouteClientBoundaryFacts {
    ServerRouteClientBoundaryFacts::default()
}

fn noop_configured_native_paths(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: Option<&SourceStore>,
) -> BTreeSet<PathBuf> {
    BTreeSet::new()
}

fn noop_extract_native(_: &Path, _: &str) -> (ServerRouteClientBoundaryFacts, Option<String>) {
    (ServerRouteClientBoundaryFacts::default(), None)
}

fn noop_uses_csharp(_: &Path, _: &NoMistakesConfig, _: &[PathBuf]) -> bool {
    false
}

fn noop_check(_: &Path, _: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_server_route_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: &SourceStore,
    _: Option<&InferredRoots>,
    _: bool,
    _: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_sourced_check(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_alias_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

pub(in crate::codebase::rules::rule_set::graph_policy) const CORE_FALLBACK: BoundaryRules =
    BoundaryRules {
        server_route_validate: noop_validate,
        server_route_extract_program: noop_extract_program,
        server_route_configured_native_paths: noop_configured_native_paths,
        server_route_extract_native: noop_extract_native,
        server_route_uses_csharp_projects: noop_uses_csharp,
        server_route_check: noop_check,
        server_route_diagnostics: noop_server_route_diagnostics,
        workspace_cycles_validate: noop_validate,
        workspace_cycles_check: noop_sourced_check,
        tsconfig_alias_validate: noop_validate,
        tsconfig_alias_check: noop_check,
        tsconfig_alias_diagnostics: noop_alias_diagnostics,
        tsconfig_coverage_validate: noop_validate,
        tsconfig_coverage_check: noop_sourced_check,
    };
