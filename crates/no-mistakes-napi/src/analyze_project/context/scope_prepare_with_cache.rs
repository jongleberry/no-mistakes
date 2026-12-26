impl PreparedScopePlan {
    fn prepare_with_cache(
        options: &AnalyzeProjectOptions,
        demand_options: &AnalyzeProjectOptions,
        visible_paths: std::sync::Arc<no_mistakes::codebase::ts_source::VisiblePathSnapshot>,
        session: std::sync::Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        let session = session.scoped_checks();
        let root = super::options::resolve_root(options.root.as_deref())?;
        session.insert_visible_paths(&root, visible_paths.clone());
        let has_non_check_report = demand_options.reports.iter().any(|r| r.report_type != "check");
        let include_check_demand = demand_options.reports.iter().any(|r| r.report_type == "check");
        let include_check_plan = options.reports.iter().any(|r| r.report_type == "check");
        // Sibling scopes can share a graph, so account for all of their consumers.
        let (config, config_path) = if scope_needs_config(demand_options) {
            session.config_with_path(&root, options.config.as_deref().map(Path::new))?
        } else {
            (Default::default(), None)
        };
        let check_options = include_check_plan
            .then(|| requested_check_preparation(demand_options, config_path.as_deref()))
            .transpose()?;
        let config = match &check_options {
            Some(check) => prepare_selected_config(&session, &root, config, check)?,
            None => config,
        };
        let (import_usages, import_usage_files) =
            prepare_import_usage_views(options, &root, &session)?;
        let ordinary_calls = prepare_ordinary_call_sites(options, &root, session.clone())?;
        let build_plan = graph_build_plan(demand_options)?;
        let (framework_plan, ordinary_excluded) = with_vitest_check_framework(
            framework_preparation_plan(demand_options, build_plan)?,
            include_check_demand.then_some(config.as_ref()),
            &root,
            visible_paths.paths_for(&root).as_ref(),
            has_non_check_report,
        );
        let test_body_selection =
            prepare_test_body_selection(include_check_plan, &root, &config, &visible_paths)?;
        let mut traversal = no_mistakes::ast::with_token_paths(test_body_selection.paths.clone(), || {
            SharedTraversalContext::prepare_with_snapshot_session_check_and_framework_plan(
                root.clone(),
                options.tsconfig.as_deref().map(Path::new),
                options.config.as_deref().map(Path::new),
                build_plan,
                SnapshotTraversalPreparation {
                    config: Some(config),
                    visible_paths,
                    session: session.clone(),
                    include_check_plan: include_check_demand,
                    needs_reverse_graph: request_needs_reverse_graph(demand_options),
                    covering_ownership: options.reports.iter().any(uses_covering_ownership),
                    framework_plan,
                },
            )
        })?;
        let domain_files = discovered_domain_files(options, &traversal);
        let authoritative_report_files = authoritative_report_files(demand_options, &root)?;
        traversal.set_ordinary_excluded_files(ordinary_excluded, &authoritative_report_files);
        apply_exclusive_candidate_inventory(demand_options, &mut traversal)?;
        traversal.add_explicit_roots(&authoritative_report_files);
        let check = check_options
            .map(|mut check_options| {
                check_options.test_body_selection = Some(test_body_selection);
                SharedCheckContext::prepare(
                    &session,
                    &root,
                    check_options,
                    traversal.visible_paths_arc(),
                    traversal.config(),
                    traversal.tsconfig(),
                    traversal.workspace_arc(),
                )
            })
            .transpose()?;
        merge_check_graph_plan(&mut traversal, check.as_ref());
        let ci_topology = prepare_ci_topology(demand_options, &traversal, check.as_ref());
        traversal.set_workflow_inputs(ci_topology.clone());
        let mut report_plan = check_fact_plan(demand_options, &traversal)?;
        report_plan
            .graph_context
            .set_visible_file_set(traversal.graph_files().visible_path_set());
        let mut check_plan = if let Some(check) = &check {
            check.fact_plan()
        } else {
            report_plan.clone()
        };
        if check.is_some() {
            check_plan.include(report_plan.clone());
        }
        // callSites requests value flow independently of graph edges. Keep check-only exclusions local.
        if build_plan.calls || report_plan.graph.call_sites {
            check_plan.graph_context.value_flow_exclude = Default::default();
        }
        let playwright = prepare_playwright_views(demand_options, &traversal, check.as_ref())?;
        let mut files = check
            .as_ref()
            .map(|check| check.fact_files().to_vec())
            .unwrap_or_else(|| traversal.graph_files().all().to_vec());
        let symbol_targets = symbol_target_files(demand_options, &root)?;
        // Without a check report, explicit symbol targets belong to the request's primary fact
        // scope. Mixed requests collect any supplemental ignored targets separately below so
        // unrelated check domains continue to honor automatic discovery and `.gitignore`.
        if check.is_none() {
            files.extend(symbol_targets.iter().cloned());
            files.extend(import_usage_files.iter().cloned());
        }
        sort_dedup_files(&mut files);
        let configs = playwright
            .values()
            .flat_map(|view| view.settings.playwright_configs.iter())
            .map(|path| no_mistakes::codebase::ts_resolver::normalize_path(path))
            .collect::<std::collections::HashSet<_>>();
        let symbol_configs = symbol_targets
            .iter()
            .filter(|path| configs.contains(*path))
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        if !configs.is_empty() {
            files.retain(|path| !configs.contains(path) || symbol_configs.contains(path));
        }
        sort_dedup_files(&mut files);
        let playwright_fact_plan = merge_playwright_fact_files(
            &traversal, check.as_ref(), &playwright, &configs, &mut files,
        );
        // Route ownership follows static imports from each registered test.
        check_plan.graph.imports |= playwright_fact_plan
            .as_ref()
            .is_some_and(|plan| plan.integration_route_settings().next().is_some());
        let graph_files = scope_graph_files(check.as_ref(), has_non_check_report, &traversal);
        check_plan
            .graph_context
            .set_visible_file_set(graph_files.iter().cloned().collect());
        let mut supplemental_report_files = ordinary_call_site_files(ordinary_calls.as_ref());
        if check.is_some() {
            supplemental_report_files.extend(authoritative_report_files);
            supplemental_report_files.extend(import_usage_files);
        }
        // Explicit Playwright config symbol targets are staged directly
        // into primary facts without widening the check file scope.
        supplemental_report_files.retain(|path| !symbol_configs.contains(path));
        let mut supplemental_report_files =
            no_mistakes::codebase::check_facts::into_ordered_path_exclusion(
                supplemental_report_files,
                &files,
                &graph_files,
            );
        supplemental_report_files.sort();
        supplemental_report_files.dedup();
        let sources = traversal.source_store();
        let supplemental_call_sites = supplemental_call_site_plan(
            check.as_ref(),
            &files,
            &graph_files,
            std::sync::Arc::clone(&sources),
        );
        let domain = DomainFactPlan::new(
            domain_files,
            &files,
            report_plan.clone(),
            std::sync::Arc::clone(&sources),
        );
        let mut supplemental_plan = report_plan;
        supplemental_plan.dynamic_imports |= check_plan.dynamic_imports;
        supplemental_plan.source |= check_plan.source;
        let (queue_traversal_keys, server_traversal_keys) = traversal_report_keys(demand_options)?;
        Ok(Self {
            options: options.clone(),
            demand_options: demand_options.clone(),
            ordinary_calls,
            root,
            traversal,
            primary: ScopeFactPlan {
                files,
                graph_files,
                plan: check_plan,
                playwright: playwright_fact_plan,
                sources: std::sync::Arc::clone(&sources),
            },
            supplemental: ScopeFactPlan {
                files: supplemental_report_files,
                graph_files: Vec::new(),
                plan: supplemental_plan,
                playwright: None,
                sources: std::sync::Arc::clone(&sources),
            },
            // Configured finite-set call sources can intentionally sit outside
            // the discovered check scope, so the helper keeps them fact-only.
            supplemental_call_sites,
            domain,
            configs,
            import_usages,
            check,
            ci_topology,
            playwright,
            queue_traversal_keys,
            server_traversal_keys,
            session,
        })
    }
}
