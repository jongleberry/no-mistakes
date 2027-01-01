#[test]
fn next_metadata_routes_join_the_shared_route_graph() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/next-metadata-routes"),
    );
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let options = graph_config_options(&root).unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        ..GraphBuildPlan::default()
    };
    let fact_plan = effective_ts_fact_plan(plan, Some(&options));
    assert!(fact_plan.route_refs);
    assert!(!fact_plan.server_routes);
    let facts = collect_ts_facts_with_context(
        &all_files,
        fact_plan,
        &ts_fact_context_from_options(&root, plan, Some(&options)),
    );
    let sitemap = root.join("app/blog/sitemap.ts");
    assert!(facts[&sitemap].next_metadata_exports.generate_sitemaps);

    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let edges = collect_route_edges(
        &root,
        &tsconfig,
        &resolver,
        &all_files,
        Some(&facts),
        Some(&options),
    );
    let client = root.join("src/client.ts");
    for target in [
        "app/robots.ts",
        "app/(shop)/icon1.png",
        "app/shop/[slug]/icon.png",
    ] {
        let target = root.join(target);
        assert!(
            edges.iter().any(|(from, to, kind)| {
                *kind == EdgeKind::RouteRef
                    && from.as_file() == Some(client.as_path())
                    && to.as_file() == Some(target.as_path())
            }),
            "missing client edge to {target:?}: {edges:#?}"
        );
    }
    assert!(!edges.iter().any(|(_from, to, kind)| {
        *kind == EdgeKind::RouteRef && to.as_file() == Some(sitemap.as_path())
    }));
}
