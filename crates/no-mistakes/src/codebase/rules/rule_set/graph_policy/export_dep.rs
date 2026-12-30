//! Dependency and cross-package graph/policy rule hooks.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, PreparedGraphConfig, TsFactLookup,
};
use crate::codebase::rules::forbidden_dependencies::PreparedConfig;
use crate::codebase::rules::{PreparedPlaywrightProjectCatalog, PreparedVitestProjectCatalog};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type ProductionExportsCheck = fn(
    &Path,
    &NoMistakesConfig,
    &DepGraph,
    &CheckFactMap,
    Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics>;

pub type ForbiddenWorkspaceClosureCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore) -> Result<Vec<RuleFinding>>;

pub type ForbiddenCallsCheck = fn(
    &Path,
    &NoMistakesConfig,
    &DepGraph,
    Option<&PreparedVitestProjectCatalog>,
    Option<&PreparedPlaywrightProjectCatalog>,
    &[PathBuf],
    Option<&dyn TsFactLookup>,
) -> Result<AnalysisDiagnostics>;

pub type ForbiddenDependenciesCheckWithConfig =
    fn(&Path, &NoMistakesConfig, Option<&Path>, Option<&Path>) -> Result<Vec<RuleFinding>>;

pub type ForbiddenDependenciesDiagnostics = fn(
    &Path,
    &NoMistakesConfig,
    PreparedConfig<'_>,
    &CheckFactMap,
    Option<&PreparedGraphConfig>,
    Option<&InferredRoots>,
    &DepGraph,
) -> Result<AnalysisDiagnostics>;

pub type CrossModuleCheck =
    fn(&DepGraph, &NoMistakesConfig, &CheckFactMap, &str) -> Result<AnalysisDiagnostics>;

pub type RelativeImportsValidateOptions =
    fn(&Path, Option<&Path>, &NoMistakesConfig, &IndexedWorkspaceMap) -> Result<()>;

pub type RelativeImportsCheck = fn(
    &Path,
    &NoMistakesConfig,
    &CheckFactMap,
    &DepGraph,
    &IndexedWorkspaceMap,
    &AnalysisSession,
) -> Result<AnalysisDiagnostics>;

pub struct ExportDepRules {
    pub production_exports_validate: fn(&RuleDef, &Path) -> Result<()>,
    pub production_exports_uses_csharp_projects: fn(&Path, &NoMistakesConfig, &[PathBuf]) -> bool,
    pub production_exports_check: ProductionExportsCheck,
    pub forbidden_workspace_closure_validate: fn(&RuleDef) -> Result<()>,
    pub forbidden_workspace_closure_check: ForbiddenWorkspaceClosureCheck,
    pub forbidden_calls_validate: fn(&RuleDef) -> Result<()>,
    pub forbidden_calls_graph_plan: fn(&NoMistakesConfig) -> Option<GraphBuildPlan>,
    pub forbidden_calls_check: ForbiddenCallsCheck,
    pub forbidden_dependencies_validate: fn(&RuleDef, &Path) -> Result<()>,
    pub forbidden_dependencies_check_with_config: ForbiddenDependenciesCheckWithConfig,
    pub forbidden_dependencies_diagnostics: ForbiddenDependenciesDiagnostics,
    pub cross_module_validate_component_spreads: fn(&RuleDef) -> Result<()>,
    pub cross_module_check: CrossModuleCheck,
    pub relative_imports_accept_options: fn(&RuleDef) -> Result<()>,
    pub relative_imports_validate_options: RelativeImportsValidateOptions,
    pub relative_imports_check: RelativeImportsCheck,
}
