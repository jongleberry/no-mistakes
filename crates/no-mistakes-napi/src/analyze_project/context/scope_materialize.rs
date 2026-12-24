impl PreparedScopePlan {
    fn fact_requests(&self) -> [no_mistakes::codebase::check_facts::BatchCheckFactRequest; 4] {
        [
            self.primary.batch_request_with_discovery(
                &self.root,
                self.check
                    .as_ref()
                    .filter(|_| self.primary.plan.integration)
                    .map(|check| check.session.integration_fact_discovery()),
            ),
            self.supplemental.batch_request(&self.root),
            self.supplemental_call_sites.batch_request(&self.root),
            self.domain.missing.batch_request(&self.root),
        ]
    }

    fn materialize(
        mut self,
        facts: no_mistakes::codebase::check_facts::CheckFactMap,
        symbol_facts: no_mistakes::codebase::check_facts::CheckFactMap,
        call_site_facts: no_mistakes::codebase::check_facts::CheckFactMap,
        missing_domain_facts: no_mistakes::codebase::check_facts::CheckFactMap,
    ) -> Result<PreparedScope> {
        if let Some(check) = &mut self.check {
            let sources = check.prepared.visible_paths.source_store_for(&self.root);
            check.disable_directives.complete_duplicate_body_audit(&sources, &check.session)?;
        }
        let graph_facts = facts.graph_view_with_supplemental(&symbol_facts);
        let check_facts = facts.fact_view_filling_missing(&call_site_facts);
        let domain_facts = self
            .domain
            .files
            .take()
            .map(|files| facts.fact_view_for_files(&missing_domain_facts, files));
        self.traversal.use_check_facts(&graph_facts);
        // Config facts were prepared before the batch. Seed them before the
        // canonical graph so invalidation retains Playwright occurrences.
        self.traversal.seed_cached_program_facts(&self.configs);
        let graph_fact_files = graph_facts.graph_file_universe();
        let incomplete_value_flow = graph_fact_files.iter().any(|file| {
            graph_facts
                .ts
                .get(file)
                .is_some_and(|facts| facts.ts.value_flow.incomplete_reason.is_some())
        });
        let partial_check_plan = incomplete_value_flow
            .then(|| {
                self.check.as_ref().and_then(|check| {
                    no_mistakes::codebase::rules::partial_graph_plan(
                        &check.prepared.config,
                        &check.session,
                    )
                })
            })
            .flatten();
        if incomplete_value_flow {
            let mut plan = graph_build_plan(&self.options)?;
            if let Some(partial) = partial_check_plan {
                plan.include(partial);
            }
            self.traversal.use_graph_build_plan(plan);
        }
        let traversal_graph = self.traversal.graph_files();
        let check_shares_traversal_graph_universe = (!incomplete_value_flow
            || partial_check_plan.is_some())
            && graph_fact_files.len() == traversal_graph.visible_len()
            && graph_fact_files
                .iter()
                .all(|path| traversal_graph.contains_visible(path));
        let check_graph = self
            .check
            .as_ref()
            .and_then(SharedCheckContext::graph_plan)
            .filter(|_| check_shares_traversal_graph_universe)
            .map(|plan| {
                self.traversal
                    .prepare_canonical_graph_with_check_facts(&graph_facts)?;
                // Rules may read the graph without an edge filter, so symbol
                // nodes or calls of another report must not reach them.
                let plan = partial_check_plan.unwrap_or(plan);
                if self.traversal.build_plan().adds_opt_in_projection(plan) {
                    self.traversal.graph_with_check_facts(plan, &graph_facts)
                } else {
                    self.traversal.graph_shared()
                }
            })
            .transpose()?;
        let reuse_calls = if self.ordinary_calls.is_some() && self.traversal.build_plan().calls {
            Some(self.traversal.graph_shared()?)
        } else {
            None
        };
        let ordinary_calls = self
            .ordinary_calls
            .take()
            .map(|calls| {
                let reuse = reuse_calls.as_ref().map(|graph| {
                    (
                        self.traversal.graph_files(),
                        self.traversal.tsconfig_catalog(),
                        graph.clone(),
                    )
                });
                calls.materialize(self.traversal.prepared_facts(), reuse)
            })
            .transpose()?;
        let server = has_server_report(&self.options).then(|| {
            let facts = domain_facts.as_ref().unwrap_or(&facts);
            no_mistakes::server_routes::prepare_analysis_with_shared_facts_and_session(
                &self.root,
                self.traversal.tsconfig(),
                self.traversal.config(),
                facts.files(),
                facts,
                self.session,
            )
        });
        Ok(PreparedScope {
            options: self.options,
            ordinary_calls,
            traversal: self.traversal,
            facts,
            check_facts,
            symbol_facts,
            domain_facts,
            import_usages: self.import_usages,
            server,
            check: self.check,
            ci_topology: self.ci_topology,
            check_graph,
            playwright: self.playwright,
            queue_reports: QueueReports::default(),
            queue_traversal_keys: self.queue_traversal_keys,
            server_indexed_reports: std::sync::Mutex::new(HashMap::new()),
            server_traversal_keys: self.server_traversal_keys,
            server_reports: std::sync::Mutex::new(HashMap::new()),
            playwright_analyses: std::sync::Mutex::new(HashMap::new()),
            react_analyses: std::sync::Mutex::new(HashMap::new()),
        })
    }
}

impl ScopeFactPlan {
    fn batch_request(&self, root: &Path) -> no_mistakes::codebase::check_facts::BatchCheckFactRequest {
        self.batch_request_with_discovery(root, None)
    }
    fn batch_request_with_discovery(
        &self,
        root: &Path,
        discovery: Option<&no_mistakes::codebase::check_facts::FamilyPathScope>,
    ) -> no_mistakes::codebase::check_facts::BatchCheckFactRequest {
        no_mistakes::codebase::check_facts::BatchCheckFactRequest {
            integration_discovery: discovery.cloned().unwrap_or_default(),
            root: root.to_path_buf(),
            files: self.files.clone(),
            graph_files: self.graph_files.clone(),
            plan: self.plan.clone(),
            playwright: self.playwright.clone(),
            sources: std::sync::Arc::clone(&self.sources),
        }
    }
}

fn union_import_args(
    existing: &mut no_mistakes::codebase::dependencies::TraverseArgs,
    args: no_mistakes::codebase::dependencies::TraverseArgs,
) {
    existing.files.extend(args.files);
    existing.file_symbols.extend(args.file_symbols);
    existing.depth = match (existing.depth, args.depth) {
        (Some(left), Some(right)) => Some(left.max(right)),
        _ => None,
    };
    existing
        .file_entrypoints_are_structured
        .extend(args.file_entrypoints_are_structured);
    for relationship in args.relationships {
        if !existing.relationships.contains(&relationship) {
            existing.relationships.push(relationship);
        }
    }
}
