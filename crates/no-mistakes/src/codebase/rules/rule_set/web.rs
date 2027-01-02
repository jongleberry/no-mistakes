//! Web-frontend rules (React, Next.js, Vite, Storybook) registered above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver;
use crate::codebase::rules::require_storybook_stories::PreparedStorybookCheck;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod fallback;
mod playwright;
mod playwright_fallback;
pub(super) use fallback::CORE_FALLBACK;
pub use playwright::PlaywrightRules;

#[cfg(test)]
mod tests;

pub type NestedControlsCollectProgram = for<'a> fn(
    &str,
    &oxc_ast::ast::Program<'a>,
    Option<&oxc_semantic::Semantic<'a>>,
) -> Box<dyn Any + Send + Sync>;

pub type NestedControlsDiagnosticsWithGraph = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    (Option<&CheckFactMap>, Option<&DepGraph>),
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub type StorybookValidateOptions = fn(&RuleDef, &NoMistakesConfig) -> Result<()>;
pub type StorybookConfiguredStoryFiles =
    fn(&Path, &[PathBuf], &NoMistakesConfig, &SourceStore) -> Result<BTreeSet<PathBuf>>;
pub type StorybookAuthorizeSources = fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore);
pub type StorybookCheckPrepared = fn(PreparedStorybookCheck<'_>) -> Result<AnalysisDiagnostics>;
pub type StorybookCheckStandalone =
    fn(&Path, &NoMistakesConfig, Option<&Path>) -> Result<Vec<RuleFinding>>;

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
    pub nested_controls_collect_program: NestedControlsCollectProgram,
    pub nested_controls_diagnostics_with_graph: NestedControlsDiagnosticsWithGraph,
    pub nested_controls_validate_options: fn(&RuleDef) -> Result<()>,
    pub shared_pending_id_collect_program: NestedControlsCollectProgram,
    pub shared_pending_id_diagnostics_with_graph: NestedControlsDiagnosticsWithGraph,
    pub storybook_validate_options: StorybookValidateOptions,
    pub storybook_configured_story_files: StorybookConfiguredStoryFiles,
    pub storybook_authorize_configured_sources: StorybookAuthorizeSources,
    pub storybook_check_prepared: StorybookCheckPrepared,
    pub storybook_check_standalone: StorybookCheckStandalone,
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
    pub playwright: PlaywrightRules,
}
