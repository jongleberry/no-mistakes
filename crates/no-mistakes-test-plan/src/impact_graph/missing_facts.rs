fn missing_facts(
    facts: &no_mistakes_core::codebase::ts_source::facts::TsFactMap,
    fact_paths: &[std::path::PathBuf],
) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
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
                // Strict runner parsing can lose imports in recovered TS.
                // Both impact projections need those dependency facts.
                || recovered_error_paths.contains(*path)
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut serial_fact_paths = recovered_error_paths.into_iter().collect::<Vec<_>>();
    serial_fact_paths.sort();
    serial_fact_paths.dedup();
    (remaining, serial_fact_paths)
}

fn collect_route_facts(
    request: PreparedImpactGraphRequest<'_>,
    prepared_graph_config: &no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig,
    tsconfig: &no_mistakes_core::codebase::ts_resolver::TsConfig,
    projects: &no_mistakes_core::codebase::test_discovery::PreparedTestProjects,
    fact_paths: Vec<std::path::PathBuf>,
    (fact_plan, fact_context, facts): (
        no_mistakes_core::codebase::ts_source::facts::TsFactPlan,
        &no_mistakes_core::codebase::ts_source::facts::TsFactContext,
        ts_facts::TsFactMap,
    ),
) -> Result<ts_facts::TsFactMap> {
    let playwright = prepared_graph_config
        .playwright_fact_plan(request.root, tsconfig, request.visible)?
        .ok_or_else(|| anyhow::anyhow!("routeCoverageSources requires prepared graph facts"))?;
    let checks = check_facts::collect_precollected_route_facts(
        request.session,
        request.root,
        (Vec::new(), fact_paths, true),
        check_facts::CheckFactPlan {
            graph: fact_plan,
            graph_context: fact_context.clone(),
            ..Default::default()
        },
        playwright,
        check_facts::PrecollectedRouteFacts {
            ts: facts,
            routes: projects.graph_route_occurrences().clone(),
        },
        Arc::clone(request.sources),
    );
    let mut collected = ts_facts::TsFactMap::from_shared_iter_with_plan(
        checks
            .ts
            .iter()
            .map(|(path, facts)| (path.clone(), Arc::clone(&facts.ts))),
        checks.graph_plan(),
    );
    collected.integration_route_links = checks.integration_route_links;
    Ok(collected)
}
