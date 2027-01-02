pub struct DepGraph {
    root: PathBuf,
    #[doc(hidden)]
    pub rust_test_facts: rust_test_facts::RustTestFacts,
    #[doc(hidden)]
    pub dotnet_configured_projects: Vec<(PathBuf, bool)>,
    dotnet_solution_errors: Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
    dotnet_project_diagnostics: Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
    supplemental_references: FxHashSet<Edge>, // Only evidenced by parsed correspondence references.
    test_plan_queue_edges: FxHashSet<Edge>,
    edges: EdgeIndex<NodeId, EdgeKind>, // Vitest setup edges stay compact until requested.
    edge_roles: EdgeRoles,
    /// Per-file callable roots stored contiguously to avoid per-file Vec allocations.
    callable_nodes: Box<[NodeId]>,
    callable_nodes_by_file: FxHashMap<Arc<Path>, std::ops::Range<usize>>,
    callable_export_resolutions: CallableExportResolutions,
    module_files: FxHashMap<String, FxHashSet<PathBuf>>,
    resolved_call_sites: Vec<ResolvedCallSite>,
    assertion_call_sites: AssertionCallSites,
    call_execution: CallExecution,
    root_mock_boundaries: FxHashMap<PathBuf, RootMockBoundaries>,
    opaque_external_members: FxHashMap<PathBuf, OpaqueExternalMembers>,
    call_prerequisites: CallPrerequisites,
    /// Class ancestry records; empty unless built with [`GraphBuildPlan::extends`].
    class_declarations: Vec<ClassDeclaration>,
    class_ancestry: Arc<crate::codebase::analysis_session::class_ancestry::ClassAncestry>,
    /// Per-file ranges avoid scanning all sorted `resolved_call_sites`.
    call_sites_by_file: FxHashMap<Arc<Path>, std::ops::Range<usize>>,
    vitest_setup_projects: Vec<VitestSetupProject>,
    playwright_owners: OnceLock<playwright_ownership::NestedOwners>,
    effective_edges: OnceLock<SetupTraversal>,
    test_runtime: OnceLock<TestRuntimeEdges>,
    language_symbols: Option<Arc<crate::codebase::lang_frontends::CollectedLangFacts>>,
    #[doc(hidden)]
    pub implicit_initializers: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    pub(crate) go: go_graph_facts::GoGraphFacts,
    /// What the Swift facts behind these edges could not read.
    pub(crate) swift_warnings: Vec<crate::swift_api::SwiftWarning>,
    route_gaps: RouteGaps,
    launch_gaps: Vec<crate::codebase::ts_process_spawn::LaunchGap>,
    name_gaps: Vec<NameGap>,
    version_gaps: Vec<crate::codebase::workspace_resolution::VersionGap>,
    native_unknowns: NativeUnknowns,
    /// SwiftPM target members, excluding Xcode-only and unassigned sources.
    pub swift_package_files: FxHashSet<PathBuf>,
    pub csharp_files: FxHashMap<PathBuf, Option<PathBuf>>,
    native_syntax_gaps: FxHashMap<
        PathBuf,
        Vec<crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap>,
    >,
    parse_errors: HashMap<PathBuf, String>,
    component_scripts: HashMap<PathBuf, builder_core_components::Scripts>,
    component_resource_gaps: HashMap<PathBuf, String>,
    pub(crate) config_input_gaps: std::collections::BTreeMap<PathBuf, (crate::codebase::ts_resolver::TsConfigDiagnosticKind, String)>,
    resource_edge_details: ResourceEdgeDetails,
    selector_import_sites: SelectorImportSites,
    resource_diagnostics: Vec<ResourceGraphDiagnostic>,
    plan_diagnostics: OnceLock<plan_resources::DiagnosticIndex>,
    playwright_navigations: crate::codebase::playwright_hooks::PlaywrightNavigations,
    unresolved_playwright_projects: Vec<crate::codebase::playwright_hooks::UnresolvedPlaywrightProject>,
    skipped_http_helpers: Vec<(PathBuf, Vec<SkippedHttpHelperCall>)>,
    browser_setting_warnings:
        Vec<no_mistakes_playwright::analysis::browser_setting_warnings::BrowserSettingWarning>,
    plan_links: Option<Arc<LinkedInputs>>,
    include_mapped_imports: bool,
    pub import_targets: ImportTargetMap,
    visible_files: Arc<Vec<PathBuf>>,
    backend_route_files: crate::fx::PathSet,
    angular: angular_edges::AngularGraphData,
}
include!("builder_request_type.rs");
impl DepGraph {
    #[doc(hidden)]
    pub fn build_with_plan_files_prepared_config_and_all_facts(
        input: PreparedGraphBuild<'_>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
        defer_fixtures: bool,
    ) -> Result<Self> {
        let PreparedGraphBuild {
            root,
            tsconfig,
            tsconfig_catalog,
            plan,
            graph_files,
            config_path,
            prepared,
            facts,
            import_resolution_cache,
            dotnet_facts,
            swift_facts,
            swift_reverse_seeds,
            visible_paths,
        } = input;
        Self::build_with_fixture_policy(
            GraphEdgeBuildInputs {
                route_projection: Default::default(),
                root,
                tsconfig,
                tsconfig_catalog,
                plan: prepared.effective_plan(plan),
                graph_files,
                workspace: Some(prepared.workspace()),
                config_options: prepared.options.as_ref(),
                playwright_settings: prepared.playwright_scope(),
                config_path,
                dotnet_facts,
                swift_facts,
                swift_reverse_seeds,
                import_resolution_cache,
                visible_paths,
                workflow_documents: prepared.workflow_documents(),
                interner: session.interner_arc(),
            },
            facts,
            SuppliedFactPolicy::RequireComplete,
            session,
            defer_fixtures,
        )
    }
    pub(crate) fn build_with_plan_files_prepared_config_and_swift_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        graph_files: &GraphFiles,
        config_path: Option<&Path>,
        prepared: &PreparedGraphConfig,
        swift_facts: &crate::codebase::swift::SwiftFactMap,
    ) -> Result<Self> {
        let session =
            crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
        Self::build_with_plan_files_options_and_facts(
            GraphEdgeBuildInputs {
                route_projection: Default::default(),
                root,
                tsconfig,
                tsconfig_catalog: None,
                plan: prepared.effective_plan(plan),
                graph_files,
                workspace: Some(prepared.workspace()),
                config_options: prepared.options.as_ref(),
                playwright_settings: prepared.playwright_scope(),
                config_path,
                dotnet_facts: None,
                swift_facts: Some(swift_facts),
                swift_reverse_seeds: None,
                import_resolution_cache: None,
                visible_paths: None,
                workflow_documents: prepared.workflow_documents(),
                interner: session.interner_arc(),
            },
            None,
            SuppliedFactPolicy::RequireComplete,
            session,
        )
    }
    /// Standalone/lazy graph build. Check, analyzeProject, and prepared-rule
    /// builders require complete supplied facts instead of filling sparse gaps.
    pub fn build_with_plan_files_config_and_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        graph_files: &GraphFiles,
        config_path: Option<&Path>,
        facts: Option<&dyn TsFactLookup>,
    ) -> Result<Self> {
        let session =
            crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
        // Interner-only session: graph config still uses TestFileFilter::new.
        let config_options = graph_config_options_for_plan_with_config_and_session(
            root,
            plan,
            config_path,
            None,
            Some(graph_files.all()),
        );
        Self::build_with_plan_files_options_and_facts(
            GraphEdgeBuildInputs {
                route_projection: Default::default(),
                root,
                tsconfig,
                tsconfig_catalog: None,
                plan,
                graph_files,
                workspace: None,
                config_options: config_options.as_ref(),
                playwright_settings: Default::default(),
                config_path,
                dotnet_facts: None,
                swift_facts: None,
                swift_reverse_seeds: None,
                import_resolution_cache: None,
                visible_paths: None,
                workflow_documents: None,
                interner: session.interner_arc(),
            },
            facts,
            SuppliedFactPolicy::FillSparse,
            session,
        )
    }
}
