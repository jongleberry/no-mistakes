fn build_test_impact_graph_for_request(
    request: PreparedImpactGraphRequest<'_>,
) -> Result<PreparedImpactGraph> {
    let PreparedImpactGraphRequest {
        root,
        tsconfig_path,
        config,
        config_path,
        visible,
        sources,
        session,
        include_symbols,
        additional_indexable,
        additional_fact_plan,
    } = request;
    let visible_paths = visible.paths_for(root);
    let sources = Arc::clone(sources);
    let tsconfig = no_mistakes::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
        tsconfig_path,
        root,
        &visible_paths,
        &sources,
    )
    .or_else(|error| {
        if tsconfig_path.is_some() {
            Err(error)
        } else {
            Ok(TsConfig {
                dir: root.to_path_buf(),
                paths: Vec::new(),
                paths_dir: root.to_path_buf(),
                base_url: None,
            })
        }
    })?;
    let mut catalog_roots = vec![root.to_path_buf()];
    catalog_roots.extend(configured_runner_config_dirs_from_visible(
        root,
        config,
        &visible_paths,
    ));
    let preliminary_roots = catalog_roots.clone();
    let preliminary_catalog = catalog(
        root,
        &tsconfig,
        tsconfig_path,
        &catalog_roots,
        &visible_paths,
        &sources,
    );
    // TestOf classification is the union of every configured suite. Prepare
    // all runners in this same pass so native project filters remain
    // authoritative while Vitest setup dependencies are attached below.
    let framework_plan = FrameworkPreparationPlan::all();
    let excluded_configs = framework_plan.excluded_config_paths(root, config, &visible_paths);
    let graph_files = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        no_mistakes::codebase::ts_source::discover_files_from_visible(root, &[], &visible_paths),
        visible.paths_for(root).as_ref().clone(),
        &excluded_configs,
    );
    let graph_plan = GraphBuildPlan::test_impact().with_symbols(include_symbols);
    let codebase_config =
        no_mistakes::codebase::config::config_from_loaded_v2(root, config_path, config);
    let preliminary_graph_config =
        no_mistakes::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
            root,
            graph_plan,
            &codebase_config,
            config,
            visible,
            no_mistakes::codebase::test_filter::TestFileFilter::fallback_only(),
        )?;
    let (mut runner_fact_plan, runner_fact_context) =
        no_mistakes::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            root,
            graph_plan,
            &preliminary_graph_config,
        );
    runner_fact_plan.include(additional_fact_plan);
    let discovery_files =
        no_mistakes::codebase::ts_source::filter_discovered_files_by_skip_directories(
            root,
            &config.filesystem.skip_directories,
            graph_files.all(),
        );
    let mut projects =
        no_mistakes::codebase::test_discovery::prepare_test_projects_from_visible_with_sources_and_plan(
            root,
            config,
            &visible_paths,
            Arc::clone(&preliminary_catalog),
            PreparedTestProjectRequest {
                discovery_files: &discovery_files,
                graph: (graph_files.indexable(), runner_fact_plan, runner_fact_context),
                sources: Arc::clone(&sources),
                collect_graph_facts: true,
                playwright: if no_mistakes::playwright::integration_routes::configured(config) {
                    preliminary_graph_config.playwright_fact_plan(root, &tsconfig, visible)?
                } else { None },
                preparation_plan: &framework_plan,
            },
        );
    catalog_roots.extend(projects.tsconfig_candidate_roots(root));
    let catalog = no_mistakes::codebase::test_discovery::reuse_or_rebuild_prepared_catalog(
        preliminary_catalog,
        &preliminary_roots,
        &mut catalog_roots,
        |catalog_roots| {
            catalog(
                root,
                &tsconfig,
                tsconfig_path,
                catalog_roots,
                &visible_paths,
                &sources,
            )
        },
    );
    projects.reparse_vitest_with_final_catalog(
        root,
        config,
        &visible_paths,
        Arc::clone(&catalog),
        Arc::clone(&sources),
    );
    projects.reresolve_vitest_setups(
        root,
        &catalog,
        &visible_paths,
        preliminary_graph_config.workspace(),
    );
    let test_filter = TestFileFilter::for_impact_from_prepared_projects(
        root,
        config,
        &visible_paths,
        projects.project_filters(),
    );
    let vitest_projects = projects
        .prepared_projects(TestRunner::Vitest)
        .unwrap_or_default()
        .to_vec();
    let jest_projects = projects
        .prepared_projects(TestRunner::Jest)
        .unwrap_or_default()
        .to_vec();
    // Vitest setup fallback is optional only when its prepared config failed
    // or was unavailable. Valid Vitest projects still surface discovery
    // errors, such as invalid include/exclude patterns.
    let vitest_discovered = if projects.prepared_projects(TestRunner::Vitest).is_some() {
        no_mistakes::codebase::test_discovery::discover_tests_from_prepared_projects(
            root,
            config,
            TestRunner::Vitest,
            &projects,
            &visible_paths,
            &tsconfig,
        )?
    } else {
        DiscoveredTests::default()
    };
    let jest_discovered = if projects.prepared_projects(TestRunner::Jest).is_some() {
        no_mistakes::codebase::test_discovery::discover_tests_from_prepared_projects(
            root,
            config,
            TestRunner::Jest,
            &projects,
            &visible_paths,
            &tsconfig,
        )?
    } else {
        DiscoveredTests::default()
    };
    include!("finish.rs")
}
