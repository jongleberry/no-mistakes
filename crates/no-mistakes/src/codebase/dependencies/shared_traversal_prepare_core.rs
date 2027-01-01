impl SharedTraversalContext {
    fn prepare_with_dataset_session_and_framework_plan(
        root: PathBuf,
        tsconfig_path: Option<&Path>,
        config_path: Option<&Path>,
        build_plan: graph::GraphBuildPlan,
        preparation: TraversalPreparationContext,
    ) -> Result<Self> {
        let TraversalPreparationContext {
            dataset,
            session,
            config,
            include_check_plan,
            needs_reverse_graph,
            covering_ownership,
            mut framework_plan,
        } = preparation;
        session.record_work("analysis.requests", 1);
        let root_visible_paths = dataset.paths_for(&root);
        let config = match config {
            Some(config) => config,
            None => session.config(&root, config_path)?,
        };
        let config = (*config).clone();
        let mut build_plan = build_plan;
        if include_check_plan {
            if let Some(check_plan) = crate::codebase::rules::try_canonical_graph_plan(&config)? {
                build_plan.include(check_plan);
            }
        }
        framework_plan.include(
            crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(build_plan),
        );
        let excluded_configs =
            framework_plan.excluded_config_paths(&root, &config, &root_visible_paths);
        let graph_all_files = crate::codebase::ts_source::discover_files_from_visible(
            &root,
            &[],
            &root_visible_paths,
        );
        // Keep visible runtime inputs that source discovery intentionally
        // skips (for example `fixtures/schema.sql`) for resource-edge
        // resolution. Skipped TS/JS files also become import candidates below
        // and join the parse/import universe only when imported.
        let graph_resource_candidates = dataset
            .visible_paths()
            .paths_for(&root)
            .as_ref()
            .clone();
        let mut graph_files =
            graph::GraphFiles::from_files_with_resource_candidates_excluding_indexable(
                graph_all_files,
                graph_resource_candidates,
                &excluded_configs,
            );
        let sources = dataset.sources_for(&root);
        graph_files.query_imports = graph::LinkedInputs::prepare(
            &sources,
            &root,
            &config.filesystem.skip_directories,
            None,
        );
        graph_files.set_deferred_skipped_candidates(
            &root,
            std::sync::Arc::clone(&root_visible_paths),
            config.filesystem.skip_directories.clone(),
            config.filesystem.follow_build_output,
        );
        // Discovery stops early once time is up.
        crate::invocation::check_timeout()?;
        let tsconfig = session
            .tsconfig(&root, tsconfig_path)
            .map(|config| (*config).clone())
            .or_else(|error| {
                if tsconfig_path.is_some() {
                    Err(error)
                } else {
                    Ok(TsConfig {
                        dir: root.clone(),
                        paths: Vec::new(),
                        paths_dir: root.clone(),
                        base_url: None,
                    })
                }
            })?;
        let codebase_config =
            crate::codebase::config::config_from_loaded_v2(&root, config_path, &config);
        let workspace = dataset.workspace();
        let (tsconfig_catalog, prepared_test_projects) =
            prepare_tsconfig_catalog_with_framework_projects(FrameworkCatalogPreparation {
                root: &root,
                tsconfig_path,
                tsconfig: &tsconfig,
                config: &config,
                codebase_config: &codebase_config,
                workspace: &workspace,
                root_visible_paths: &root_visible_paths,
                visible_paths: dataset.visible_paths(),
                sources,
                build_plan,
                graph_files: &graph_files,
                collect_graph_facts: build_plan
                    .collect_eager_graph_facts(include_check_plan, needs_reverse_graph),
                covering_ownership,
                framework_plan: &framework_plan,
            })?;
        if build_plan.import_roles {
            graph_files.prepare_role_configs(dataset.clone(), tsconfig_path, &root_visible_paths, tsconfig_catalog.clone())?;
        }
        if build_plan.emitted_outputs {
            graph_files.set_emitted_outputs(&tsconfig_catalog);
        }
        let tsconfig_build_diagnostics = tsconfig_catalog.request_diagnostics();
        let test_filter = crate::codebase::testing_analysis::test_filter::TestFileFilter::from_prepared_projects(
            &root,
            &config,
            &root_visible_paths,
            prepared_test_projects.project_filters(),
        );
        let prepared_graph = graph::prepare_graph_config_with_test_filter_and_workspace(
            &root,
            build_plan,
            &codebase_config,
            &config,
            dataset.visible_paths(),
            test_filter.clone(),
            workspace,
        );
        let prepared_graph = prepared_graph?;
        let (fact_plan, mut fact_context) = graph::ts_fact_plan_and_context_for_plan_with_prepared(
            &root,
            build_plan,
            &prepared_graph,
        );
        fact_context.set_visible_file_set(graph_files.visible_path_set());
        Ok(Self {
            session,
            root,
            tsconfig,
            tsconfig_catalog,
            tsconfig_build_diagnostics,
            graph_files,
            ordinary_excluded_files: Default::default(),
            ordinary_retained_roots: Default::default(),
            dataset,
            config,
            config_path: config_path.map(Path::to_path_buf),
            prepared_graph,
            build_plan,
            fact_plan,
            fact_context,
            facts: Some(prepared_test_projects.graph_facts().clone()),
            prepared_test_projects: Some(prepared_test_projects),
            test_filter,
            graph: None,
            lazy_import_graph: None,
            lazy_seed_diagnostics: Vec::new(),
            bounded_lazy_import_graphs: HashMap::new(),
            bounded_seed_diagnostics: HashMap::new(),
            graph_ambiguities: std::sync::OnceLock::new(),
            candidate_inventory_applied: false,
            escape_universe: None,
            graph_cache: std::sync::Arc::new(SharedBuildCache::default()),
            symbol_index_cache: SharedBuildCache::default(),
            import_resolution_cache: Default::default(),
            traversal_results: std::sync::Mutex::new(HashMap::new()),
            pending_lazy_facts: std::sync::Mutex::new(None),
            live_lazy_facts: dashmap::DashMap::new(),
            provenance_by_canonical: std::sync::OnceLock::new(),
            analysis_generation: 0,
            graph_builds: 0,
            symbol_index_builds: 0,
        })
    }
}
