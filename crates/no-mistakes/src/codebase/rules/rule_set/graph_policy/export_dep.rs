//! Dependency and cross-package graph/policy rule hooks.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::{DepGraph, PreparedGraphConfig};
use crate::codebase::rules::forbidden_dependencies::PreparedConfig;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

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
    pub forbidden_dependencies_validate: fn(&RuleDef, &Path) -> Result<()>,
    pub forbidden_dependencies_check_with_config: ForbiddenDependenciesCheckWithConfig,
    pub forbidden_dependencies_diagnostics: ForbiddenDependenciesDiagnostics,
    pub relative_imports_accept_options: fn(&RuleDef) -> Result<()>,
    pub relative_imports_validate_options: RelativeImportsValidateOptions,
    pub relative_imports_check: RelativeImportsCheck,
}
