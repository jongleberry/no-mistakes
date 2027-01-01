fn seed_precollected_check_facts(
    request: &PreparedTestPlanRequest,
    discovery_playwright: &PlaywrightFactPlan,
) -> FileIdMap<CheckFileFacts> {
    let routes = request.prepared_test_projects.graph_route_occurrences();
    FileIdMap::from_iter_with_inventory(
        request
            .prepared_test_projects
            .graph_facts()
            .iter()
            .filter(|(path, _)| {
                !discovery_playwright.contains_source(path)
                    && discovery_playwright.file(path).is_none()
            })
            .map(|(path, ts)| {
                let mut fact = CheckFileFacts::default();
                fact.ts = Arc::new(ts.clone());
                fact.source = ts.source.clone();
                fact.parse_error = ts.parse_error.clone();
                fact.parsed = true;
                fact.integration_route_occurrences = routes.get(path).cloned().unwrap_or_default();
                (path.clone(), fact)
            }),
        Arc::clone(request.sources.inventory()),
    )
}
