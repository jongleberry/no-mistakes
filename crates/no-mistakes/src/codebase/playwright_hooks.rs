use super::analysis_session::PathInterner;
use super::check_facts::{
    CheckFactPlan, CheckFileFacts, PlaywrightFactPlan, PlaywrightSettingsKey, PlaywrightTestFacts,
    RunnerConfigFacts,
};
use super::dependencies::{
    extract::ImportedBinding,
    graph::{
        DepGraph, Edge, GraphBuildPlan, ImportTarget, ImportTargetMap,
        PlaywrightPreparationFailure, TsFactLookup,
    },
};
use super::playwright_facts::{
    integration::PreparedLinks, selectors::AppSelector, text::AppTextTarget, Settings,
};
use super::ts_resolver::{ImportResolution, TsConfig};
use super::ts_source::{FileIdMap, SourceStore, VisiblePathSnapshot};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use dashmap::DashMap;
use globset::GlobSet;
use no_mistakes_playwright::analysis::browser_setting_warnings::BrowserSettingUse;
use oxc_ast::ast::Program;
use oxc_semantic::SemanticBuilderReturn;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

mod navigations;
mod source;
pub(crate) use navigations::{PlaywrightNavigations, PlaywrightRouteEdges, UnreadNavigation};
pub(crate) use source::{SourceFacts, SourceRequest};

pub use no_mistakes_playwright::schema::{
    UnresolvedPlaywrightCause, UnresolvedPlaywrightProject, UnresolvedProjects,
};

#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct PlaywrightGraphScope<'a> {
    pub(crate) planned_specs: &'a [(PathBuf, String)],
    pub(crate) settings: &'a [Settings],
    pub(crate) unresolved: Option<&'a UnresolvedProjects>,
    /// The imports a spec follows to reach a navigation.
    pub(crate) imports: Option<GraphImports<'a>>,
    /// Request-scoped session and source store used to lower navigation facts lazily.
    pub(crate) navigation_lowering: Option<(
        &'a crate::codebase::analysis_session::AnalysisSession,
        &'a SourceStore,
    )>,
    #[doc(hidden)]
    pub no_page_specs: bool,
    pub(crate) integration_routes_only: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct GraphImports<'a> {
    /// What the graph already resolved.
    pub(crate) targets: &'a ImportTargetMap,
    /// Answers for an import the graph did not settle.
    pub(crate) resolver: &'a dyn ImportResolution,
}

impl GraphImports<'_> {
    pub(crate) fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        let targets = self.targets.get(importer);
        match targets.and_then(|targets| targets.get(specifier)) {
            Some(ImportTarget::File(path)) => Some(path.to_path_buf()),
            Some(ImportTarget::External) => None,
            _ => self.resolver.resolve(specifier, importer),
        }
    }
}

/// Build selector dependencies after the initial graph exists so text-locator
/// reachability can reuse its RouteImport edges instead of constructing a
/// second graph.
pub(crate) struct PlaywrightSelectorEdgeInputs<'a> {
    pub(crate) all_files: &'a [PathBuf],
    pub(crate) facts: Option<&'a dyn TsFactLookup>,
    pub(crate) partial_graph: Option<&'a DepGraph>,
    pub(crate) catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) graph_tsconfig: Option<&'a TsConfig>,
    pub(crate) snapshot: &'a VisiblePathSnapshot,
    pub(crate) prepared_settings: PlaywrightGraphScope<'a>,
    pub(crate) interner: &'a PathInterner,
    // Each app pushes the uses of an unreadable `baseURL`/`testIdAttribute` here;
    // the builder joins them on the finished graph for plan warnings.
    pub(crate) browser_setting_uses: &'a std::sync::Mutex<Vec<BrowserSettingUse>>,
}

impl PlaywrightSelectorEdgeInputs<'_> {
    pub(crate) fn route_import(&self) -> Option<(&DepGraph, &TsConfig)> {
        self.partial_graph.zip(self.graph_tsconfig)
    }
}

pub(crate) type AppSelectorOccurrencesCache =
    DashMap<(PlaywrightSettingsKey, bool), Result<Arc<Vec<AppSelector>>, String>>;
pub(crate) type AppTextTargetsCache =
    DashMap<PlaywrightSettingsKey, Result<Arc<Vec<AppTextTarget>>, String>>;

type GraphSettings = fn(
    &Path,
    GraphBuildPlan,
    &NoMistakesConfig,
    &VisiblePathSnapshot,
    bool,
) -> Result<(Vec<Settings>, Vec<PlaywrightPreparationFailure>)>;
type GraphFactPlan = fn(
    &Path,
    PlaywrightGraphScope<'_>,
    &VisiblePathSnapshot,
    &TsConfig,
    Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
) -> Result<Option<PlaywrightFactPlan>>;
type PartialGraphFactPlan = fn(
    &Path,
    &mut Vec<Settings>,
    &VisiblePathSnapshot,
    Vec<PlaywrightPreparationFailure>,
) -> (
    Option<PlaywrightFactPlan>,
    Vec<PlaywrightPreparationFailure>,
);
type RouteEdges = fn(
    &Path,
    Option<&Path>,
    &[PathBuf],
    Option<&dyn TsFactLookup>,
    (
        &VisiblePathSnapshot,
        &TsConfig,
        Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    ),
    PlaywrightGraphScope<'_>,
    &PathInterner,
) -> PlaywrightRouteEdges;
type SelectorEdges =
    fn(&Path, Option<&Path>, PlaywrightSelectorEdgeInputs<'_>) -> Result<Vec<Edge>>;
type SelectorSourceFiles =
    fn(&Path, &Settings, &GlobSet, &GlobSet, bool, &VisiblePathSnapshot) -> Vec<PathBuf>;
type CollectSourceFacts = fn(
    &Path,
    &Path,
    &str,
    &Program<'_>,
    &PlaywrightFactPlan,
    &[ImportedBinding],
    SourceRequest<'_, '_>,
) -> SourceFacts;
type CollectTestFacts = fn(
    &Path,
    &Program<'_>,
    &str,
    &PlaywrightFactPlan,
    &Option<SemanticBuilderReturn<'_>>,
) -> Option<PlaywrightTestFacts>;
type AggregateFacts =
    fn(&mut FileIdMap<CheckFileFacts>) -> (AppSelectorOccurrencesCache, AppTextTargetsCache);
type RunnerPlan = fn(&Path, &mut CheckFactPlan, &PlaywrightFactPlan, &Arc<SourceStore>);
type RouteLinks = fn(
    &Path,
    &CheckFactPlan,
    &PlaywrightFactPlan,
    &FileIdMap<CheckFileFacts>,
    RunnerConfigFacts,
) -> PreparedLinks;

#[doc(hidden)]
pub struct Hooks {
    pub(crate) graph_settings: GraphSettings,
    pub(crate) may_open_pages: fn(&Path, &[Settings], &VisiblePathSnapshot) -> bool,
    pub(crate) graph_fact_plan: GraphFactPlan,
    pub(crate) partial_graph_fact_plan: PartialGraphFactPlan,
    pub(crate) route_edges: RouteEdges,
    pub(crate) selector_edges: SelectorEdges,
    #[doc(hidden)]
    pub selector_source_files: SelectorSourceFiles,
    pub(crate) source_facts: CollectSourceFacts,
    pub(crate) test_facts: CollectTestFacts,
    pub(crate) aggregate_facts: AggregateFacts,
    #[doc(hidden)]
    pub runner_plan: RunnerPlan,
    pub(crate) route_links: RouteLinks,
}

static HOOKS: OnceLock<&'static Hooks> = OnceLock::new();

pub(crate) fn register(hooks: &'static Hooks) {
    HOOKS.get_or_init(|| hooks);
}

#[doc(hidden)]
pub fn hooks() -> &'static Hooks {
    HOOKS
        .get()
        .expect("Playwright analysis hooks registered by the facade")
}
