pub struct DepGraph {
    root: PathBuf,
    pub(crate) rust_test_facts: rust_test_facts::RustTestFacts,
    pub(crate) dotnet_configured_projects: Vec<(PathBuf, bool)>,
    dotnet_solution_errors: Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
    dotnet_project_diagnostics: Vec<crate::codebase::dotnet::DotnetSolutionDiagnostic>,
    /// Edges whose only evidence is a parsed correspondence reference.
    supplemental_references: FxHashSet<Edge>,
    /// Base canonical graph built from source facts. Vitest setup edges stay
    /// compact until a graph traversal requests adjacency.
    edges: EdgeIndex<NodeId, EdgeKind>,
    /// Per-file callable roots avoid rescanning the catalog for each Vitest root.
    callable_nodes_by_file: FxHashMap<PathBuf, Vec<NodeId>>,
    callable_export_resolutions: FxHashMap<(PathBuf, String), ExportedCallableResolution>,
    module_files: FxHashMap<String, FxHashSet<PathBuf>>,
    resolved_call_sites: Vec<ResolvedCallSite>,
    assertion_call_sites: AssertionCallSites,
    call_execution: CallExecution,
    root_mock_boundaries: FxHashMap<PathBuf, RootMockBoundaries>,
    opaque_external_members: FxHashMap<PathBuf, OpaqueExternalMembers>,
    call_prerequisites: CallPrerequisites,
    /// Class ancestry records in deterministic preparation order. Empty unless
    /// the graph was built with [`GraphBuildPlan::extends`].
    class_declarations: Vec<ClassDeclaration>,
    class_ancestry: std::sync::Arc<crate::codebase::analysis_session::class_ancestry::ClassAncestry>,
    /// Ranges into the sorted `resolved_call_sites` vector, keyed by file.
    /// Per-file membership and scans must use this instead of walking the
    /// whole-repo site list.
    call_sites_by_file: FxHashMap<PathBuf, std::ops::Range<usize>>,
    vitest_setup_projects: Vec<VitestSetupProject>,
    playwright_owners: OnceLock<playwright_ownership::NestedOwners>,
    effective_edges: OnceLock<crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>>,
    test_runtime: OnceLock<TestRuntimeEdges>,
    language_symbols: Option<Arc<crate::codebase::lang_frontends::CollectedLangFacts>>,
    pub(crate) implicit_initializers: std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<PathBuf>>,
    pub(crate) go: go_graph_facts::GoGraphFacts,
    /// What the Swift facts behind these edges could not read.
    pub(crate) swift_warnings: Vec<crate::swift_api::SwiftWarning>,
    route_gaps: RouteGaps,
    launch_gaps: Vec<crate::codebase::ts_process_spawn::LaunchGap>,
    name_gaps: Vec<NameGap>,
    version_gaps: Vec<crate::codebase::workspace_resolution::VersionGap>,
    native_unknowns: NativeUnknowns,
    /// SwiftPM target members, excluding Xcode-only and unassigned sources.
    pub(crate) swift_package_files: FxHashSet<PathBuf>,
    pub(crate) csharp_files: FxHashMap<PathBuf, Option<PathBuf>>,
    native_syntax_gaps: FxHashMap<PathBuf, Vec<crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap>>,
    parse_errors: HashMap<PathBuf, String>,
    resource_edge_details: ResourceEdgeDetails,
    selector_import_sites: SelectorImportSites,
    resource_diagnostics: Vec<ResourceGraphDiagnostic>,
    playwright_navigations: crate::codebase::playwright_hooks::PlaywrightNavigations,
    unresolved_playwright_projects:
        Vec<crate::codebase::playwright_hooks::UnresolvedPlaywrightProject>,
    skipped_http_helpers: Vec<(PathBuf, Vec<SkippedHttpHelperCall>)>,
    browser_setting_warnings:
        Vec<no_mistakes_playwright::analysis::browser_setting_warnings::BrowserSettingWarning>,
    include_mapped_imports: bool,
    pub(crate) import_targets: ImportTargetMap,
    visible_files: std::sync::Arc<Vec<PathBuf>>,
    backend_route_files: crate::fx::PathSet,
}
include!("builder_request_type.rs");
impl DepGraph {
    pub(crate) fn build_with_plan_files_prepared_config_facts_and_resolution_cache(
        input: PreparedGraphBuild<'_>,
    ) -> Result<Self> {
        Self::build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
            input,
            crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current()),
        )
    }

    pub(crate) fn build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
        input: PreparedGraphBuild<'_>,
        session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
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
        Self::build_with_plan_files_options_and_facts(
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
    pub(crate) fn build_with_plan_files_config_and_facts(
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
