use super::{
    collect_project_server_routes, collect_route_edges_with_graph_files, effective_ts_fact_plan,
    graph_config_options, project_route_def_inputs, ts_fact_context_from_options, EdgeKind,
    GraphBuildPlan, GraphFiles, PathInterner, RouteGraphResolution,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::facts::collect_ts_facts_with_context;
use std::path::PathBuf;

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
    let graph_files = GraphFiles::from_files(all_files.to_vec());
    let session = AnalysisSession::disabled();
    let project_routes = collect_project_server_routes(project_route_def_inputs(
        &root,
        &all_files,
        &tsconfig,
        None,
        Some(&facts),
        &session,
        &options,
    ));
    assert!(
        project_routes
            .routes
            .iter()
            .any(|route| route.file == "app/robots.ts" && route.method == "get"),
        "{:?}",
        project_routes
            .routes
            .iter()
            .map(|route| (&route.file, &route.route, &route.method))
            .collect::<Vec<_>>()
    );

    let edges = collect_route_edges_with_graph_files(
        &root,
        RouteGraphResolution {
            route_projection: Default::default(),
            tsconfig: &tsconfig,
            tsconfig_catalog: None,
            session: &session,
            plan,
            dotnet_facts: None,
            swift_facts: None,
        },
        &resolver,
        &graph_files,
        Some(&facts),
        Some(&options),
        &PathInterner::new(),
    );
    let client = root.join("src/client.ts");
    for target in [
        "app/plain/sitemap.ts",
        "app/namespace/icon.ts",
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
    for omitted in [
        sitemap,
        root.join("app/star/sitemap.ts"),
        root.join("app/chain/icon.ts"),
        root.join("app/missing/sitemap.ts"),
        root.join("app/external/icon.ts"),
    ] {
        assert!(
            !edges.iter().any(|(_from, to, kind)| {
                *kind == EdgeKind::RouteRef && to.as_file() == Some(omitted.as_path())
            }),
            "{omitted:?}"
        );
    }
}

#[path = "edge_route_defs_tests/head_and_omissions.rs"]
mod head_and_omissions;
