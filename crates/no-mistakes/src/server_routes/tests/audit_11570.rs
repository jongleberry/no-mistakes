// no-mistakes-disable-file test-correspondence: exercises shadowed fetch, custom Playwright fixtures, and uncertain route matching end-to-end
use super::*;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};
use crate::codebase::ts_resolver::load_tsconfig;

fn dependents_of(graph: &DepGraph, root: &Path, target: &str) -> Vec<String> {
    let mut out: Vec<String> = graph
        .dependents_of_node(&NodeId::file(root.join(target)))
        .into_iter()
        .flatten()
        .filter_map(|(node, _)| {
            node.as_file()
                .and_then(|p| p.strip_prefix(root).ok())
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn client_edges_from(report: &ProjectReport) -> Vec<String> {
    let mut out: Vec<String> = report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::ClientCall)
        .map(|edge| edge.from.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn shadowed_fetch_is_excluded_from_dependents_and_server_related() {
    let root = crate::codebase::ts_resolver::normalize_path(&root_fixture("shadowed-fetch"));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();

    let expected = vec![
        "src/alias-globalthis-fetch.ts",
        "src/alias-window-bind.ts",
        "src/alias-window-fetch.ts",
        "src/import-cross-fetch.ts",
        "src/import-isomorphic-fetch.ts",
        "src/import-isomorphic-unfetch.ts",
        "src/import-type-fetch.ts",
        "src/import-whatwg-fetch.ts",
        "src/outer-scope.ts",
        "src/real.ts",
        "src/sveltekit-load.ts",
    ];
    assert_eq!(dependents_of(&graph, &root, "api/items.ts"), expected);
    assert_eq!(client_edges_from(&report), expected);
}

#[test]
fn custom_playwright_page_fixtures_link_in_dependents_and_server_related() {
    let root =
        crate::codebase::ts_resolver::normalize_path(&root_fixture("playwright-custom-fixtures"));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();

    let expected = vec![
        "e2e/custom-fetch.spec.ts",
        "e2e/forward-alias.spec.ts",
        "e2e/imported.spec.ts",
        "e2e/interface-extends.spec.ts",
        "e2e/same-file-alias.spec.ts",
        "e2e/same-file-fixture-callback.spec.ts",
        "e2e/same-file-hooks.spec.ts",
        "e2e/same-file.spec.ts",
    ];
    assert_eq!(dependents_of(&graph, &root, "api/items.ts"), expected);
    assert_eq!(client_edges_from(&report), expected);
    let custom_fetch_edges = report
        .edges
        .iter()
        .filter(|edge| {
            edge.kind == EdgeKind::ClientCall
                && edge.from == "e2e/custom-fetch.spec.ts"
                && edge.to == "/api/items"
        })
        .count();
    assert_eq!(custom_fetch_edges, 1);
}

#[test]
fn server_edges_mark_uncertain_method_and_affix_matches() {
    let root = root_fixture("method-and-affix-matching");
    let report = analyze_project(&root, None, &[]).unwrap();
    let edge_uncertain = |from: &str, to: &str| {
        report
            .edges
            .iter()
            .find(|edge| edge.kind == EdgeKind::ClientCall && edge.from == from && edge.to == to)
            .map(|edge| edge.uncertain)
    };
    assert_eq!(
        edge_uncertain("src/items-unknown-method-client.ts", "/api/items"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("src/items-post-client.ts", "/api/items"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain("src/docs-dynamic-client.ts", "/api/docs/*"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain("src/notes-dynamic-client.ts", "/api/notes/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("src/notes-md-client.ts", "/api/notes/*"),
        Some(false)
    );
}

fn nav_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name)
        .canonicalize()
        .unwrap()
}

#[test]
fn navigation_links_stay_narrow_when_page_matches_certainly() {
    let root = crate::codebase::ts_resolver::normalize_path(&nav_fixture(
        "navigation-page-vs-suffixed-route",
    ));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();

    let api_deps = dependents_of(&graph, &root, "api/plain.ts");
    assert!(!api_deps.iter().any(|p| p == "web/components/card.tsx"));
    assert!(!api_deps
        .iter()
        .any(|p| p == "web/components/guide-card.tsx"));
    assert!(!api_deps
        .iter()
        .any(|p| p == "web/components/user-nav-item.ts"));
    assert!(!api_deps.iter().any(|p| p == "web/components/user-link.tsx"));
    assert!(!api_deps.iter().any(|p| p == "web/components/docs-link.tsx"));
    assert!(api_deps.iter().any(|p| p == "src/fetch-article.ts"));
    assert!(api_deps
        .iter()
        .any(|p| p == "web/components/explicit-md-link.tsx"));
    assert!(api_deps
        .iter()
        .any(|p| p == "web/components/orphan-link.tsx"));
    assert!(api_deps
        .iter()
        .any(|p| p == "web/components/tutorial-link.tsx"));
    assert!(
        dependents_of(&graph, &root, "web/app/article/[id]/page.tsx")
            .iter()
            .any(|p| p == "web/components/card.tsx")
    );
    let user_deps = dependents_of(&graph, &root, "web/app/user/[id]/page.tsx");
    assert!(user_deps
        .iter()
        .any(|p| p == "web/components/user-nav-item.ts"));
    assert!(user_deps
        .iter()
        .any(|p| p == "web/components/user-link.tsx"));
    assert!(
        dependents_of(&graph, &root, "web/app/docs/[...slug]/page.tsx")
            .iter()
            .any(|p| p == "web/components/docs-link.tsx")
    );

    let callers = client_edges_from(&report);
    assert!(!callers.iter().any(|p| p == "web/components/card.tsx"));
    assert!(!callers.iter().any(|p| p == "web/components/guide-card.tsx"));
    assert!(!callers
        .iter()
        .any(|p| p == "web/components/user-nav-item.ts"));
    assert!(!callers.iter().any(|p| p == "web/components/user-link.tsx"));
    assert!(!callers.iter().any(|p| p == "web/components/docs-link.tsx"));
    let edge_uncertain = |from: &str, to: &str| {
        report
            .edges
            .iter()
            .find(|e| e.kind == EdgeKind::ClientCall && e.from == from && e.to == to)
            .map(|e| e.uncertain)
    };
    assert_eq!(
        edge_uncertain("web/components/explicit-md-link.tsx", "/article/*"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain("web/components/orphan-link.tsx", "/orphan/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("web/components/tutorial-link.tsx", "/tutorial/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain("src/fetch-article.ts", "/article/*"),
        Some(true)
    );

    let fr_root = crate::codebase::ts_resolver::normalize_path(&nav_fixture(
        "navigation-page-vs-suffixed-route-frontend-root",
    ));
    let fr_tsconfig = load_tsconfig(&fr_root.join("tsconfig.json")).unwrap();
    let fr_graph =
        DepGraph::build_with_plan(&fr_root, &fr_tsconfig, GraphBuildPlan::all()).unwrap();
    let fr_report = analyze_project(&fr_root, None, &[]).unwrap();
    let fr_deps = dependents_of(&fr_graph, &fr_root, "api/plain.ts");
    assert!(!fr_deps.iter().any(|p| p == "web/components/card.tsx"));
    assert!(fr_deps.iter().any(|p| p == "src/fetch-article.ts"));
    assert!(
        dependents_of(&fr_graph, &fr_root, "web/app/article/[id]/page.tsx")
            .iter()
            .any(|p| p == "web/components/card.tsx")
    );
    assert!(!client_edges_from(&fr_report)
        .iter()
        .any(|p| p == "web/components/card.tsx"));
    assert!(client_edges_from(&fr_report)
        .iter()
        .any(|p| p == "src/fetch-article.ts"));
}

#[test]
fn non_ts_client_calls_are_not_marked_uncertain_in_server_edges_or_related() {
    let root = root_fixture("non-ts-client-certainty");
    let report = analyze_project(&root, None, &[]).unwrap();
    let related = related::related(
        &report,
        &["api/notes.ts".to_string()],
        RelatedDirection::Both,
    );
    let edge_uncertain = |edges: &[Edge], from: &str, to: &str| {
        edges
            .iter()
            .find(|e| e.kind == EdgeKind::ClientCall && e.from == from && e.to == to)
            .map(|e| e.uncertain)
    };
    assert_eq!(
        edge_uncertain(&report.edges, "src/ts-client.ts", "/api/notes/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain(&report.edges, "go-client/client.go", "/api/notes/*"),
        Some(false)
    );
    assert_eq!(
        edge_uncertain(&related, "src/ts-client.ts", "/api/notes/*"),
        Some(true)
    );
    assert_eq!(
        edge_uncertain(&related, "go-client/client.go", "/api/notes/*"),
        Some(false)
    );
}

#[test]
fn non_playwright_custom_fixture_fetch_stays_linked_and_unresolved_stays_silent() {
    let root =
        crate::codebase::ts_resolver::normalize_path(&root_fixture("non-playwright-fixtures"));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();
    let expected = vec![
        "src/in-fixture-callback.ts",
        "src/in-hook.ts",
        "src/in-test.ts",
    ];
    assert_eq!(dependents_of(&graph, &root, "api/items.ts"), expected);
    assert_eq!(client_edges_from(&report), expected);
    let unresolved_diags: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "src/unresolved-test.ts")
        .collect();
    assert!(
        unresolved_diags.is_empty(),
        "unexpected server diagnostics: {unresolved_diags:?}"
    );
    let skipped = graph.skipped_http_helpers();
    let unresolved_skipped: Vec<_> = skipped
        .iter()
        .filter(|(path, _)| path.ends_with("src/unresolved-test.ts"))
        .collect();
    assert!(
        unresolved_skipped.is_empty(),
        "unexpected graph warnings: {unresolved_skipped:?}"
    );
}

#[test]
fn head_requests_only_suppress_get_routes_with_matching_shape() {
    use crate::codebase::lang_frontends::NativeHttpCallFact;

    let root = crate::codebase::ts_resolver::normalize_path(&root_fixture("head-route-shape"));
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();
    let review_deps = dependents_of(&graph, &root, "api/review-get.ts");
    assert!(
        review_deps.iter().any(|p| p == "src/configured-review.ts"),
        "suffixed HEAD should not suppress configured HEAD client on GET /review/:id: {review_deps:?}"
    );
    let exact_deps = dependents_of(&graph, &root, "api/exact-get.ts");
    assert!(
        !exact_deps.iter().any(|p| p == "src/configured-exact.ts"),
        "exact HEAD should suppress configured HEAD client on GET /exact/:id: {exact_deps:?}"
    );
    let related_review_get = related::related(
        &report,
        &["api/review-get.ts".to_string()],
        RelatedDirection::Both,
    );
    let callers: Vec<String> = {
        let mut out: Vec<String> = related_review_get
            .iter()
            .filter(|e| e.kind == EdgeKind::ClientCall && e.to == "/review/*")
            .map(|e| e.from.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    };
    assert_eq!(
        callers,
        vec![
            "go-client/client.go",
            "src/configured-review.ts",
            "src/ts-head.ts"
        ]
    );
    assert!(
        report.edges.iter().any(|e| e.kind == EdgeKind::ClientCall
            && e.from == "src/configured-review.ts"
            && e.to == "/review/*"),
        "expected configured-review.ts -> /review/* in server edges"
    );

    let routes = vec![
        ServerRoute {
            file: "api/review-head.ts".into(),
            line: 1,
            method: "HEAD".into(),
            route: "/review/:id.md".into(),
            raw_path: "/review/:id.md".into(),
            query_params: Vec::new(),
            framework: Framework::Hono,
            matching_paths: Vec::new(),
            implicit_head: false,
        },
        ServerRoute {
            file: "api/review-get.ts".into(),
            line: 1,
            method: "GET".into(),
            route: "/review/:id".into(),
            raw_path: "/review/:id".into(),
            query_params: Vec::new(),
            framework: Framework::Hono,
            matching_paths: Vec::new(),
            implicit_head: true,
        },
        ServerRoute {
            file: "api/exact-head.ts".into(),
            line: 1,
            method: "HEAD".into(),
            route: "/exact/:id".into(),
            raw_path: "/exact/:id".into(),
            query_params: Vec::new(),
            framework: Framework::Hono,
            matching_paths: Vec::new(),
            implicit_head: false,
        },
        ServerRoute {
            file: "api/exact-get.ts".into(),
            line: 1,
            method: "GET".into(),
            route: "/exact/:id".into(),
            raw_path: "/exact/:id".into(),
            query_params: Vec::new(),
            framework: Framework::Hono,
            matching_paths: Vec::new(),
            implicit_head: true,
        },
    ];
    let mut native = std::collections::HashMap::new();
    native.insert(
        PathBuf::from("go-client/client.go"),
        vec![
            NativeHttpCallFact {
                method: "HEAD".into(),
                path: "/review/*".into(),
                line: 1,
            },
            NativeHttpCallFact {
                method: "HEAD".into(),
                path: "/exact/*".into(),
                line: 2,
            },
        ],
    );
    let edges = graph::stored_client_call_relationships(&Default::default(), &native, &routes);
    let targets: Vec<&str> = edges
        .iter()
        .filter_map(|e| match &e.to {
            crate::server_routes::types::RelationshipNode::Route(r) => Some(r.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        targets.contains(&"/review/:id"),
        "expected /review/:id in {targets:?}"
    );
    assert!(
        targets.contains(&"/review/:id.md"),
        "expected /review/:id.md in {targets:?}"
    );
    assert_eq!(
        targets.iter().filter(|&&t| t == "/exact/:id").count(),
        1,
        "exact HEAD should suppress exact GET in {targets:?}"
    );
    let index = crate::server_routes::http_index::HttpIndex::new(&root, &routes);
    let review_targets: Vec<&str> = index
        .targets("HEAD", "/review/*")
        .map(|t| t.route.route.as_str())
        .collect();
    assert!(
        review_targets.contains(&"/review/:id") && review_targets.contains(&"/review/:id.md"),
        "HttpIndex::targets should keep GET /review/:id alongside HEAD /review/:id.md: {review_targets:?}"
    );
    let exact_targets: Vec<&str> = index
        .targets("HEAD", "/exact/*")
        .map(|t| t.route.file.as_str())
        .collect();
    assert_eq!(exact_targets, vec!["api/exact-head.ts"]);
}
