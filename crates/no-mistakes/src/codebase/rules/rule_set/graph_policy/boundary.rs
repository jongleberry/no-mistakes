//! Server-route boundary, workspace-cycle, and tsconfig rule hooks registered above `no-mistakes-core`.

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

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type ServerRouteExtractProgram = fn(
    &Path,
    &str,
    &oxc_ast::ast::Program<'_>,
    Option<crate::codebase::ts_source::facts::react_analysis::BoundaryScope<'_>>,
) -> ServerRouteClientBoundaryFacts;

pub type ServerRouteConfiguredNativePaths =
    fn(&Path, &NoMistakesConfig, &[PathBuf], Option<&SourceStore>) -> BTreeSet<PathBuf>;

pub type ServerRouteExtractNative =
    fn(&Path, &str) -> (ServerRouteClientBoundaryFacts, Option<String>);

pub type ServerRouteDiagnostics = fn(
    &Path,
    &NoMistakesConfig,
    &CheckFactMap,
    &SourceStore,
    Option<&InferredRoots>,
    bool,
    Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics>;

pub type TsconfigAliasDiagnostics =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

pub type SourcedRuleCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore) -> Result<Vec<RuleFinding>>;

pub struct BoundaryRules {
    pub server_route_validate: fn(&RuleDef) -> Result<()>,
    pub server_route_extract_program: ServerRouteExtractProgram,
    pub server_route_configured_native_paths: ServerRouteConfiguredNativePaths,
    pub server_route_extract_native: ServerRouteExtractNative,
    pub server_route_uses_csharp_projects: fn(&Path, &NoMistakesConfig, &[PathBuf]) -> bool,
    pub server_route_check: fn(&Path, &NoMistakesConfig) -> Result<Vec<RuleFinding>>,
    pub server_route_diagnostics: ServerRouteDiagnostics,
    pub workspace_cycles_validate: fn(&RuleDef) -> Result<()>,
    pub workspace_cycles_check: SourcedRuleCheck,
    pub tsconfig_alias_validate: fn(&RuleDef) -> Result<()>,
    pub tsconfig_alias_check: fn(&Path, &NoMistakesConfig) -> Result<Vec<RuleFinding>>,
    pub tsconfig_alias_diagnostics: TsconfigAliasDiagnostics,
    pub tsconfig_coverage_validate: fn(&RuleDef) -> Result<()>,
    pub tsconfig_coverage_check: SourcedRuleCheck,
}
