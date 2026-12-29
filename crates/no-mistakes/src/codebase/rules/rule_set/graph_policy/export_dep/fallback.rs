//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::ExportDepRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, PreparedGraphConfig, TsFactLookup,
};
use crate::codebase::rules::forbidden_calls::RULE_ID as FORBIDDEN_CALLS;
use crate::codebase::rules::forbidden_dependencies::PreparedConfig;
use crate::codebase::rules::{PreparedPlaywrightProjectCatalog, PreparedVitestProjectCatalog};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_validate_with_root(_: &RuleDef, _: &Path) -> Result<()> {
    Ok(())
}

fn noop_uses_csharp(_: &Path, _: &NoMistakesConfig, _: &[PathBuf]) -> bool {
    false
}

fn noop_production_exports(
    _: &Path,
    _: &NoMistakesConfig,
    _: &DepGraph,
    _: &CheckFactMap,
    _: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_workspace_closure(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn fallback_forbidden_calls_graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config
        .rule_configured(FORBIDDEN_CALLS)
        .then(|| GraphBuildPlan {
            calls: true,
            ..GraphBuildPlan::default()
        })
}

fn noop_forbidden_calls(
    _: &Path,
    _: &NoMistakesConfig,
    _: &DepGraph,
    _: Option<&PreparedVitestProjectCatalog>,
    _: Option<&PreparedPlaywrightProjectCatalog>,
    _: &[PathBuf],
    _: Option<&dyn TsFactLookup>,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_forbidden_dependencies_config(
    _: &Path,
    _: &NoMistakesConfig,
    _: Option<&Path>,
    _: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

fn noop_forbidden_dependencies_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: PreparedConfig<'_>,
    _: &CheckFactMap,
    _: Option<&PreparedGraphConfig>,
    _: Option<&InferredRoots>,
    _: &DepGraph,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_cross_module(
    _: &DepGraph,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: &str,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_relative_imports_validate(
    _: &Path,
    _: Option<&Path>,
    _: &NoMistakesConfig,
    _: &IndexedWorkspaceMap,
) -> Result<()> {
    Ok(())
}

fn noop_relative_imports_check(
    _: &Path,
    _: &NoMistakesConfig,
    _: &CheckFactMap,
    _: &DepGraph,
    _: &IndexedWorkspaceMap,
    _: &AnalysisSession,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

pub(in crate::codebase::rules::rule_set::graph_policy) const CORE_FALLBACK: ExportDepRules =
    ExportDepRules {
        production_exports_validate: noop_validate_with_root,
        production_exports_uses_csharp_projects: noop_uses_csharp,
        production_exports_check: noop_production_exports,
        forbidden_workspace_closure_validate: noop_validate,
        forbidden_workspace_closure_check: noop_workspace_closure,
        forbidden_calls_validate: noop_validate,
        forbidden_calls_graph_plan: fallback_forbidden_calls_graph_plan,
        forbidden_calls_check: noop_forbidden_calls,
        forbidden_dependencies_validate: noop_validate_with_root,
        forbidden_dependencies_check_with_config: noop_forbidden_dependencies_config,
        forbidden_dependencies_diagnostics: noop_forbidden_dependencies_diagnostics,
        cross_module_validate_component_spreads: noop_validate,
        cross_module_check: noop_cross_module,
        relative_imports_accept_options: noop_validate,
        relative_imports_validate_options: noop_relative_imports_validate,
        relative_imports_check: noop_relative_imports_check,
    };
