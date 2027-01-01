use super::super::{
    collect_project_server_routes, collect_route_edges_with_graph_files, collect_swift_http_edges,
    effective_ts_fact_plan, graph_config_options, project_route_def_inputs,
    ts_fact_context_from_options, DepGraph, EdgeKind, GraphBuildPlan, GraphFiles, PathInterner,
    RouteGraphResolution, SwiftRouteDefInputs,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::facts::collect_ts_facts_with_context;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

#[test]
fn next_metadata_graph_omissions_separate_generators_from_unreadable_inputs() {
    let root = crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/next-metadata-omissions",
    ));
    let tsconfig = crate::codebase::ts_resolver::load_tsconfig(&RepoPath::resolve_os_path(
        &root,
        "tsconfig.json",
    ))
    .unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        ..GraphBuildPlan::default()
    };
    let graph = DepGraph::build_with_plan(&root, &tsconfig, plan).unwrap();
    let omissions = graph.route_omissions();

    for (file, generator) in [
        ("app/direct/sitemap.ts", "generateSitemaps"),
        ("app/forwarded/icon.ts", "generateImageMetadata"),
        ("app/mixed/sitemap.ts", "generateSitemaps"),
    ] {
        assert!(
            omissions.iter().any(|d| d.file == file
                && d.message.contains(generator)
                && d.message.contains("generates route ids at runtime")),
            "{file}: {omissions:?}"
        );
    }
    for (file, needle, forbidden) in [
        (
            "app/alias/icon.ts",
            "export * from \"@/lib/icons\"",
            "generateImageMetadata",
        ),
        (
            "app/indirect-missing/sitemap.ts",
            "export * from \"./absent\"",
            "generateSitemaps",
        ),
        (
            "app/broken/sitemap.ts",
            "could not parse `app/broken/sitemap.ts`",
            "generateSitemaps",
        ),
        (
            "app/broken-star/icon.ts",
            "could not parse `src/unparseable.ts`",
            "generateImageMetadata",
        ),
    ] {
        assert!(
            omissions.iter().any(|d| d.file == file
                && d.message.contains(needle)
                && !d.message.contains(forbidden)),
            "{file}: {omissions:?}"
        );
    }
}

#[test]
fn next_metadata_head_requests_match_ts_and_native_clients_without_shadowing_explicit_head() {
    let root = crate::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/next-metadata-head",
    ));
    let tsconfig = crate::codebase::ts_resolver::load_tsconfig(&RepoPath::resolve_os_path(
        &root,
        "tsconfig.json",
    ))
    .unwrap();
    let all_files = GraphFiles::discover(&root).all().to_vec();
    let options = graph_config_options(&root).unwrap();
    let plan = GraphBuildPlan {
        routes: true,
        http: true,
        ..GraphBuildPlan::default()
    };
    let fact_plan = effective_ts_fact_plan(plan, Some(&options));
    let facts = collect_ts_facts_with_context(
        &all_files,
        fact_plan,
        &ts_fact_context_from_options(&root, plan, Some(&options)),
    );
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
    let robots = project_routes
        .routes
        .iter()
        .find(|route| route.file == "app/robots.ts")
        .expect("app/robots.ts route");
    assert_eq!(robots.method, "get");
    assert!(robots.implicit_head);

    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    let graph_files = GraphFiles::from_files(all_files.clone());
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
    let probe = RepoPath::resolve_os_path(&root, "src/probe.ts");
    let robots_file = RepoPath::resolve_os_path(&root, "app/robots.ts");
    let health_head = RepoPath::resolve_os_path(&root, "server/health-head.ts");
    let health_get = RepoPath::resolve_os_path(&root, "server/health-get.ts");
    let has_http = |from: &Path, to: &Path| {
        edges.iter().any(|(edge_from, edge_to, kind)| {
            *kind == EdgeKind::HttpCall
                && edge_from.as_file() == Some(from)
                && edge_to.as_file() == Some(to)
        })
    };
    assert!(has_http(&probe, &robots_file), "{edges:#?}");
    assert!(has_http(&probe, &health_head), "{edges:#?}");
    assert!(!has_http(&probe, &health_get), "{edges:#?}");

    let mut swift = crate::codebase::swift::SwiftFactMap::default();
    let client = RepoPath::resolve_os_path(&root, "HeadClient.swift");
    swift.files.insert(
        client.clone(),
        crate::codebase::swift::SwiftFileFacts {
            path: client.clone(),
            http_call_facts: vec![crate::codebase::lang_frontends::NativeHttpCallFact {
                method: "HEAD".into(),
                path: "/robots.txt".into(),
                line: 1,
            }],
            ..Default::default()
        },
    );
    let mut swift_edges = Vec::new();
    collect_swift_http_edges(
        SwiftRouteDefInputs {
            route_projection: Default::default(),
            root: &root,
            tsconfig: &tsconfig,
            tsconfig_catalog: None,
            all_files: &all_files,
            config_options: &options,
            ts_facts: Some(&facts),
            session: &session,
        },
        &swift,
        &mut swift_edges,
        session.interner(),
    );
    assert!(
        swift_edges.iter().any(|(from, to, kind)| {
            *kind == EdgeKind::HttpCall
                && from.as_file() == Some(client.as_path())
                && to.as_file() == Some(robots_file.as_path())
        }),
        "{swift_edges:#?}"
    );
}
