{
    let prepared_graph_config =
        no_mistakes::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
            root,
            graph_plan,
            &codebase_config,
            config,
            visible,
            test_filter.clone(),
        )?
        .with_all_queue_edges();
    let (mut fact_plan, fact_context) =
        no_mistakes::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            root,
            graph_plan,
            &prepared_graph_config,
        );
    fact_plan.include(additional_fact_plan);
    let mut facts = projects.graph_facts().clone();
    let mut fact_paths = graph_files.indexable().to_vec();
    fact_paths.extend_from_slice(additional_indexable);
    fact_paths.sort();
    fact_paths.dedup();
    let recovered_error_paths = fact_paths
        .iter()
        .filter(|path| {
            facts
                .get(path)
                .is_some_and(|facts| facts.parse_error.is_some())
        })
        .cloned()
        .collect::<HashSet<_>>();
    let remaining = fact_paths
        .iter()
        .filter(|path| {
            !facts.contains_key(path)
                // Runner-config parsing uses strict program mode. Its
                // parse-error-only helper facts cannot satisfy dependency
                // graph construction: recovered TS facts may still contain
                // imports. Recollect them for both standalone impact and the
                // reverse-query projection so their graph semantics match.
                || recovered_error_paths.contains(*path)
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut serial_fact_paths = recovered_error_paths.into_iter().collect::<Vec<_>>();
    serial_fact_paths.sort();
    serial_fact_paths.dedup();
    if no_mistakes::playwright::integration_routes::configured(config) {
        let playwright = prepared_graph_config
            .playwright_fact_plan(root, &tsconfig, visible)?
            .ok_or_else(|| anyhow::anyhow!("routeCoverageSources requires prepared graph facts"))?;
        let checks = no_mistakes::codebase::check_facts::collect_precollected_route_facts(
            session,
            root,
            (Vec::new(), fact_paths, true),
            no_mistakes::codebase::check_facts::CheckFactPlan {
                graph: fact_plan,
                graph_context: fact_context,
                ..Default::default()
            },
            playwright,
            no_mistakes::codebase::check_facts::PrecollectedRouteFacts {
                ts: facts,
                routes: projects.graph_route_occurrences().clone(),
            },
            Arc::clone(&sources),
        );
        facts = no_mistakes::codebase::ts_source::facts::TsFactMap::from_shared_iter_with_plan(
            checks
                .ts
                .iter()
                .map(|(path, facts)| (path.clone(), Arc::clone(&facts.ts))),
            checks.graph_plan(),
        );
        facts.integration_route_links = checks.integration_route_links;
    } else {
        facts.extend(
        crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session_serializing_paths(
            session,
            &remaining,
            fact_plan,
            &fact_context,
            &sources,
            &serial_fact_paths,
        ),
      );
    }
    let mut graph = DepGraph::build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
        PreparedGraphBuild {
            root,
            tsconfig: &tsconfig,
            tsconfig_catalog: Some(&catalog),
            plan: graph_plan,
            graph_files: &graph_files,
            config_path,
            prepared: &prepared_graph_config,
            facts: Some(&facts),
            import_resolution_cache: None,
            dotnet_facts: projects.dotnet_facts(),
            swift_facts: projects.swift_facts(),
            swift_reverse_seeds: None,
            visible_paths: Some(visible),
        },
        Arc::clone(session),
    )?;
    let workspace = prepared_graph_config.workspace();
    graph.link_possible_type_readers(workspace, &graph_files);
    Ok(PreparedImpactGraph {
        impact: ImpactGraph {
            config_warnings: projects
                .dotnet_facts()
                .map(|facts| super::plan::dotnet_warnings::evaluation(root, &sources, facts))
                .unwrap_or_default()
                .into_iter()
                .chain(version_warnings(root, workspace, &graph_files))
                .chain(super::queue_globs::warnings(
                    root,
                    config,
                    &sources,
                    &visible_paths,
                ))
                .chain(super::plan::unread_sources::warnings(
                    root,
                    None,
                    &sources,
                    &[],
                ))
                .collect(),
            unread_markdown: super::unread_markdown::unread_pages_with_dependents(
                graph_files.all(),
                &sources,
                &graph,
            ),
            graph: graph.with_vitest_setup_projects(projects.vitest_setup_projects()),
            test_filter,
            vitest_projects,
            jest_projects,
            jest_gaps: projects.jest_gaps,
            unresolved_vitest_projects: projects.unresolved_vitest_projects,
            vitest_discovered,
            jest_discovered,
            visible_files: visible_paths.iter().cloned().collect(),
        },
        facts,
    })
}
