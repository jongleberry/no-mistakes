impl SharedTraversalContext {
    pub fn use_graph_build_plan(&mut self, plan: graph::GraphBuildPlan) {
        self.build_plan = plan;
        self.invalidate_analysis_caches();
    }

    pub fn ensure_facts(&mut self) -> Result<()> {
        self.ensure_ordinary_facts();
        self.admit_skipped_imports()
    }

    fn ensure_ordinary_facts(&mut self) {
        if crate::codebase::playwright_facts::integration::configured(&self.config)
            && self
                .facts
                .as_ref()
                .is_none_or(|facts| facts.integration_route_links.is_empty())
        {
            if let Ok(Some(playwright)) = self.prepared_graph.scoped_playwright_fact_plan(
                &self.root,
                &self.tsconfig,
                self.dataset.visible_paths(),
                Some(&self.tsconfig_catalog),
            ) {
                let routes = self
                    .prepared_test_projects
                    .as_ref()
                    .map(|projects| projects.graph_route_occurrences().clone())
                    .unwrap_or_default();
                let collected = crate::codebase::check_facts::collect_precollected_route_facts(
                    &self.session,
                    &self.root,
                    (Vec::new(), self.graph_files.indexable().to_vec(), true),
                    crate::codebase::check_facts::CheckFactPlan {
                        graph: self.fact_plan,
                        graph_context: self.fact_context.clone(),
                        ..Default::default()
                    },
                    playwright,
                    crate::codebase::check_facts::PrecollectedRouteFacts {
                        ts: self.facts.take().unwrap_or_default(),
                        routes,
                    },
                    self.dataset.sources_for(&self.root),
                );
                self.use_check_facts(&collected);
                return;
            }
        }
        let mut remaining = self
            .graph_files
            .indexable()
            .iter()
            .filter(|path| {
                self.facts
                    .as_ref()
                    .is_none_or(|facts| !facts.contains_key(path))
            })
            .cloned()
            .collect::<Vec<_>>();
        let sources = self.dataset.sources_for(&self.root);
        if remaining.is_empty() {
            self.facts.get_or_insert_with(|| {
                crate::codebase::ts_source::facts::TsFactMap::from_iter_with_plan(
                    std::iter::empty(),
                    self.fact_plan,
                )
            });
            self.expand_missing_components(&sources);
            return;
        }
        self.collect_playwright_navigation_closure(&mut remaining, &sources);
        if !remaining.is_empty() {
            let collected =
                crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
                    &self.session,
                    &remaining,
                    self.fact_plan,
                    &self.fact_context,
                    &sources,
                );
            self.facts
                .get_or_insert_with(|| {
                    crate::codebase::ts_source::facts::TsFactMap::from_iter_with_plan(
                        std::iter::empty(),
                        self.fact_plan,
                    )
                })
                .extend(collected);
        }
        self.expand_missing_components(&sources);
    }

    fn expand_missing_components(&mut self, sources: &crate::codebase::ts_source::SourceStore) {
        let resolver = graph::GraphImportResolver::new(
            &self.tsconfig,
            Some(&self.tsconfig_catalog),
            &self.graph_files,
            None,
            Some(&self.import_resolution_cache),
            &self.session,
        );
        use crate::codebase::ts_source::facts::collect::components;
        let expansion = components::expand_missing_with_resolver(
            self.graph_files.indexable(), self.facts.as_ref().expect("TS facts initialized"),
            &resolver, self.prepared_graph.workspace(), &self.graph_files,
            &self.session, self.fact_plan, &self.fact_context, sources,
        );
        let facts = self.facts.as_mut().expect("TS facts initialized");
        if !expansion.extra.is_empty() {
            facts.extend(expansion.extra);
        }
        components::record_expansion_gaps(facts, expansion.gaps);
    }

    pub fn prepare_canonical_graph_with_check_facts(
        &mut self,
        facts: &crate::codebase::check_facts::CheckFactMap,
    ) -> Result<()> {
        self.graph = Some(self.graph_with_check_facts(self.build_plan, facts)?);
        Ok(())
    }

    /// Build the graph of one plan from check facts, or reuse it when the
    /// request already built that plan.
    pub fn graph_with_check_facts(
        &mut self,
        plan: graph::GraphBuildPlan,
        facts: &crate::codebase::check_facts::CheckFactMap,
    ) -> Result<std::sync::Arc<graph::DepGraph>> {
        let vitest_setup_projects = self.prepared_vitest_setup_projects();
        // `check` uses the ordinary graph files rather than admitted skipped files.
        let graph_files = self.graph_files.ordinary();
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
                facts: Some(facts as &dyn graph::TsFactLookup),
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
        // The check seeding must build its graphs from check facts. When an
        // ordinary projection (such as call-site materialization) builds the
        // shared entry first, this counter disappears and the prepared
        // check-only payloads are never part of the graph input.
        if built {
            self.session.record_work("graph.check_seed_builds", 1);
        }
        self.graph_builds = self.graph_cache.build_count();
        Ok(graph)
    }

    fn prepared_vitest_setup_projects(&self) -> Vec<graph::VitestSetupProject> {
        self.prepared_test_projects
            .as_ref()
            .map_or_else(Vec::new, |projects| projects.vitest_setup_projects())
    }

    fn invalidate_analysis_caches(&mut self) {
        self.graph = None;
        self.lazy_import_graph = None;
        self.bounded_lazy_import_graphs.clear();
        self.bounded_seed_diagnostics.clear();
        self.graph_ambiguities = Default::default();
        self.analysis_generation = self.analysis_generation.wrapping_add(1);
        self.graph_cache.clear();
        self.symbol_index_cache.clear();
        if let Some(facts) = &mut self.facts {
            facts.bump_playwright_scan_generation();
        }
        self.traversal_results
            .lock()
            .expect("traversal result cache is poisoned")
            .clear();
        self.graph_builds = self.graph_cache.build_count();
        self.symbol_index_builds = self.symbol_index_cache.build_count();
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod shared_build_cache_tests;
