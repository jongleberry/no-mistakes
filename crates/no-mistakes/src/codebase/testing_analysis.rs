use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFileFacts, FamilyPathScope};
use crate::codebase::dependencies::extract::ExportedBinding;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId, TsFactLookup};
use crate::codebase::ts_resolver::TsConfig;
use crate::codebase::ts_source::facts::TsFactMap;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use oxc_ast::ast::Program;
use oxc_semantic::Semantic;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

mod catalog;
#[doc(hidden)]
pub mod discovered_tests;
pub mod dynamic_imports;
#[doc(hidden)]
pub mod integration;
pub mod matcher_properties;
pub mod plan;
mod prepared_projects;
pub mod project_filter;
pub(crate) mod project_patterns;
pub mod reliability;
pub mod runner;
pub mod runner_filter;
pub(crate) mod snapshot_files;
pub mod test_filter;
pub mod vitest_excludes;
pub mod vitest_policy;

pub(crate) use catalog::{FrameworkCatalog, FrameworkCatalogPreparation};
pub(crate) use prepared_projects::PreparedProjects;

type ConfigPaths =
    fn(&plan::FrameworkPreparationPlan, &Path, &NoMistakesConfig, &[PathBuf]) -> HashSet<PathBuf>;
type TestGlobs = fn(
    &Path,
    &str,
    &NoMistakesConfig,
    &TsConfig,
    &VisiblePathSnapshot,
    Option<&dyn PreparedProjects>,
) -> Vec<String>;
type FilterFromVisible =
    fn(&Path, &NoMistakesConfig, &[PathBuf], Option<&SourceStore>) -> test_filter::TestFileFilter;
type LegacyFilterFromVisible =
    fn(&Path, &NoMistakesConfig, &[PathBuf], bool) -> anyhow::Result<runner_filter::TestFilter>;
type CollectReliability = for<'a> fn(
    reliability::SourceDemand,
    &str,
    &'a Program<'a>,
    &Semantic<'a>,
) -> Vec<reliability::Location>;
type CollectFixtureInitializers =
    for<'a> fn(
        &'a Program<'a>,
        &Semantic<'a>,
        &[ExportedBinding],
    ) -> reliability::playwright_provenance::FixtureInitializers;
type CollectExportedProjectLists =
    for<'a> fn(&str, &'a Program<'a>, &Semantic<'a>) -> reliability::ExportedProjectLists;
type CollectTestBodies = fn(
    &Semantic<'_>,
    &str,
    &[no_mistakes_ts_facts::ast::Token],
) -> Vec<no_mistakes_testing_engine::test_no_duplicate_bodies::TestBody>;
type CollectVitestExcludes =
    for<'a> fn(&'a Program<'a>, &str, &Semantic<'a>, bool) -> vitest_excludes::CollectedExcludes;
type VitestPolicyDiagnostics = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    bool,
) -> anyhow::Result<vitest_policy::Diagnostics>;
type AssertionOwnershipEdges = fn(
    &Path,
    &[RuleDef],
    &DepGraph,
    &dyn TsFactLookup,
) -> anyhow::Result<Vec<(NodeId, NodeId, EdgeKind)>>;
type RunnerParseProgram = fn(
    &integration::PreparedIntegrationRunnerConfigs,
    &Path,
    &Program<'_>,
    &str,
) -> Option<integration::RunnerConfigFileFacts>;
type RunnerParseError = fn(
    &integration::PreparedIntegrationRunnerConfigs,
    &Path,
    String,
) -> Option<integration::RunnerConfigFileFacts>;
type RunnerParsePath = fn(
    &integration::PreparedIntegrationRunnerConfigs,
    &AnalysisSession,
    &Path,
) -> Option<integration::RunnerConfigFileFacts>;
type RunnerWithRequestCache = fn(
    &integration::PreparedIntegrationRunnerConfigs,
    Option<integration::RunnerConfigFactPlan>,
    Option<Arc<SourceStore>>,
    &mut dyn FnMut(),
) -> HashMap<PathBuf, CheckFileFacts>;

pub(crate) struct ReverseQueryTestImpactInput<'a> {
    pub(crate) root: &'a Path,
    pub(crate) abs_file: &'a Path,
    pub(crate) tsconfig_path: Option<&'a Path>,
    pub(crate) config: &'a NoMistakesConfig,
    pub(crate) visible: &'a VisiblePathSnapshot,
    pub(crate) sources: &'a Arc<SourceStore>,
    pub(crate) session: &'a Arc<AnalysisSession>,
    pub(crate) ordinary_graph_files: &'a GraphFiles,
}

type ReverseQueryTestImpact =
    fn(ReverseQueryTestImpactInput<'_>) -> anyhow::Result<(Vec<String>, TsFactMap)>;

pub struct Hooks {
    pub(crate) prepare_framework_catalog:
        fn(FrameworkCatalogPreparation<'_>) -> anyhow::Result<FrameworkCatalog>,
    pub excluded_config_paths: ConfigPaths,
    pub(crate) test_filters_from_prepared: TestGlobs,
    pub new_test_filter: fn(&Path, &NoMistakesConfig) -> test_filter::TestFileFilter,
    pub test_filter_from_visible: FilterFromVisible,
    pub legacy_filter_from_visible: LegacyFilterFromVisible,
    pub dynamic_imports_rule_id: &'static str,
    pub needs_playwright_configs: fn(&NoMistakesConfig) -> bool,
    pub needs_vitest_configs: fn(&NoMistakesConfig) -> bool,
    /// The Jest configs that the dynamic import rule reads.
    pub jest_config_paths: fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Vec<PathBuf>,
    pub vitest_roots_configured: fn(&NoMistakesConfig) -> bool,
    pub(crate) collect_reliability: CollectReliability,
    pub(crate) collect_fixture_initializers: CollectFixtureInitializers,
    pub(crate) has_local_project_list_exports: fn(&Program<'_>) -> bool,
    pub(crate) collect_exported_project_lists: CollectExportedProjectLists,
    pub(crate) collect_test_bodies: CollectTestBodies,
    pub has_vitest_candidate_exports: fn(&Program<'_>) -> bool,
    pub(crate) collect_vitest_excludes: CollectVitestExcludes,
    pub vitest_policy_rule_id: &'static str,
    pub vitest_policy_diagnostics: VitestPolicyDiagnostics,
    pub assertion_owner_rule_id: &'static str,
    pub assertion_ownership_edges: AssertionOwnershipEdges,
    pub(crate) integration_test_discovery_scope:
        fn(&Path, &[PathBuf], &NoMistakesConfig) -> FamilyPathScope,
    pub(crate) analyze_integration_program:
        fn(&Path, &Program<'_>, &str, bool) -> integration::FileAnalysis,
    pub(crate) runner_parse_program: RunnerParseProgram,
    pub(crate) runner_parse_error: RunnerParseError,
    pub(crate) runner_parse_path_for_facts: RunnerParsePath,
    pub(crate) runner_warm_parse_all: fn(&integration::PreparedIntegrationRunnerConfigs),
    pub(crate) runner_with_request_cache: RunnerWithRequestCache,
    pub(crate) reverse_query_test_impact: ReverseQueryTestImpact,
}

static HOOKS: OnceLock<&'static Hooks> = OnceLock::new();

pub fn register(hooks: &'static Hooks) {
    HOOKS.get_or_init(|| hooks);
}

pub fn hooks() -> &'static Hooks {
    HOOKS
        .get()
        .copied()
        .expect("testing analysis hooks are registered at facade startup")
}
