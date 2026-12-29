//! Web-frontend rules (Next.js, Vite) registered above `no-mistakes-core`.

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

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type ViteCheckPrepared =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<Vec<RuleFinding>>;

pub type NextjsInterruptCheck = fn(
    &Path,
    &NoMistakesConfig,
    &CheckFactMap,
    &DepGraph,
    Option<&SourceStore>,
    Option<&InferredRoots>,
    Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics>;

pub type NextjsApiRoutesAggregate = fn(
    &Path,
    &NoMistakesConfig,
    &CheckFactMap,
    Option<&InferredRoots>,
    bool,
) -> Result<Vec<RuleFinding>>;

pub type NextjsCachingAggregate = fn(
    &Path,
    &NoMistakesConfig,
    &CheckFactMap,
    Option<&InferredRoots>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub type NextjsRedirectAdvisoriesPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    &PreparedConfigResolver<'_>,
) -> Result<Vec<RuleFinding>>;

pub type NextjsRedirectDiagnosticsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&VisiblePathSnapshot>,
    &PreparedConfigResolver<'_>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct WebRules {
    pub vite_validate_options: fn(&RuleDef) -> Result<()>,
    pub vite_check_prepared: ViteCheckPrepared,
    pub nextjs_interrupt_validate_options: fn(&RuleDef) -> Result<()>,
    pub nextjs_interrupt_check: NextjsInterruptCheck,
    pub nextjs_api_routes_check_files:
        fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>,
    pub nextjs_api_routes_check_aggregate: NextjsApiRoutesAggregate,
    pub nextjs_caching_check_files:
        fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>,
    pub nextjs_caching_diagnostics_aggregate: NextjsCachingAggregate,
    pub nextjs_redirect_validate_options: fn(&RuleDef) -> Result<()>,
    pub nextjs_redirect_advisories_prepared: NextjsRedirectAdvisoriesPrepared,
    pub nextjs_redirect_diagnostics_prepared: NextjsRedirectDiagnosticsPrepared,
    pub nextjs_redirect_finish_findings: fn(AnalysisDiagnostics) -> Vec<RuleFinding>,
}
