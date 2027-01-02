impl GraphBuildPlan {
    /// Runners may load package entries even when TypeScript resolves a paths alias.
    /// Playwright selector analysis still uses route-import edges internally,
    /// but generic test impact must retain ordinary call-scope pruning so an
    /// import in a never-called loader does not select unrelated tests.
    pub fn test_impact() -> Self {
        Self {
            runtime_workspace_entries: true,
            injected_require: true,
            recall_route_matching: true,
            route_imports: false,
            // Test planning follows a replacement per test target instead of as an edge.
            angular_replacements: false,
            ..Self::all()
        }
    }

    /// Minimal plan for import-only traversal (no routes, queues, http, etc.).
    pub fn imports_and_workspace() -> Self {
        Self {
            imports: true,
            workspace: true,
            ..Self::default()
        }
    }

    pub fn with_import_roles(mut self, report: bool) -> Self {
        self.import_roles = report && (self.imports || self.workspace || self.assets);
        self
    }

    pub fn with_symbols(mut self, symbols: bool) -> Self {
        self.symbols = symbols;
        self
    }

    pub fn without_jsdoc_imports(mut self) -> Self {
        self.jsdoc_imports = false;
        self
    }

    /// Whether this plan adds nodes or edges that `narrower` left out and that
    /// even an unfiltered traversal excludes, such as symbol nodes or calls.
    /// The standard relationships of `all()` never count.
    pub fn adds_opt_in_projection(self, mut narrower: Self) -> bool {
        // Role reports can add declaration siblings to ordinary import edges.
        narrower.include(Self::all());
        let mut widened = narrower;
        widened.include(self);
        widened != narrower
    }

    /// Import-only plans can walk reachable files lazily. Any other domain flag
    /// requires eager facts for the whole visible universe.
    pub fn is_lazy_import_plan(self) -> bool {
        let mut domains = self;
        domains.imports = false;
        domains.import_roles = false;
        domains.jsdoc_imports = false;
        domains.route_imports = false;
        self.imports && domains == Self::default()
    }

    // Export reads can abstain per file. Other consumers still require
    // complete value flow across the graph.
    fn requires_complete_flow(self, mut facts: TsFactPlan) -> bool {
        if self.value_import_selectors && !self.calls {
            facts.value_flow = false;
        }
        facts.needs_value_flow()
    }

    #[doc(hidden)]
    pub fn ts_fact_plan(self) -> TsFactPlan {
        TsFactPlan {
            erased_imports: self.import_roles,
            module_bindings: self.symbol_import_selectors || self.mock_boundaries,
            vitest_mock_boundaries: self.vitest_mock_boundaries,
            module_reads: self.symbols,
            source: self.symbol_import_selectors,
            imports: self.imports
                || self.resources
                || self.route_imports
                || self.workspace
                || self.emitted_outputs
                || self.assets
                || self.symbol_import_selectors
                || self.barrel_reexport_selectors
                || self.playwright_routes || self.process,
            function_calls: self.calls
                || self.value_import_selectors
                || self.extends
                || self.mock_boundaries
                || self.symbol_import_selectors
                || self.symbols
                || self.builtin_receivers,
            symbol_references: self.calls
                || self.value_import_selectors
                || self.extends
                || self.symbol_import_selectors
                || self.symbols,
            call_eligibility: self.assertion_owners,
            builtin_receivers: self.builtin_receivers,
            value_flow: self.calls || self.value_import_selectors,
            identifier_provenance: self.identifier_provenance,
            scoped_transaction_handles: self.scoped_transaction_handles,
            held_client_facts: self.held_client_facts,
            resources: self.resources,
            module_initialization: self.barrel_reexport_selectors,
            symbols: self.symbols
                || self.symbol_import_selectors
                || self.barrel_reexport_selectors
                || self.queues
                || self.never_reexports
                || self.component_spreads,
            never_reexports: self.never_reexports,
            component_spreads: self.component_spreads,
            react: self.react,
            route_refs: self.routes,
            backend_routes: self.routes || self.http,
            queue_usage: self.queues,
            queue_factory: self.queues,
            queue_project: self.queues,
            http_calls: self.http,
            process_spawns: self.process,
            trpc_router: self.trpc,
            trpc_calls: self.trpc,
            playwright_navigation: false,
            next_mappings: self.playwright_routes,
            ..TsFactPlan::default()
        }
    }
}
