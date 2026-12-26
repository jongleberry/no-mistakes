fn merge_playwright_fact_files(
    traversal: &SharedTraversalContext,
    check: Option<&SharedCheckContext>,
    playwright: &HashMap<String, PreparedPlaywrightView>,
    configs: &std::collections::HashSet<PathBuf>,
    files: &mut Vec<PathBuf>,
) -> Option<no_mistakes::codebase::check_facts::PlaywrightFactPlan> {
    let mut playwright_fact_plan = check.and_then(SharedCheckContext::playwright_fact_plan);
    for view in playwright.values() {
        match playwright_fact_plan.as_mut() {
            Some(plan) => plan.include(view.fact_plan.clone()),
            None => playwright_fact_plan = Some(view.fact_plan.clone()),
        }
    }
    if let Some(plan) = &playwright_fact_plan {
        files.extend(
            plan.files()
                .iter()
                .filter(|path| !configs.contains(*path))
                .map(|path| no_mistakes::codebase::ts_resolver::normalize_path(path)),
        );
        files.sort();
        files.dedup();
    }
    // Keep graph-only demand out of the file scope of sibling checks.
    // A traversal can require Vitest route links without any Playwright report.
    // Collect them in the same batch, including apps outside a report's selection.
    let graph = traversal.prepared_graph();
    let mut routes = graph
        .playwright_settings()
        .iter()
        .flat_map(|app| &app.route_coverage_sources);
    let missing = |source| {
        !playwright_fact_plan.as_ref().is_some_and(|plan| {
            plan.integration_route_settings()
                .any(|app| app.route_coverage_sources.contains(source))
        })
    };
    if traversal.build_plan().playwright_routes && routes.any(missing) {
        // As in standalone traversal, a failed Playwright config does not
        // prevent collection of unrelated graph edges.
        if let Ok(Some(routes)) = graph.scoped_playwright_fact_plan(
            traversal.root(),
            traversal.tsconfig(),
            traversal.visible_paths(),
            Some(&traversal.tsconfig_catalog_arc()),
        ) {
            match playwright_fact_plan.as_mut() {
                Some(plan) => plan.include(routes),
                None => playwright_fact_plan = Some(routes),
            }
        }
    }
    playwright_fact_plan
}
