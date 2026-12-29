mod access;
mod types;
#[path = "map_views.rs"]
mod views;
use super::{CheckFactStats, PlaywrightSettingsKey, PlaywrightTestFacts};
use crate::codebase::playwright_facts::{
    integration::RouteOccurrence, selectors::AppSelector, text::AppTextTarget, DiscoveredTestFile,
    StaticExportValues,
};
use crate::codebase::testing_analysis::{
    dynamic_imports::TestFacts,
    integration::{FileAnalysis as IntegrationFileAnalysis, RunnerConfigFileFacts},
    reliability::{playwright_provenance::FixtureInitializers, ExportedProjectLists},
    vitest_excludes::{CollectedExcludes, ResolvedSpreads},
};
use crate::codebase::ts_source::{
    facts::{
        react_analysis::{
            component::FileAnalysis as ReactFileAnalysis, usages::UsageFileFacts,
            ServerRouteClientBoundaryFacts,
        },
        TsFileFacts,
    },
    FileIdMap,
};
use crate::codebase::{
    dependencies::extract::ExtractedImport, rules::nextjs_no_caching::NextjsCachingFinding,
    storybook::StorybookFileFacts, ts_symbols::FileSymbols,
};
use std::{
    any::Any,
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};
use types::{
    AppSelectorOccurrencesCache, AppTextTargetsCache, PlaywrightRoutesCache,
    RouteReachableFilesCache,
};

pub(crate) type PlaywrightTestFilesByProject =
    Arc<Vec<(Option<String>, Arc<Vec<DiscoveredTestFile>>)>>;
pub(crate) type PlaywrightTestFilesBySettings =
    Arc<HashMap<PlaywrightSettingsKey, PreparedPlaywrightTests>>;

pub type PreparedPlaywrightTests = (Arc<Vec<DiscoveredTestFile>>, Arc<Vec<String>>);

#[derive(Default)]
pub struct CheckFactMap {
    pub postgres_executor_warning_scans:
        Arc<Vec<crate::codebase::postgres_analysis::executor_warning_scan::ExecutorWarningScan>>,
    pub sql_application: Option<crate::codebase::postgres_analysis::verdict::SqlRuleApplication>,
    pub sql_verdicts:
        Option<Arc<Mutex<Vec<crate::codebase::postgres_analysis::verdict::SqlObligationVerdict>>>>,
    #[doc(hidden)]
    pub baseline_sql_gaps: Option<crate::codebase::postgres_analysis::SqlGapSink>,
    pub test_body_selection:
        Option<Arc<crate::codebase::rules::test_no_duplicate_bodies::TestBodySelection>>,
    pub duplicate_body_identities:
        Option<Arc<crate::codebase::rules::test_no_duplicate_bodies::baseline::Identities>>,
    pub sql_advisories: Arc<
        OnceLock<Mutex<Vec<crate::codebase::postgres_analysis::verdict::SqlObligationVerdict>>>,
    >,
    pub accepted_statement_bounds: Arc<Mutex<Vec<super::accepted_bounds::AcceptedStatementBound>>>,
    pub companion_import_plans: Arc<Vec<Arc<super::PreparedCompanionImportPlan>>>,
    pub postgres_payload: crate::codebase::postgres_analysis::MapPayload,
    pub(crate) integration_route_links:
        crate::codebase::playwright_facts::integration::PreparedLinks,
    pub(crate) playwright_resolution: Option<Arc<super::PlaywrightModuleResolution>>,
    pub files: Vec<PathBuf>,
    pub(crate) export_projection:
        Option<Arc<crate::codebase::dependencies::graph::ExportProjection>>,
    pub graph_files: Vec<PathBuf>,
    pub graph_files_complete: bool,
    pub queue_paths: Option<super::family_scope::FamilyPathScope>,
    pub ts: FileIdMap<Arc<CheckFileFacts>>,
    pub(crate) vitest_exclude_imports: ResolvedSpreads,
    pub call_site_paths: Arc<std::collections::BTreeSet<PathBuf>>,
    pub graph_plan: crate::codebase::ts_source::facts::TsFactPlan,
    pub bun_configs: Arc<super::runner::bun::PreparedBunConfigs>,
    pub integration_runner_configs: BTreeMap<PathBuf, RunnerConfigFileFacts>,
    pub playwright_source_files: Arc<Vec<PathBuf>>,
    pub(crate) playwright_test_files_by_project: PlaywrightTestFilesByProject,
    pub(crate) playwright_test_files_by_settings: PlaywrightTestFilesBySettings,
    pub playwright_matcher_warnings: Arc<std::collections::BTreeMap<Option<String>, Vec<String>>>,
    pub stats: CheckFactStats,
    /// Deduped SQL-looking member `.query` calls that were not proven executors.
    /// Printed by the CLI; it is not a finding and does not fail the run.
    pub unproven_member_query_sql: u32,
    pub app_selector_occurrences_cache: AppSelectorOccurrencesCache,
    pub playwright_routes_cache: PlaywrightRoutesCache,
    pub(crate) app_text_targets_cache: AppTextTargetsCache,
    pub route_reachable_files_cache: RouteReachableFilesCache,
}

impl CheckFactMap {
    #[doc(hidden)]
    pub fn enable_baseline_evidence(&mut self) {
        self.enable_baseline_sql_gaps();
        self.duplicate_body_identities = Some(Arc::default());
    }

    pub fn register_fact_panics<'a>(
        &self,
        session: &crate::codebase::analysis_session::AnalysisSession,
        paths: impl IntoIterator<Item = &'a PathBuf>,
    ) {
        for path in paths {
            if let Some(error) = self
                .ts
                .get(path)
                .filter(|facts| facts.fact_extraction_panicked)
                .and_then(|facts| facts.ts.operational_error.as_deref())
            {
                crate::codebase::fact_panic::record(session, path, error);
            }
        }
    }

    /// SQL-looking member `.query` calls that were not proven to be executors.
    #[doc(hidden)]
    pub fn unproven_member_query_sql(&self) -> u32 {
        self.unproven_member_query_sql
    }

    pub fn unproven_member_query_sites(
        &self,
        root: &std::path::Path,
    ) -> Vec<crate::codebase::postgres_analysis::UnprovenMemberQuerySite> {
        if self.unproven_member_query_sql == 0 {
            return Vec::new();
        }
        (crate::codebase::postgres_analysis::hooks().unproven_sites)(root, &self.ts)
    }

    pub fn queue_source_files(&self) -> Option<Vec<PathBuf>> {
        let scope = self.queue_paths.as_ref()?;
        Some(
            self.files
                .iter()
                .filter(|path| {
                    matches!(
                        path.extension().and_then(|ext| ext.to_str()),
                        Some("ts" | "tsx" | "js" | "jsx" | "mts" | "cts" | "mjs" | "cjs")
                    ) && super::family_scope::applies(scope, path)
                })
                .cloned()
                .collect(),
        )
    }
}

#[derive(Default)]
pub struct CheckFileFacts {
    pub fact_extraction_panicked: bool,
    pub(crate) nested_controls: Option<Box<dyn Any + Send + Sync>>,
    #[doc(hidden)]
    pub test_reliability: Vec<crate::codebase::testing_analysis::reliability::Location>,
    pub(crate) duplicate_body_directives: Option<Arc<[crate::codebase::ts_source::HostDirective]>>,
    pub test_bodies: Option<Vec<crate::codebase::rules::test_no_duplicate_bodies::TestBody>>,
    pub(crate) fixture_initializers: Option<FixtureInitializers>,
    #[doc(hidden)]
    pub exported_project_lists: Option<ExportedProjectLists>,
    pub(crate) vitest_default_excludes: CollectedExcludes,
    #[doc(hidden)]
    pub csp_allowed_origins: Option<Box<dyn Any + Send + Sync>>,
    #[doc(hidden)]
    pub dynamodb_access_safety: Option<Box<dyn Any + Send + Sync>>,
    #[doc(hidden)]
    pub complexity: crate::codebase::rules::complexity::CollectedComplexity,
    pub(crate) sql_source_prerequisites: super::SqlSourcePrerequisites,
    pub ts: Arc<TsFileFacts>,
    pub(crate) lint_suppressions: Option<Box<dyn Any + Send + Sync>>,
    pub production_imports: Option<Arc<Vec<ExtractedImport>>>,
    pub source: Option<Arc<str>>,
    pub symbols: Option<Arc<FileSymbols>>,
    pub legacy_symbols: Option<Arc<FileSymbols>>,
    pub(crate) react: Option<Arc<ReactFileAnalysis>>,
    pub react_usages: Option<UsageFileFacts>,
    pub(crate) integration: Option<IntegrationFileAnalysis>,
    pub(crate) integration_runner_config: Option<RunnerConfigFileFacts>,
    pub dynamic_imports: Option<Box<TestFacts>>,
    pub(crate) nextjs_caching: Option<Vec<NextjsCachingFinding>>,
    pub(crate) nextjs_caching_low: Option<Vec<NextjsCachingFinding>>,
    pub(crate) storybook: Option<StorybookFileFacts>,
    pub postgres_file: crate::codebase::postgres_analysis::FilePayload,
    pub(crate) server_route_client_boundary: Option<ServerRouteClientBoundaryFacts>,
    pub(crate) server_route_client_boundary_error: Option<String>,
    pub(crate) playwright: Option<PlaywrightTestFacts>,
    pub(crate) visits: Option<Box<super::playwright_facts::Visits>>,
    pub(crate) playwright_test_flow: Option<crate::playwright::test_flow::FileFacts>,
    pub(crate) playwright_fetch: Option<crate::fetch::file_facts::ParsedFileFacts>,
    pub playwright_app_selectors: HashMap<(PlaywrightSettingsKey, bool), Vec<AppSelector>>,
    pub(crate) playwright_app_text_targets: HashMap<PlaywrightSettingsKey, Vec<AppTextTarget>>,
    pub(crate) playwright_static_exports: Option<StaticExportValues>,
    pub(crate) integration_route_occurrences: Vec<RouteOccurrence>,
    pub parse_error: Option<String>,
    pub legacy_symbol_parse_error: Option<String>,
    pub parsed: bool,
}
