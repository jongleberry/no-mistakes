impl DepGraph {
    /// Import-only adjacency from one lazy reachable walk. Not the canonical
    /// full-universe graph: only files the union of import roots actually reached.
    pub(crate) fn from_import_edges(
        root: PathBuf,
        edges: Vec<CanonicalEdge<NodeId, EdgeKind>>,
        edge_roles: EdgeRoles,
        nodes: impl IntoIterator<Item = NodeId>,
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        session.record_work("graph.builds", 1);
        let mut graph = Self::from_edge_index(root, EdgeIndex::from_edges_and_nodes(edges, nodes));
        graph.edge_roles = edge_roles;
        record_graph_observability(&graph, session);
        graph
    }

    fn from_edge_index(root: PathBuf, edges: EdgeIndex<NodeId, EdgeKind>) -> Self {
        Self {
            root,
            rust_test_facts: Default::default(),
            dotnet_configured_projects: Vec::new(),
            dotnet_solution_errors: Vec::new(),
            dotnet_project_diagnostics: Vec::new(),
            edges,
            edge_roles: fx_map(),
            callable_nodes: Box::new([]),
            callable_nodes_by_file: fx_map(),
            callable_export_resolutions: fx_map(),
            module_files: fx_map(),
            resolved_call_sites: Vec::new(),
            assertion_call_sites: AssertionCallSites::default(),
            call_execution: fx_map(),
            opaque_external_members: fx_map(),
            call_prerequisites: CallPrerequisites::default(),
            class_declarations: Vec::new(),
            class_ancestry: Default::default(),
            call_sites_by_file: fx_map(),
            vitest_setup_projects: Vec::new(),
            playwright_owners: Default::default(),
            effective_edges: OnceLock::new(),
            test_runtime: OnceLock::new(),
            language_symbols: None,
            implicit_initializers: Default::default(),
            go: Default::default(),
            swift_warnings: Vec::new(),
            route_gaps: Default::default(),
            launch_gaps: Vec::new(),
            name_gaps: Vec::new(),
            version_gaps: Vec::new(),
            native_unknowns: fx_map(),
            swift_package_files: Default::default(),
            csharp_files: Default::default(),
            native_syntax_gaps: fx_map(),
            supplemental_references: fx_set(),
            test_plan_queue_edges: fx_set(),
            parse_errors: HashMap::new(),
            component_scripts: HashMap::new(),
            component_resource_gaps: HashMap::new(),
            config_input_gaps: std::collections::BTreeMap::new(),
            resource_edge_details: fx_map(),
            selector_import_sites: SelectorImportSites::default(),
            unresolved_playwright_projects: Vec::new(),
            resource_diagnostics: Vec::new(),
            plan_diagnostics: OnceLock::new(),
            playwright_navigations: Default::default(),
            skipped_http_helpers: Vec::new(),
            browser_setting_warnings: Vec::new(),
            plan_links: None,
            include_mapped_imports: true,
            import_targets: fx_map(),
            visible_files: Default::default(),
            backend_route_files: crate::fx::fx_set(),
            angular: Default::default(),
            root_mock_boundaries: fx_map(),
            vitest_mock_plan: Default::default(),
        }
    }
}
