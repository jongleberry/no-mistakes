/// Runner projects parsed once for a request and reused by graph test filters
/// and every framework-specific discovery view.
#[doc(hidden)]
pub struct PreparedTestProjects {
    #[doc(hidden)]
    pub plain_vitest_json: bool,
    pub unresolved_playwright_projects:
        Vec<crate::codebase::playwright_hooks::UnresolvedPlaywrightProject>,
    pub playwright_config_projects:
        Vec<crate::integration_tests::runner_config::PlaywrightConfigProjects>,
    pub jest_gaps: BTreeMap<(PathBuf, crate::integration_tests::types::JestGap), u32>,
    pub vitest_plan_gaps: crate::integration_tests::runner_config::VitestPlanGaps,
    root: PathBuf,
    reserved_playwright: Option<Vec<ConfigProject>>,
    projects: BTreeMap<TestRunner, std::result::Result<Vec<ConfigProject>, String>>,
    bound_mappers: BTreeMap<(TestRunner, usize), Vec<BoundMapper>>,
    setup_link_aliases: BTreeMap<PathBuf, Vec<PathBuf>>,
    linked_roots: Vec<crate::integration_tests::runner_config::LinkedDiscoveryRoot>,
    linked_discovery_tests: linked_discovery::LinkedTestMap,
    discovery_files: Vec<PathBuf>,
    graph_facts: crate::codebase::ts_source::facts::TsFactMap,
    graph_route_occurrences:
        BTreeMap<PathBuf, Vec<crate::codebase::playwright_facts::integration::RouteOccurrence>>,
    dotnet_facts: Option<crate::codebase::dotnet::DotnetFactMap>,
    swift_facts: Option<crate::codebase::swift::SwiftFactMap>,
    cargo_targets: Option<cargo_targets::CargoTargets>,
    go_work: Option<go_commands::GoWork>,
    go_module_boundaries: Option<crate::codebase::lang_frontends::GoModuleBoundaries>,
}

impl PreparedTestProjects {
    /// Returns the precomputed Go module boundaries for this request.
    pub fn go_module_boundaries(
        &self,
    ) -> Option<&crate::codebase::lang_frontends::GoModuleBoundaries> {
        self.go_module_boundaries.as_ref()
    }
}

/// Request-local graph inputs and framework demand used during test-project preparation.
#[doc(hidden)]
pub struct PreparedTestProjectRequest<'a> {
    /// The request's already-filtered candidate universe. Framework projections
    /// borrow this instead of rebuilding it from the visible-path inventory.
    pub discovery_files: &'a [PathBuf],
    pub graph: (
        &'a [PathBuf],
        crate::codebase::ts_source::facts::TsFactPlan,
        crate::codebase::ts_source::facts::TsFactContext,
    ),
    pub sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    pub collect_graph_facts: bool,
    pub playwright: Option<crate::codebase::check_facts::PlaywrightFactPlan>,
    pub preparation_plan: &'a FrameworkPreparationPlan,
}
