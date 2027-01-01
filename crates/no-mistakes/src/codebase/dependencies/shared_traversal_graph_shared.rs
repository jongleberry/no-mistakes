#[cfg(any(test, feature = "test-support"))]
#[macro_use]
#[path = "shared_symbol_index_reentry_tests.rs"]
#[doc(hidden)]
pub mod shared_symbol_index_reentry_tests;

#[cfg(not(any(test, feature = "test-support")))]
macro_rules! yield_symbol_index_reentry {
    () => {};
}

impl SharedTraversalContext {
    pub fn prepared_facts(&self) -> &crate::codebase::ts_source::facts::TsFactMap {
        self.facts.as_ref().expect("TS facts are initialized")
    }

    pub fn graph_shared(&self) -> Result<std::sync::Arc<graph::DepGraph>> {
        if let Some(graph) = &self.graph {
            return Ok(std::sync::Arc::clone(graph));
        }
        self.request_graph_shared(self.build_plan)
    }

    /// Flow follows admitted files but must not traverse compiler-only siblings.
    pub fn flow_graph_shared(&self) -> Result<std::sync::Arc<graph::DepGraph>> {
        if self.build_plan.import_roles {
            return self.request_graph_shared(self.build_plan.with_import_roles(false));
        }
        self.graph_shared()
    }

    /// The graph of the reports that do not follow skipped imports or role-only edges.
    pub fn ordinary_graph_shared(&self) -> Result<std::sync::Arc<graph::DepGraph>> {
        if !self.build_plan.import_roles && std::ptr::eq(self.graph_files.ordinary(), &self.graph_files) {
            return self.graph_shared();
        }
        self.request_graph_over(self.build_plan.with_import_roles(false), self.graph_files.ordinary())
    }

    fn request_graph_shared(
        &self,
        plan: graph::GraphBuildPlan,
    ) -> Result<std::sync::Arc<graph::DepGraph>> {
        self.request_graph_over(plan, &self.graph_files)
    }

    fn request_graph_over(
        &self,
        plan: graph::GraphBuildPlan,
        graph_files: &graph::GraphFiles,
    ) -> Result<std::sync::Arc<graph::DepGraph>> {
        let vitest_setup_projects = self.prepared_vitest_setup_projects();
        let key = EffectiveGraphPlanKey::new(plan, graph_files);
        let (graph, built) = self.graph_cache.get_or_build_status(key, || {
            build_canonical_graph(CanonicalGraphBuild {
                root: &self.root,
                tsconfig: &self.tsconfig,
                tsconfig_catalog: &self.tsconfig_catalog,
                plan,
                graph_files,
                config_path: self.config_path.as_deref(),
                prepared_graph: &self.prepared_graph,
                facts: Some(self.prepared_facts() as &dyn graph::TsFactLookup),
                import_resolution_cache: &self.import_resolution_cache,
                dotnet_facts: self
                    .prepared_test_projects
                    .as_ref()
                    .and_then(|projects| projects.dotnet_facts()),
                swift_facts: self
                    .prepared_test_projects
                    .as_ref()
                    .and_then(|projects| projects.swift_facts()),
                vitest_setup_projects,
                visible_paths: self.dataset.visible_paths(),
                session: self.session.clone(),
            })
        })?;
        if !built {
            self.session.record_work("graph.reuses", 1);
        }
        Ok(graph)
    }

    pub fn request_graph_without_symbols_shared(
        &self,
        allowed: Option<&std::collections::HashSet<EdgeKind>>,
    ) -> Result<std::sync::Arc<graph::DepGraph>> {
        self.request_graph_shared(graph::GraphBuildPlan::from_allowed(allowed).with_import_roles(self.build_plan.import_roles))
    }

    fn symbol_index_shared(&self) -> Result<std::sync::Arc<graph::SymbolIndex>> {
        let key = GraphFileUniverseKey::new(&self.graph_files);
        let workspace = self.dataset.workspace();
        let (index, built) = self.symbol_index_cache.get_or_build_status(key, || {
            yield_symbol_index_reentry!();
            Ok(
                graph::SymbolIndex::build_from_facts_workspace_resolution_cache_and_session(
                    graph::GlobMatchInputs::new(
                        &self.root,
                        &self.tsconfig,
                        Some(&self.tsconfig_catalog),
                        &self.graph_files,
                    ).with_import_roles(self.build_plan.import_roles),
                    self.prepared_facts(),
                    graph::SymbolIndexWorkspaceProjections {
                        workspace: &workspace,
                        created_require: &workspace,
                    },
                    Some(&self.import_resolution_cache),
                    &self.session,
                ),
            )
        })?;
        if !built {
            self.session.record_work("symbol_index.reuses", 1);
        }
        Ok(index)
    }
}
