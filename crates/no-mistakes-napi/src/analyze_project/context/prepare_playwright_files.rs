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
    if let Some(plan) = &mut playwright_fact_plan {
        // A prepared Playwright check already owns the resolver used by its report views.
        // Graph-only check plans can carry the traversal's rooted catalog instead.
        if !playwright.is_empty() && check.is_none_or(|check| check.prepared.playwright.is_none()) {
            plan.configure_report_resolution(
                traversal.root(),
                traversal.visible_paths(),
                traversal.workspace_arc(),
                Some(traversal.tsconfig_catalog_arc()),
            );
        }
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
    if let Some(routes) = missing_route_plan(traversal, playwright_fact_plan.as_ref()) {
        match playwright_fact_plan.as_mut() {
            Some(plan) => plan.include(routes),
            None => playwright_fact_plan = Some(routes),
        }
    }
    playwright_fact_plan
}

fn missing_route_plan(
    traversal: &SharedTraversalContext,
    existing: Option<&no_mistakes::codebase::check_facts::PlaywrightFactPlan>,
) -> Option<no_mistakes::codebase::check_facts::PlaywrightFactPlan> {
    let graph = traversal.prepared_graph();
    let mut routes = graph
        .playwright_settings()
        .iter()
        .flat_map(|app| &app.route_coverage_sources);
    let missing = |source| {
        !existing.is_some_and(|plan| {
            plan.integration_route_settings()
                .any(|app| app.route_coverage_sources.contains(source))
        })
    };
    if !traversal.build_plan().playwright_routes || !routes.any(missing) {
        return None;
    }
    // As in standalone traversal, a failed Playwright config does not
    // prevent collection of unrelated graph edges.
    graph
        .scoped_playwright_fact_plan(
            traversal.root(),
            traversal.tsconfig(),
            traversal.visible_paths(),
            Some(&traversal.tsconfig_catalog_arc()),
        )
        .ok()
        .flatten()
}
